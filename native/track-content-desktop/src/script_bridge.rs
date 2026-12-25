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

/// Pont unifié : moteur natif Rust en priorité (zéro processus Node au démarrage),
/// et relais paresseux vers `script-bridge.mjs` uniquement pour les 5 commandes legacy
/// (`vectorize.sources`, `captures.sources`, `capcut.audit`, `capcut.transitions.plan`, `capcut.cut.preview`).
pub struct ScriptBridge {
    engine: Arc<crate::native_script_engine::NativeScriptEngine>,
    responses_tx: Sender<Value>,
    responses: Receiver<Value>,
    legacy: Mutex<Option<LegacyNodeBridge>>,
}

struct LegacyNodeBridge {
    requests: Sender<Value>,
}

const MAX_STDERR_LINE_BYTES: usize = 8 * 1024;
const MAX_STDERR_DIAGNOSTIC_BYTES: usize = 2_000;

impl LegacyNodeBridge {
    fn start(response_tx: Sender<Value>) -> Result<Self, String> {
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
        let runtime = runtime_dir(&root);
        let bundled_node = runtime.join("node.exe");
        let data_dir = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); cette version cible Windows.".to_owned())?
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

        let mut command = crate::system_command::background_command(&node);
        command
            .arg(bridge_script)
            .current_dir(&root)
            .env("TRACK_AGENT_SCRIPT_RUNS_DIR", &data_dir)
            .env(
                "TRACK_CONTENT_DESKTOP_DATA_DIR",
                data_dir.parent().unwrap_or(&data_dir),
            )
            .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", &executable)
            .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", &runtime)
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
                runtime.join("hyperframes/chrome/chrome-headless-shell.exe"),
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

        let stderr_tail = Arc::new(Mutex::new(VecDeque::<String>::new()));
        let reader_tail = Arc::clone(&stderr_tail);
        thread::Builder::new()
            .name("desktop-agent-script-stderr".to_owned())
            .spawn(move || {
                forward_stderr(BufReader::new(stderr), &reader_tail);
            })
            .map_err(|error| format!("Impossible de démarrer le journal du pont Node : {error}"))?;

        let process_tail = Arc::clone(&stderr_tail);
        thread::Builder::new()
            .name("desktop-agent-script-process".to_owned())
            .spawn(move || {
                if let Ok(status) = child.wait()
                    && !status.success()
                {
                    let diagnostics = process_tail
                        .lock()
                        .map(|tail| tail.iter().cloned().collect::<Vec<_>>().join("\n"))
                        .unwrap_or_default();
                    let error = if diagnostics.is_empty() {
                        format!("Le pont Node s’est arrêté avec le code {status}.")
                    } else {
                        format!("Le pont Node s’est arrêté avec le code {status}.\n{diagnostics}")
                    };
                    let _ = response_tx.send(serde_json::json!({
                        "id": "bridge.error",
                        "error": error
                    }));
                }
            })
            .map_err(|error| format!("Impossible de surveiller le pont Node : {error}"))?;

        Ok(Self {
            requests: request_tx,
        })
    }
}

