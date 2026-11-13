use std::path::{Path, PathBuf};
use std::{ffi::OsString, fs::File};

use crate::terminal::ManagedProcessSpec;

#[derive(Debug, Clone)]
pub(super) struct StartOutcome {
    pub port: u16,
    pub workspace: PathBuf,
    pub project_name: Option<String>,
}

pub(super) struct PreparedStart {
    pub project_id: String,
    pub outcome: StartOutcome,
    pub process: Option<ManagedProcessSpec>,
    startup_locks: Vec<File>,
}

impl PreparedStart {
    pub(super) fn release_startup_locks(&mut self) {
        self.startup_locks.clear();
    }
}

pub(super) fn prepare_hyperframes_studio(
    project_id: &str,
    create: bool,
) -> Result<PreparedStart, String> {
    let project_root = crate::project_root::discover_canonical_project_root()?;
    let projects = crate::project_registry_sync::read_canonical_projects(&[])?;
    let project = projects
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            format!("Le projet actif {project_id} n’existe pas dans le registre canonique.")
        })?;
    if project.archived {
        return Err(format!(
            "Le projet actif {} est archivé et ne peut pas démarrer HyperFrames Studio.",
            project.title
        ));
    }

    let canonical_root = project_root
        .canonicalize()
        .map_err(|error| format!("Registre project/ inaccessible : {error}"))?;
    let project_dir = canonical_root
        .join(&project.folder_id)
        .canonicalize()
        .map_err(|error| format!("Dossier du projet {} inaccessible : {error}", project.title))?;
    if !project_dir.starts_with(&canonical_root) {
        return Err("Le chemin du projet actif sort du registre canonique.".into());
    }

    let offset = crate::worktree_runtime::hyperframes_port_offset()?;
    let port = project
        .folder_id
        .parse::<u16>()
        .ok()
        .and_then(|folder| (folder < 10000).then_some(folder))
        .and_then(|folder| 13002u16.checked_add(folder))
        .and_then(|port| port.checked_add(offset))
        .ok_or("Le dossier canonique ne permet pas d’attribuer un port HyperFrames unique.")?;
    // Serialize creation as well as service startup. A superseded worker may
    // still be finishing when the user returns to this project.
    let project_start_lock = lock_workspace_start(&project_dir)?;
    let workspace = project_dir.join("production").join("hyperframes");
    if let Some(canonical_workspace) = existing_directory_inside(&workspace, &project_dir)? {
        if !canonical_workspace.starts_with(&project_dir) {
            return Err("Le dossier HyperFrames sort du projet actif.".into());
        }
    } else {
        if !create {
            return Err(
                "Ce projet n’a pas encore d’espace HyperFrames. Utilise Démarrer pour le créer."
                    .into(),
            );
        }
        let runtime_root = hyperframes_runtime_root()?;
        let production_dir = project_dir.join("production");
        if let Some(canonical_production) =
            existing_directory_inside(&production_dir, &project_dir)?
            && !canonical_production.starts_with(&project_dir)
        {
            return Err("Le dossier production sort du projet actif.".into());
        }

        run_hyperframes_cli(
            &runtime_root,
            &project_dir,
            &["init", "production/hyperframes", "--non-interactive"],
        )?;
        let Some(canonical_workspace) = existing_directory_inside(&workspace, &project_dir)? else {
            return Err(format!(
                "Le CLI n’a pas créé le dossier HyperFrames attendu : {}",
                workspace.display()
            ));
        };
        if !canonical_workspace.starts_with(&project_dir) {
            return Err("Le dossier HyperFrames créé sort du projet actif.".into());
        }
    }

    let workspace = workspace
        .canonicalize()
        .map_err(|error| format!("Espace HyperFrames inaccessible : {error}"))?;
    let startup_lock = lock_workspace_start(&workspace)?;
    let mut outcome = StartOutcome {
        port,
        workspace,
        project_name: None,
    };
    if let Ok(name) = probe_project(&outcome) {
        outcome.project_name = Some(name);
        return Ok(PreparedStart {
            project_id: project_id.to_owned(),
            outcome,
            process: None,
            startup_locks: Vec::new(),
        });
    }
    // Never stop or adopt another process just because its port is occupied.
    if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
        || std::net::TcpStream::connect(("::1", port)).is_ok()
    {
        return Err(format!(
            "Le port HyperFrames {port} est occupé par un service dont le dossier ne correspond pas au projet actif."
        ));
    }
    let runtime_root = hyperframes_runtime_root()?;
    let process = hyperframes_preview_process(&runtime_root, &outcome.workspace, project_id, port)?;
    Ok(PreparedStart {
        project_id: project_id.to_owned(),
        outcome,
        process: Some(process),
        startup_locks: vec![project_start_lock, startup_lock],
    })
}

