use serde_json::Value;
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Persistent JSON-lines connection to the existing allowlisted agent-script registry.
pub struct ScriptBridge {
    requests: Sender<Value>,
    responses: Receiver<Value>,
}

impl ScriptBridge {
    pub fn start() -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        let root = distribution_root(&executable)?;
        let bridge_script = root.join("native/track-content-desktop/script-bridge.mjs");
        if !bridge_script.is_file() {
            return Err(format!(
                "Le pont du registre de scripts est introuvable : {}",
                bridge_script.display()
            ));
        }

        let node = node_executable(&root, cfg!(debug_assertions))?;
        let bundled_node = root.join("runtime/node.exe");
        let data_dir = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| "LOCALAPPDATA est absent; cette version cible Windows.".to_owned())?
            .join("TrackContent/Desktop/agent-script-runs");
        std::fs::create_dir_all(&data_dir).map_err(|error| {
            format!("Impossible de créer le journal des scripts agents : {error}")
        })?;
        let packaged_resources = root.join("resources");
        let repository_resources = root.join("native/track-content-desktop/resources");
        let resources_dir = if packaged_resources.is_dir() {
            packaged_resources
        } else {
            repository_resources
        };

        let mut command = Command::new(&node);
        command
            .arg(bridge_script)
            .current_dir(&root)
            .env("TRACK_AGENT_SCRIPT_RUNS_DIR", &data_dir)
            .env(
                "TRACK_CONTENT_DESKTOP_DATA_DIR",
                data_dir.parent().unwrap_or(&data_dir),
            )
            .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", &executable)
            .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", root.join("runtime"))
            .env("TRACK_CONTENT_DESKTOP_RESOURCES_DIR", &resources_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if bundled_node.is_file() {
            let current_path = std::env::var_os("PATH").unwrap_or_default();
            if let Ok(path) = runtime_search_path(&root, Some(current_path)) {
                command.env("PATH", path);
            }
            command.env(
                "HYPERFRAMES_BROWSER_PATH",
                root.join("runtime/hyperframes/chrome/chrome-headless-shell.exe"),
            );
            apply_bundled_ffmpeg_environment(&mut command, &root);
        }
        let mut child = command.spawn().map_err(|error| {
            format!("Impossible de démarrer le moteur Node du registre agent : {error}")
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Entrée du pont Node indisponible.".to_owned())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Sortie du pont Node indisponible.".to_owned())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "Journal d’erreur du pont Node indisponible.".to_owned())?;

        let (request_tx, request_rx) = mpsc::channel::<Value>();
        let (response_tx, response_rx) = mpsc::channel::<Value>();
        thread::Builder::new()
            .name("desktop-agent-script-writer".to_owned())
            .spawn(move || {
                let mut input = stdin;
                while let Ok(request) = request_rx.recv() {
                    let Ok(line) = serde_json::to_vec(&request) else {
                        continue;
                    };
                    if input
                        .write_all(&line)
                        .and_then(|_| input.write_all(b"\n"))
                        .and_then(|_| input.flush())
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|error| format!("Impossible de démarrer le canal du pont Node : {error}"))?;

        let reader_tx = response_tx.clone();
        thread::Builder::new()
            .name("desktop-agent-script-reader".to_owned())
            .spawn(move || {
                forward_json_lines(BufReader::new(stdout).lines(), &reader_tx);
            })
            .map_err(|error| format!("Impossible de démarrer la lecture du pont Node : {error}"))?;

        // Stderr is a diagnostic stream, not part of the JSON-lines protocol. In
        // particular, Node emits harmless ExperimentalWarning messages for
        // node:sqlite; turning each one into bridge.error makes successful CLI
        // requests fail. Keep a bounded tail for reporting only if Node exits
        // unexpectedly, while always draining the pipe.
        let stderr_tail = Arc::new(Mutex::new(VecDeque::<String>::new()));
        let reader_tail = Arc::clone(&stderr_tail);
        thread::Builder::new()
            .name("desktop-agent-script-stderr".to_owned())
            .spawn(move || {
                for line in BufReader::new(stderr).lines().flatten() {
                    if let Ok(mut tail) = reader_tail.lock() {
                        if tail.len() == 40 {
                            tail.pop_front();
                        }
                        tail.push_back(line.chars().take(2_000).collect());
                    }
                }
            })
            .map_err(|error| format!("Impossible de démarrer le journal du pont Node : {error}"))?;

        let process_tail = Arc::clone(&stderr_tail);
        thread::Builder::new()
            .name("desktop-agent-script-process".to_owned())
            .spawn(move || {
                if let Ok(status) = child.wait() {
                    if !status.success() {
                        let diagnostics = process_tail
                            .lock()
                            .map(|tail| tail.iter().cloned().collect::<Vec<_>>().join("\n"))
                            .unwrap_or_default();
                        let error = if diagnostics.is_empty() {
                            format!("Le pont Node s’est arrêté avec le code {status}.")
                        } else {
                            format!(
                                "Le pont Node s’est arrêté avec le code {status}.\n{diagnostics}"
                            )
                        };
                        let _ = response_tx.send(serde_json::json!({
                            "id": "bridge.error",
                            "error": error
                        }));
                    }
                }
            })
            .map_err(|error| format!("Impossible de surveiller le pont Node : {error}"))?;

        Ok(Self {
            requests: request_tx,
            responses: response_rx,
        })
    }

    pub fn send(&self, request: Value) -> Result<(), String> {
        self.requests
            .send(request)
            .map_err(|_| "Le pont des scripts agents est arrêté.".to_owned())
    }

    pub fn request(&self, id: &str, command: &str, mut payload: Value) -> Result<Value, String> {
        if !payload.is_object() {
            payload = serde_json::json!({});
        }
        let object = payload.as_object_mut().expect("objet JSON créé ci-dessus");
        object.insert("id".to_owned(), serde_json::json!(id));
        object.insert("command".to_owned(), serde_json::json!(command));
        self.send(payload)?;
        loop {
            match self.responses.recv_timeout(Duration::from_secs(300)) {
                Ok(response) if response.get("id").and_then(Value::as_str) == Some(id) => {
                    if let Some(error) = response.get("error").and_then(Value::as_str) {
                        return Err(error.to_owned());
                    }
                    return response
                        .get("result")
                        .cloned()
                        .ok_or_else(|| "Réponse du registre sans résultat.".to_owned());
                }
                Ok(response)
                    if response.get("id").and_then(Value::as_str) == Some("bridge.error") =>
                {
                    return Err(response
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("Erreur du pont Node.")
                        .to_owned());
                }
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) => {
                    return Err("Le moteur Node n’a pas répondu en cinq minutes.".to_owned());
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("Le moteur Node du registre agent s’est arrêté.".to_owned());
                }
            }
        }
    }

    pub fn try_recv(&self) -> Result<Option<Value>, String> {
        match self.responses.try_recv() {
            Ok(value) => Ok(Some(value)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err("Le pont des scripts agents ne répond plus.".to_owned())
            }
        }
    }
}