impl ScriptBridge {
    pub fn start() -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        let root = distribution_root(&executable)?;
        let node = node_executable(&root, cfg!(debug_assertions))?;
        let desktop_data_dir = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); cette version cible Windows.".to_owned())?
            .join("TrackContent/Desktop");
        let runs_dir = desktop_data_dir.join("agent-script-runs");
        std::fs::create_dir_all(&runs_dir).map_err(|error| {
            format!("Impossible de créer le journal des scripts agents : {error}")
        })?;
        let engine = Arc::new(crate::native_script_engine::NativeScriptEngine::new(
            root,
            runs_dir,
            desktop_data_dir,
            executable,
            node,
        )?);
        let (responses_tx, responses) = mpsc::channel::<Value>();
        Ok(Self {
            engine,
            responses_tx,
            responses,
            legacy: Mutex::new(None),
        })
    }

    fn send_legacy(&self, request: Value) -> Result<(), String> {
        let mut guard = self
            .legacy
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.is_none() {
            *guard = Some(LegacyNodeBridge::start(self.responses_tx.clone())?);
        }
        guard
            .as_ref()
            .ok_or_else(|| "Le pont des scripts agents est arrêté.".to_owned())?
            .requests
            .send(request)
            .map_err(|_| "Le pont des scripts agents est arrêté.".to_owned())
    }

    pub fn send(&self, request: Value) -> Result<(), String> {
        let command = request
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("");
        if crate::native_script_engine::NativeScriptEngine::is_native_command(command) {
            let id = request
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let engine = Arc::clone(&self.engine);
            let tx = self.responses_tx.clone();
            if matches!(command, "diagnostics" | "scheduler.status" | "runs_all" | "runs") {
                thread::Builder::new()
                    .name("native-script-dispatch".to_owned())
                    .spawn(move || {
                        if let Some(res) = engine.dispatch(&request) {
                            let msg = match res {
                                Ok(result) => serde_json::json!({ "id": id, "result": result }),
                                Err(error) => serde_json::json!({ "id": id, "error": error }),
                            };
                            let _ = tx.send(msg);
                        }
                    })
                    .map_err(|e| format!("Impossible de traiter la requête native : {e}"))?;
            } else if let Some(res) = engine.dispatch(&request) {
                let msg = match res {
                    Ok(result) => serde_json::json!({ "id": id, "result": result }),
                    Err(error) => serde_json::json!({ "id": id, "error": error }),
                };
                let _ = tx.send(msg);
            }
            return Ok(());
        }
        self.send_legacy(request)
    }

    pub fn request(&self, id: &str, command: &str, mut payload: Value) -> Result<Value, String> {
        if !payload.is_object() {
            payload = serde_json::json!({});
        }
        let object = payload.as_object_mut().expect("objet JSON créé ci-dessus");
        object.insert("id".to_owned(), serde_json::json!(id));
        object.insert("command".to_owned(), serde_json::json!(command));
        if let Some(result) = self.engine.dispatch(&payload) {
            return result;
        }
        self.send_legacy(payload)?;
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

fn forward_stderr(mut reader: impl BufRead, tail: &Mutex<VecDeque<String>>) {
    let mut line = Vec::new();
    let mut truncated = false;
    loop {
        let (bytes_to_consume, complete_line) = match reader.fill_buf() {
            Ok([]) => {
                if !line.is_empty() || truncated {
                    push_stderr_line(tail, &line, truncated);
                }
                break;
            }
            Ok(available) => {
                let newline = available.iter().position(|byte| *byte == b'\n');
                let bytes_to_consume = newline.map_or(available.len(), |index| index + 1);
                let content_bytes_to_consume = newline.map_or(bytes_to_consume, |index| {
                    if index > 0 && available[index - 1] == b'\r' {
                        index - 1
                    } else {
                        index
                    }
                });
                let remaining = MAX_STDERR_LINE_BYTES
                    .saturating_add(1)
                    .saturating_sub(line.len());
                let bytes_to_keep = remaining.min(content_bytes_to_consume);
                line.extend_from_slice(&available[..bytes_to_keep]);
                truncated |= bytes_to_keep < content_bytes_to_consume;
                (bytes_to_consume, newline.is_some())
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => {
                if !line.is_empty() || truncated {
                    push_stderr_line(tail, &line, truncated);
                }
                push_diagnostic_line(
                    tail,
                    format!("Erreur de lecture de stderr du pont Node : {error}"),
                );
                break;
            }
        };
        reader.consume(bytes_to_consume);
        if complete_line {
            push_stderr_line(tail, &line, truncated);
            line.clear();
            truncated = false;
        }
    }
}

fn push_stderr_line(tail: &Mutex<VecDeque<String>>, bytes: &[u8], truncated: bool) {
    let content = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    let truncated = truncated || content.len() > MAX_STDERR_LINE_BYTES;
    let line = String::from_utf8_lossy(content)
        .trim_end_matches(['\r', '\n'])
        .to_owned();
    let line = if truncated {
        format!("[ligne stderr tronquée après {MAX_STDERR_LINE_BYTES} octets] {line}")
    } else {
        line
    };
    push_diagnostic_line(tail, line);
}

fn push_diagnostic_line(tail: &Mutex<VecDeque<String>>, line: String) {
    let mut line = line;
    if line.len() > MAX_STDERR_DIAGNOSTIC_BYTES {
        let mut boundary = MAX_STDERR_DIAGNOSTIC_BYTES;
        while !line.is_char_boundary(boundary) {
            boundary -= 1;
        }
        line.truncate(boundary);
    }
    let mut tail = tail
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if tail.len() == 40 {
        tail.pop_front();
    }
    tail.push_back(line);
}

pub fn distribution_root(executable: &Path) -> Result<PathBuf, String> {
    if let Some(bundle_root) = executable
        .parent()
        .and_then(|directory| read_development_bundle_root(directory).ok().flatten())
    {
        return Ok(bundle_root);
    }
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

fn read_development_bundle_root(directory: &Path) -> Result<Option<PathBuf>, String> {
    let manifest_path = directory.join("bundle.json");
    let bytes = match std::fs::read(&manifest_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Manifeste du bundle Desktop illisible : {error}")),
    };
    if bytes.len() > 64 * 1024 {
        return Err("Manifeste du bundle Desktop trop volumineux.".into());
    }
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Manifeste du bundle Desktop invalide : {error}"))?;
    if value.get("schema_version").and_then(Value::as_u64) != Some(1)
        || value.get("protocol_version").and_then(Value::as_u64) != Some(5)
    {
        return Err("Version de bundle Desktop incompatible avec le pont de scripts.".into());
    }
    let Some(root) = value
        .get("development_distribution_root")
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    let root = PathBuf::from(root);
    if !root.is_absolute()
        || !root.join("tools/agent-script-registry.mjs").is_file()
        || !root
            .join("native/track-content-desktop/script-bridge.mjs")
            .is_file()
    {
        return Err(
            "Le dossier source du bundle Desktop ne contient pas le pont de scripts attendu."
                .into(),
        );
    }
    Ok(Some(external_process_path(
        &root.canonicalize().unwrap_or(root),
    )))
}

/// Node 22 cannot resolve its main module from Windows verbatim paths.
/// Keep canonical paths for identity checks and normalize only process inputs.
pub(crate) fn external_process_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let mut components = path.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            let mut normal = match prefix.kind() {
                Prefix::VerbatimDisk(letter) => PathBuf::from(format!("{}:\\", letter as char)),
                Prefix::VerbatimUNC(server, share) => {
                    let mut unc = PathBuf::from(r"\\");
                    unc.push(server);
                    unc.push(share);
                    unc
                }
                _ => return path.to_path_buf(),
            };
            normal.extend(components);
            return normal;
        }
    }
    path.to_path_buf()
}