fn hyperframes_preview_process(
    runtime_root: &Path,
    workspace: &Path,
    project_id: &str,
    port: u16,
) -> Result<ManagedProcessSpec, String> {
    let runtime_root = crate::script_bridge::external_process_path(runtime_root);
    let node = crate::script_bridge::node_executable(&runtime_root, cfg!(debug_assertions))?;
    let cli = runtime_root.join("runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs");
    if !cli.is_file() {
        return Err(format!(
            "Le CLI HyperFrames embarqué est introuvable : {}",
            cli.display()
        ));
    }

    let existing_path = std::env::var_os("PATH").unwrap_or_default();
    let runtime_path =
        crate::script_bridge::runtime_search_path(&runtime_root, Some(existing_path))?;
    let browser = runtime_root.join("runtime/hyperframes/chrome/chrome-headless-shell.exe");
    let mut env = vec![
        (OsString::from("PATH"), runtime_path),
        (
            OsString::from("HYPERFRAMES_NO_TELEMETRY"),
            OsString::from("1"),
        ),
        (
            OsString::from("HYPERFRAMES_SKIP_SKILLS"),
            OsString::from("1"),
        ),
    ];
    if browser.is_file() {
        env.push((
            OsString::from("HYPERFRAMES_BROWSER_PATH"),
            crate::script_bridge::external_process_path(&browser).into_os_string(),
        ));
    }

    Ok(ManagedProcessSpec {
        label: format!("HyperFrames Studio · {project_id} · {port}"),
        executable: crate::script_bridge::external_process_path(&node),
        args: vec![
            crate::script_bridge::external_process_path(&cli).into_os_string(),
            OsString::from("preview"),
            OsString::from("--foreground"),
            OsString::from("--json"),
            OsString::from("--port"),
            OsString::from(port.to_string()),
            OsString::from("--no-open"),
        ],
        cwd: crate::script_bridge::external_process_path(workspace),
        env,
        log_path: None,
    })
}

fn lock_workspace_start(workspace: &Path) -> Result<std::fs::File, String> {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(workspace.join(".track-content-preview.lock"))
        .map_err(|error| format!("Verrou de démarrage HyperFrames inaccessible : {error}"))?;
    file.lock().map_err(|error| {
        format!("Le verrou de démarrage HyperFrames est inaccessible : {error}")
    })?;
    Ok(file)
}

pub(super) fn probe_project(endpoint: &StartOutcome) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(format!(
            "http://localhost:{}/__hyperframes_config",
            endpoint.port
        ))
        .send()
        .map_err(|error| {
            if error.is_connect() || error.is_timeout() {
                format!("Connexion au serveur HyperFrames indisponible : {error}")
            } else {
                format!("Requête au serveur HyperFrames échouée : {error}")
            }
        })?
        .error_for_status()
        .map_err(|error| format!("Réponse du serveur HyperFrames refusée : {error}"))?;
    let config: serde_json::Value = response
        .json()
        .map_err(|error| format!("Identité du serveur HyperFrames illisible : {error}"))?;
    let served_dir = config
        .get("projectDir")
        .and_then(serde_json::Value::as_str)
        .ok_or("Le serveur HyperFrames ne déclare pas son dossier.")?;
    let served_dir = Path::new(served_dir)
        .canonicalize()
        .map_err(|error| format!("Dossier servi inaccessible : {error}"))?;
    if config["isHyperframes"] != true || served_dir != endpoint.workspace {
        return Err("Le serveur HyperFrames ne sert pas le dossier du projet actif.".into());
    }
    config
        .get("projectName")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "Le serveur HyperFrames ne déclare pas le nom de son espace.".into())
}