fn forward_json_lines(
    lines: impl IntoIterator<Item = std::io::Result<String>>,
    sender: &Sender<Value>,
) {
    for (index, line) in lines.into_iter().enumerate() {
        let line_number = index + 1;
        let response = match line {
            Ok(line) => serde_json::from_str::<Value>(&line).map_err(|error| {
                format!(
                    "Ligne JSON illisible sur stdout du pont Node (ligne {line_number}) : {error}"
                )
            }),
            Err(error) => Err(format!(
                "Erreur de lecture de stdout du pont Node (ligne {line_number}) : {error}"
            )),
        };
        match response {
            Ok(value) => {
                if sender.send(value).is_err() {
                    break;
                }
            }
            Err(error) => {
                let _ = sender.send(serde_json::json!({
                    "id": "bridge.error",
                    "error": error,
                }));
                break;
            }
        }
    }
}

pub(crate) fn distribution_root(executable: &Path) -> Result<PathBuf, String> {
    for candidate in executable.ancestors() {
        if candidate.join("tools/agent-script-registry.mjs").is_file()
            && candidate
                .join("native/track-content-desktop/script-bridge.mjs")
                .is_file()
        {
            return Ok(candidate.to_path_buf());
        }
    }
    Err(
        "Impossible de localiser le catalogue des scripts agents installé à côté de l’application."
            .to_owned(),
    )
}

fn node_executable(root: &Path, allow_path_fallback: bool) -> Result<PathBuf, String> {
    let bundled = root.join("runtime/node.exe");
    if bundled.is_file() {
        return Ok(bundled);
    }
    if allow_path_fallback {
        return Ok(PathBuf::from("node"));
    }
    Err(format!(
        "Runtime Desktop incomplet : Node.js embarqué absent de {}.",
        bundled.display()
    ))
}

pub(crate) fn runtime_search_path(
    root: &Path,
    existing: Option<OsString>,
) -> Result<OsString, String> {
    let mut paths = vec![root.join("runtime"), root.join("runtime/python")];
    if let Some(existing) = existing {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths)
        .map_err(|error| format!("Impossible de préparer le PATH du runtime Desktop : {error}"))
}