/// Runtime livré : à la racine du paquet, ou dans l'arbre de développement.
fn runtime_dir(root: &Path) -> PathBuf {
    crate::runtime_paths::resolve_runtime_dir(root).unwrap_or_else(|| root.join("runtime"))
}

pub(crate) fn node_executable(root: &Path, allow_path_fallback: bool) -> Result<PathBuf, String> {
    let bundled = runtime_dir(root).join("node.exe");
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
    let runtime = runtime_dir(root);
    let mut paths = vec![runtime.clone(), runtime.join("python")];
    if let Some(existing) = existing {
        paths.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(paths)
        .map_err(|error| format!("Impossible de préparer le PATH du runtime Desktop : {error}"))
}

fn desktop_ffmpeg_path(root: &Path) -> PathBuf {
    runtime_dir(root).join("ffmpeg.exe")
}

pub(crate) fn apply_bundled_ffmpeg_environment(command: &mut Command, root: &Path) {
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
        MAX_STDERR_LINE_BYTES, apply_bundled_ffmpeg_environment, desktop_ffmpeg_path,
        forward_json_lines, forward_stderr, node_executable, runtime_search_path,
    };
    use std::ffi::OsString;
    use std::fs;
    use std::io::{self, BufReader, Read};
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::mpsc;
    use std::{cell::Cell, collections::VecDeque};

    struct FailingStderrReader<'a> {
        calls: &'a Cell<usize>,
        chunks: VecDeque<io::Result<Vec<u8>>>,
    }

    impl Read for FailingStderrReader<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.calls.set(self.calls.get() + 1);
            match self.chunks.pop_front() {
                Some(Ok(bytes)) => {
                    buffer[..bytes.len()].copy_from_slice(&bytes);
                    Ok(bytes.len())
                }
                Some(Err(error)) => Err(error),
                None => Ok(0),
            }
        }
    }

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
    fn stderr_read_error_is_recorded_and_stops_the_reader() {
        let tail = Mutex::new(VecDeque::new());
        let calls = Cell::new(0);
        let reader = FailingStderrReader {
            calls: &calls,
            chunks: VecDeque::from([
                Err(io::Error::from(io::ErrorKind::Interrupted)),
                Ok(b"diagnostic before failure\npartial before failure".to_vec()),
                Err(io::Error::other("synthetic stderr read failure")),
                Ok(b"line after failure must not be consumed\n".to_vec()),
            ]),
        };
        forward_stderr(BufReader::new(reader), &tail);

        let tail = tail.lock().unwrap();
        assert_eq!(tail.len(), 3);
        assert_eq!(tail[0], "diagnostic before failure");
        assert_eq!(tail[1], "partial before failure");
        assert!(tail[2].contains("Erreur de lecture de stderr"));
        assert!(tail[2].contains("synthetic stderr read failure"));
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn stderr_reader_keeps_draining_after_non_utf8_diagnostic_bytes() {
        let tail = Mutex::new(VecDeque::new());
        forward_stderr(
            BufReader::new(io::Cursor::new(b"diagnostic \xff\nsecond line\n")),
            &tail,
        );

        let tail = tail.lock().unwrap();
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0], "diagnostic \u{fffd}");
        assert_eq!(tail[1], "second line");
    }

    #[test]
    fn stderr_reader_bounds_long_lines_and_continues_draining() {
        let tail = Mutex::new(VecDeque::new());
        let input = format!("{}\nnext line\n", "x".repeat(MAX_STDERR_LINE_BYTES * 2));
        forward_stderr(BufReader::new(io::Cursor::new(input)), &tail);

        let tail = tail.lock().unwrap();
        assert_eq!(tail.len(), 2);
        assert!(tail[0].starts_with("[ligne stderr tronquée après 8192 octets]"));
        assert!(tail[0].len() <= 2_000);
        assert_eq!(tail[1], "next line");
    }

    #[test]
    fn stderr_reader_does_not_mark_a_line_at_the_limit_as_truncated() {
        let tail = Mutex::new(VecDeque::new());
        let calls = Cell::new(0);
        let reader = FailingStderrReader {
            calls: &calls,
            chunks: VecDeque::from([
                Ok(vec![b'x'; MAX_STDERR_LINE_BYTES]),
                Ok(vec![b'\r']),
                Ok(vec![b'\n']),
            ]),
        };
        forward_stderr(BufReader::new(reader), &tail);

        let tail = tail.lock().unwrap();
        assert_eq!(tail.len(), 1);
        assert_eq!(tail[0].len(), 2_000);
        assert!(!tail[0].contains("tronquée"));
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
        let bundled_ffmpeg = root.join("runtime").join("ffmpeg.exe");
        std::fs::write(&bundled_ffmpeg, "test").unwrap();
        let mut command = crate::system_command::background_command("node.exe");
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
        let mut command = crate::system_command::background_command("node.exe");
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

#[cfg(all(test, windows))]
mod process_path_tests {
    use super::external_process_path;
    use std::path::Path;

    #[test]
    fn node_process_paths_preserve_drive_unc_and_unicode() {
        for (input, expected) in [
            (r"C:\Users\équipe\script.mjs", r"C:\Users\équipe\script.mjs"),
            (
                r"\\?\C:\Users\équipe\script.mjs",
                r"C:\Users\équipe\script.mjs",
            ),
            (
                r"\\?\UNC\server\share\équipe\script.mjs",
                r"\\server\share\équipe\script.mjs",
            ),
        ] {
            assert_eq!(external_process_path(Path::new(input)), Path::new(expected));
        }
    }
}