pub(super) fn probe_error_is_transient(error: &str) -> bool {
    error.starts_with("Connexion au serveur HyperFrames indisponible :")
        || error.starts_with("Identité du serveur HyperFrames illisible :")
}

fn hyperframes_runtime_root() -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
    let distribution = crate::script_bridge::distribution_root(&executable)?;
    let cli_relative =
        Path::new("runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs");
    let candidates = [
        distribution.clone(),
        distribution.join("native/track-content-desktop"),
    ];
    candidates
        .into_iter()
        .find(|candidate| candidate.join(cli_relative).is_file())
        .ok_or_else(|| {
            format!(
                "Le CLI HyperFrames embarqué est introuvable dans le bundle Desktop : {}",
                distribution.display()
            )
        })
}

fn existing_directory_inside(
    path: &Path,
    project_dir: &Path,
) -> Result<Option<std::path::PathBuf>, String> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("Impossible de lire {} : {error}", path.display()));
        }
    };
    if !metadata.is_dir() && !metadata.file_type().is_symlink() {
        return Err(format!(
            "Le chemin n’est pas un dossier : {}",
            path.display()
        ));
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Dossier inaccessible {} : {error}", path.display()))?;
    if !canonical.is_dir() {
        return Err(format!(
            "Le chemin n’est pas un dossier : {}",
            path.display()
        ));
    }
    if !canonical.starts_with(project_dir) {
        return Err(format!(
            "Le dossier {} sort du projet actif.",
            path.display()
        ));
    }
    Ok(Some(canonical))
}

fn run_hyperframes_cli(
    runtime_root: &Path,
    working_directory: &Path,
    args: &[&str],
) -> Result<(), String> {
    let runtime_root = crate::script_bridge::external_process_path(runtime_root);
    let runtime_root = runtime_root.as_path();
    let node = crate::script_bridge::node_executable(runtime_root, cfg!(debug_assertions))?;
    let cli = runtime_root.join("runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs");
    if !cli.is_file() {
        return Err(format!(
            "Le CLI HyperFrames embarqué est introuvable : {}",
            cli.display()
        ));
    }

    let existing_path = std::env::var_os("PATH").unwrap_or_default();
    let runtime_path =
        crate::script_bridge::runtime_search_path(runtime_root, Some(existing_path))?;
    let mut command = std::process::Command::new(node);
    command
        .arg(&cli)
        .args(args)
        .current_dir(crate::script_bridge::external_process_path(
            working_directory,
        ))
        .env("PATH", runtime_path)
        .env("HYPERFRAMES_NO_TELEMETRY", "1")
        .env("HYPERFRAMES_SKIP_SKILLS", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let browser = runtime_root.join("runtime/hyperframes/chrome/chrome-headless-shell.exe");
    if browser.is_file() {
        command.env("HYPERFRAMES_BROWSER_PATH", browser);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }

    let output = command
        .output()
        .map_err(|error| format!("Impossible de démarrer le CLI HyperFrames embarqué : {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let diagnostic = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let diagnostic: String = diagnostic.chars().take(1200).collect();
    Err(if diagnostic.is_empty() {
        format!(
            "Le CLI `hyperframes {}` a échoué avec le code {}.",
            args.join(" "),
            output.status
        )
    } else {
        format!(
            "Le CLI `hyperframes {}` a échoué : {diagnostic}",
            args.join(" ")
        )
    })
}