fn desktop_ffmpeg_path(root: &Path) -> PathBuf {
    root.join("runtime/ffmpeg.exe")
}

fn apply_bundled_ffmpeg_environment(command: &mut Command, root: &Path) {
    let ffmpeg = desktop_ffmpeg_path(root);
    if ffmpeg.is_file() {
        command
            .env("FFMPEG_PATH", &ffmpeg)
            .env("FFMPEG_BIN", &ffmpeg)
            .env("TRACK_CONTENT_DESKTOP_FFMPEG_PATH", ffmpeg);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_bundled_ffmpeg_environment, desktop_ffmpeg_path, forward_json_lines, node_executable,
        runtime_search_path,
    };
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::mpsc;

    #[test]
    fn malformed_stdout_response_emits_bridge_error_with_line_context() {
        let (sender, receiver) = mpsc::channel();
        forward_json_lines([Ok("{not valid json".to_owned())], &sender);

        let response = receiver.try_recv().expect("bridge.error should be emitted");
        assert_eq!(
            response.get("id").and_then(|value| value.as_str()),
            Some("bridge.error")
        );
        let error = response
            .get("error")
            .and_then(|value| value.as_str())
            .unwrap();
        assert!(error.contains("JSON illisible"));
        assert!(error.contains("ligne 1"));
    }

    #[test]
    fn stdout_read_error_emits_bridge_error_with_cause() {
        let (sender, receiver) = mpsc::channel();
        let read_error = std::io::Error::other("synthetic read failure");
        forward_json_lines([Err(read_error)], &sender);

        let response = receiver.try_recv().expect("bridge.error should be emitted");
        assert_eq!(
            response.get("id").and_then(|value| value.as_str()),
            Some("bridge.error")
        );
        let error = response
            .get("error")
            .and_then(|value| value.as_str())
            .unwrap();
        assert!(error.contains("Erreur de lecture"));
        assert!(error.contains("synthetic read failure"));
    }

    #[test]
    fn release_runtime_requires_bundled_node_while_development_can_use_path() {
        let root = std::env::temp_dir().join(format!(
            "track-content-node-runtime-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(
            node_executable(&root, true).unwrap(),
            std::path::PathBuf::from("node")
        );
        assert!(
            node_executable(&root, false)
                .unwrap_err()
                .contains("Node.js embarqué absent")
        );
        fs::create_dir_all(root.join("runtime")).unwrap();
        fs::write(root.join("runtime/node.exe"), "test-runtime").unwrap();
        assert_eq!(
            node_executable(&root, false).unwrap(),
            root.join("runtime/node.exe")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn installed_runtime_path_exposes_bundled_tools_and_ffmpeg() {
        let root = PathBuf::from(r"C:\TrackContent\Programs\Track Content Desktop");
        let existing = OsString::from(r"C:\Windows\System32");
        let combined = runtime_search_path(&root, Some(existing)).unwrap();
        let entries: Vec<PathBuf> = std::env::split_paths(&combined).collect();
        assert_eq!(entries[0], root.join("runtime"));
        assert_eq!(entries[1], root.join("runtime/python"));
        assert_eq!(entries[2], PathBuf::from(r"C:\Windows\System32"));
        assert_eq!(desktop_ffmpeg_path(&root), root.join("runtime/ffmpeg.exe"));

        let root =
            std::env::temp_dir().join(format!("track-content-ffmpeg-env-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("runtime")).unwrap();
        let bundled_ffmpeg = root.join("runtime/ffmpeg.exe");
        std::fs::write(&bundled_ffmpeg, "test").unwrap();
        let mut command = std::process::Command::new("node.exe");
        apply_bundled_ffmpeg_environment(&mut command, &root);
        for name in [
            "FFMPEG_PATH",
            "FFMPEG_BIN",
            "TRACK_CONTENT_DESKTOP_FFMPEG_PATH",
        ] {
            assert_eq!(
                command
                    .get_envs()
                    .find(|(key, _)| *key == name)
                    .and_then(|(_, value)| value),
                Some(bundled_ffmpeg.as_os_str())
            );
        }
        let chrome = root.join("runtime/hyperframes/chrome/chrome-headless-shell.exe");
        let mut command = std::process::Command::new("node.exe");
        command.env("HYPERFRAMES_BROWSER_PATH", &chrome);
        assert_eq!(
            command
                .get_envs()
                .find(|(key, _)| *key == "HYPERFRAMES_BROWSER_PATH")
                .and_then(|(_, value)| value),
            Some(chrome.as_os_str())
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
