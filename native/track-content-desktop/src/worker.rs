use crate::domain::{LocalOperation, RunPlan};
use crate::storage::Database;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_FFPROBE_OUTPUT: usize = 1024 * 1024;
const MAX_DATA_BYTES: u64 = 10 * 1024 * 1024;
const MAX_MEDIA_FILES: usize = 1000;
const INHERITED_LEASE_WAIT: Duration = Duration::from_secs(5);
const INHERITED_LEASE_POLL_INTERVAL: Duration = Duration::from_millis(50);

pub(crate) fn hide_background_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = command;
}

pub struct ScheduledMediaOutput {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Run FFmpeg/FFprobe under the same RAM/CPU lease and process tracking used by
/// the rest of Desktop's heavy local work.
pub fn run_scheduled_media_command(
    program: &str,
    args: &[String],
    max_output_bytes: usize,
) -> Result<ScheduledMediaOutput, String> {
    run_scheduled_media_command_inner(program, args, max_output_bytes, None, None)
}

/// Run a scheduled FFmpeg/FFprobe command that can be stopped by its caller.
/// The cancellation flag is checked while waiting for the shared resource
/// lease and while the supervised process is running.
pub fn run_scheduled_media_command_cancellable(
    program: &str,
    args: &[String],
    max_output_bytes: usize,
    cancelled: &AtomicBool,
) -> Result<ScheduledMediaOutput, String> {
    run_scheduled_media_command_inner(program, args, max_output_bytes, Some(cancelled), None)
}

/// Run a scheduled media command with cancellation and a maximum process time.
pub fn run_scheduled_media_command_cancellable_with_timeout(
    program: &str,
    args: &[String],
    max_output_bytes: usize,
    timeout: Duration,
    cancelled: &AtomicBool,
) -> Result<ScheduledMediaOutput, String> {
    if timeout.is_zero() {
        return Err("Le délai maximal de la commande média doit être positif.".into());
    }
    run_scheduled_media_command_inner(
        program,
        args,
        max_output_bytes,
        Some(cancelled),
        Some(timeout),
    )
}

fn run_scheduled_media_command_inner(
    program: &str,
    args: &[String],
    max_output_bytes: usize,
    cancelled: Option<&AtomicBool>,
    timeout: Option<Duration>,
) -> Result<ScheduledMediaOutput, String> {
    if !matches!(program, "ffmpeg" | "ffprobe") {
        return Err("Le scheduler du Studio n’accepte que FFmpeg et FFprobe.".into());
    }
    if cancelled.is_some_and(|cancelled| cancelled.load(Ordering::Acquire)) {
        return Err("La commande média a été annulée.".into());
    }
    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser le worker natif : {error}"))?;
    let install_root = distribution_root(&executable)?;
    let supervisor = install_root.join("native/track-content-desktop/resource-supervisor.mjs");
    let node_executable = node_executable(&install_root, cfg!(debug_assertions))?;
    let desktop_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible; le scheduler du Studio ne peut pas être résolu."
                .to_owned()
        })?
        .join("TrackContent/Desktop");
    let scheduler_dir = crate::worktree_runtime::resource_scheduler_dir()?;
    let mut command = Command::new(&node_executable);
    hide_background_console(&mut command);
    if max_output_bytes == 0 || max_output_bytes > 512 * 1024 * 1024 {
        return Err(
            "La limite de sortie média doit être comprise entre 1 octet et 512 Mio.".into(),
        );
    }
    command
        .current_dir(&install_root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &desktop_data)
        .env("TRACK_RESOURCE_SCHEDULER_DIR", &scheduler_dir)
        .env(
            "TRACK_WORKTREE_IS_PRIMARY",
            if crate::worktree_runtime::is_primary_worktree() {
                "1"
            } else {
                "0"
            },
        )
        .envs(crate::worktree_runtime::worktree_id().map(|id| ("TRACK_WORKTREE_ID", id)))
        .arg(supervisor)
        .args([
            "--process",
            program,
            "--memory-mib",
            "1536",
            "--cpu-threads",
            "2",
            "--lock",
            "native:editing-studio-media",
            "--max-output-bytes",
        ])
        .arg(max_output_bytes.to_string());
    for argument in args {
        command.arg("--arg").arg(argument);
    }
    if let Some(runtime_dir) = node_executable
        .parent()
        .filter(|_| node_executable.is_file())
    {
        let existing_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![runtime_dir.to_path_buf()];
        paths.extend(std::env::split_paths(&existing_path));
        if let Ok(path) = std::env::join_paths(paths) {
            command.env("PATH", path);
        }
    }
    let output = run_scheduled_command(&mut command, max_output_bytes, cancelled, timeout)?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(1200)
            .collect::<String>();
        return Err(if detail.is_empty() {
            format!(
                "Le superviseur du Studio s’est terminé avec le code {}.",
                output.status
            )
        } else {
            detail
        });
    }
    let response: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        format!("Le superviseur média a renvoyé une réponse JSON invalide : {error}")
    })?;
    if response
        .get("output_limit_exceeded")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Err(format!(
            "{program} a dépassé la limite de sortie de {max_output_bytes} octets; le processus a été arrêté."
        ));
    }
    let status = response
        .get("status")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or("Le superviseur média n’a pas renvoyé le code de sortie du processus.")?;
    let decode = |key: &str| -> Result<Vec<u8>, String> {
        use base64::Engine as _;
        let encoded = response
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("Sortie média {key} absente."))?;
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|error| format!("Sortie média {key} illisible : {error}"))
    };
    Ok(ScheduledMediaOutput {
        status,
        stdout: decode("stdout")?,
        stderr: decode("stderr")?,
    })
}

fn run_scheduled_command(
    command: &mut Command,
    max_output_bytes: usize,
    cancelled: Option<&AtomicBool>,
    timeout: Option<Duration>,
) -> Result<std::process::Output, String> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            format!("Impossible de demander un bail média au scheduler partagé : {error}")
        })?;
    let Some(stdout) = child.stdout.take() else {
        terminate_scheduled_process(&mut child, None, None);
        return Err("La sortie du scheduler média n’a pas pu être capturée.".into());
    };
    let Some(stderr) = child.stderr.take() else {
        terminate_scheduled_process(&mut child, None, None);
        return Err("Le journal du scheduler média n’a pas pu être capturé.".into());
    };
    let response_limit = max_output_bytes.saturating_mul(2).saturating_add(64 * 1024);
    let stdout_reader = match thread::Builder::new()
        .name("media-supervisor-stdout".into())
        .spawn(move || read_bounded(stdout, response_limit))
    {
        Ok(reader) => reader,
        Err(error) => {
            terminate_scheduled_process(&mut child, None, None);
            return Err(format!(
                "Impossible de démarrer le lecteur stdout du superviseur média : {error}"
            ));
        }
    };
    let stderr_reader = match thread::Builder::new()
        .name("media-supervisor-stderr".into())
        .spawn(move || read_bounded(stderr, 64 * 1024))
    {
        Ok(reader) => reader,
        Err(error) => {
            terminate_scheduled_process(&mut child, Some(stdout_reader), None);
            return Err(format!(
                "Impossible de démarrer le lecteur stderr du superviseur média : {error}"
            ));
        }
    };

    let started = Instant::now();
    let status = loop {
        if cancelled.is_some_and(|cancelled| cancelled.load(Ordering::Acquire)) {
            let diagnostics = terminate_scheduled_process_with_diagnostics(
                &mut child,
                Some(stdout_reader),
                Some(stderr_reader),
            );
            return Err(include_cleanup_diagnostics(
                "La commande média a été annulée.".into(),
                diagnostics,
            ));
        }
        if timeout.is_some_and(|timeout| started.elapsed() >= timeout) {
            let diagnostics = terminate_scheduled_process_with_diagnostics(
                &mut child,
                Some(stdout_reader),
                Some(stderr_reader),
            );
            return Err(include_cleanup_diagnostics(
                format!(
                    "La commande média a dépassé son délai de {} seconde(s); le processus a été arrêté.",
                    timeout.unwrap_or_default().as_secs_f64()
                ),
                diagnostics,
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let diagnostics = terminate_scheduled_process_with_diagnostics(
                    &mut child,
                    Some(stdout_reader),
                    Some(stderr_reader),
                );
                return Err(include_cleanup_diagnostics(
                    format!("Impossible de suivre le scheduler média : {error}"),
                    diagnostics,
                ));
            }
        }
        thread::sleep(Duration::from_millis(50));
    };

    let stdout = stdout_reader
        .join()
        .map_err(|_| "La lecture du scheduler média a été interrompue.".to_owned())?
        .map_err(|error| format!("Impossible de lire la réponse du scheduler média : {error}"))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "La lecture du journal média a été interrompue.".to_owned())?
        .map_err(|error| format!("Impossible de lire le journal du scheduler média : {error}"))?;
    if stdout.1 {
        return Err("La réponse JSON du scheduler média dépasse sa limite de sécurité.".into());
    }
    let mut stderr_bytes = stderr.0;
    if stderr.1 {
        stderr_bytes.extend_from_slice(b"\n[Journal du scheduler tronque]");
    }
    Ok(std::process::Output {
        status,
        stdout: stdout.0,
        stderr: stderr_bytes,
    })
}

/// Run a media child off the UI thread with cooperative cancellation, a hard
/// deadline, and independent byte caps for stdout and stderr.
///
/// Readers continue draining both pipes while the supervisor polls the child,
/// so reaching a byte cap can terminate the process without leaving a full pipe
/// blocked. On Windows, cancellation targets the child tree before waiting.
pub fn run_media_command_cancellable(
    command: &mut Command,
    max_stdout_bytes: usize,
    max_stderr_bytes: usize,
    timeout: Duration,
    cancelled: Option<&AtomicBool>,
) -> Result<std::process::Output, String> {
    if max_stdout_bytes == 0 || max_stderr_bytes == 0 {
        return Err("Les limites de sortie média doivent être positives.".into());
    }
    if timeout.is_zero() {
        return Err("Le délai maximal de la commande média doit être positif.".into());
    }
    if cancelled.is_some_and(|cancelled| cancelled.load(Ordering::Acquire)) {
        return Err("La commande média a été annulée.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|error| {
        format!("Impossible de démarrer la commande média supervisée : {error}")
    })?;
    let Some(stdout) = child.stdout.take() else {
        terminate_scheduled_process(&mut child, None, None);
        return Err("La sortie de la commande média n’a pas pu être capturée.".into());
    };
    let Some(stderr) = child.stderr.take() else {
        terminate_scheduled_process(&mut child, None, None);
        return Err("Le journal de la commande média n’a pas pu être capturé.".into());
    };
    let stdout_exceeded = Arc::new(AtomicBool::new(false));
    let stderr_exceeded = Arc::new(AtomicBool::new(false));
    let stdout_reader = {
        let exceeded = Arc::clone(&stdout_exceeded);
        match thread::Builder::new()
            .name("media-stdout-reader".into())
            .spawn(move || read_bounded_and_signal(stdout, max_stdout_bytes, exceeded))
        {
            Ok(reader) => reader,
            Err(error) => {
                terminate_scheduled_process(&mut child, None, None);
                return Err(format!(
                    "Impossible de démarrer le lecteur stdout média : {error}"
                ));
            }
        }
    };
    let stderr_reader = {
        let exceeded = Arc::clone(&stderr_exceeded);
        match thread::Builder::new()
            .name("media-stderr-reader".into())
            .spawn(move || read_bounded_and_signal(stderr, max_stderr_bytes, exceeded))
        {
            Ok(reader) => reader,
            Err(error) => {
                terminate_scheduled_process(&mut child, Some(stdout_reader), None);
                return Err(format!(
                    "Impossible de démarrer le lecteur stderr média : {error}"
                ));
            }
        }
    };
    let started = Instant::now();
    let status = loop {
        if cancelled.is_some_and(|cancelled| cancelled.load(Ordering::Acquire)) {
            let diagnostics = terminate_scheduled_process_with_diagnostics(
                &mut child,
                Some(stdout_reader),
                Some(stderr_reader),
            );
            return Err(include_cleanup_diagnostics(
                "La commande média a été annulée; le processus a été arrêté.".into(),
                diagnostics,
            ));
        }
        if stdout_exceeded.load(Ordering::Acquire) || stderr_exceeded.load(Ordering::Acquire) {
            let diagnostics = terminate_scheduled_process_with_diagnostics(
                &mut child,
                Some(stdout_reader),
                Some(stderr_reader),
            );
            return Err(include_cleanup_diagnostics(
                "La commande média a dépassé sa limite de sortie; le processus a été arrêté."
                    .into(),
                diagnostics,
            ));
        }
        if started.elapsed() >= timeout {
            let diagnostics = terminate_scheduled_process_with_diagnostics(
                &mut child,
                Some(stdout_reader),
                Some(stderr_reader),
            );
            return Err(include_cleanup_diagnostics(
                format!(
                    "La commande média a dépassé son délai de {} seconde(s); le processus a été arrêté.",
                    timeout.as_secs_f64()
                ),
                diagnostics,
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(error) => {
                let diagnostics = terminate_scheduled_process_with_diagnostics(
                    &mut child,
                    Some(stdout_reader),
                    Some(stderr_reader),
                );
                return Err(include_cleanup_diagnostics(
                    format!("Impossible de suivre la commande média : {error}"),
                    diagnostics,
                ));
            }
        }
    };

    let stdout = stdout_reader
        .join()
        .map_err(|_| "La lecture de stdout média a été interrompue.".to_owned())?
        .map_err(|error| format!("Impossible de lire stdout média : {error}"))?;
    let stderr = stderr_reader
        .join()
        .map_err(|_| "La lecture de stderr média a été interrompue.".to_owned())?
        .map_err(|error| format!("Impossible de lire stderr média : {error}"))?;
    if stdout.1 || stderr.1 {
        return Err("La commande média a dépassé sa limite de sortie.".into());
    }
    Ok(std::process::Output {
        status,
        stdout: stdout.0,
        stderr: stderr.0,
    })
}

fn read_bounded_and_signal<R: Read>(
    mut reader: R,
    limit: usize,
    exceeded: Arc<AtomicBool>,
) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::with_capacity(limit.min(16 * 1024));
    let mut scratch = [0_u8; 8192];
    let mut truncated = false;
    loop {
        let count = reader.read(&mut scratch)?;
        if count == 0 {
            break;
        }
        let available = limit.saturating_sub(kept.len());
        let to_keep = available.min(count);
        kept.extend_from_slice(&scratch[..to_keep]);
        if to_keep < count {
            truncated = true;
            exceeded.store(true, Ordering::Release);
        }
    }
    Ok((kept, truncated))
}

fn terminate_scheduled_process(
    child: &mut std::process::Child,
    stdout_reader: Option<thread::JoinHandle<std::io::Result<(Vec<u8>, bool)>>>,
    stderr_reader: Option<thread::JoinHandle<std::io::Result<(Vec<u8>, bool)>>>,
) {
    let _ = terminate_scheduled_process_with_diagnostics(child, stdout_reader, stderr_reader);
}

fn terminate_scheduled_process_with_diagnostics(
    child: &mut std::process::Child,
    stdout_reader: Option<thread::JoinHandle<std::io::Result<(Vec<u8>, bool)>>>,
    stderr_reader: Option<thread::JoinHandle<std::io::Result<(Vec<u8>, bool)>>>,
) -> Vec<String> {
    let mut diagnostics = Vec::new();
    let already_exited = match child.try_wait() {
        Ok(Some(_)) => true,
        Ok(None) => false,
        Err(error) => {
            diagnostics.push(format!("consultation du processus avant arrêt : {error}"));
            false
        }
    };
    if !already_exited {
        #[cfg(windows)]
        {
            let mut command = Command::new("taskkill.exe");
            hide_background_console(&mut command);
            let process_id = child.id().to_string();
            let stopped_tree = command
                .args(["/PID"])
                .arg(process_id)
                .args(["/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let stopped_tree = match stopped_tree {
                Ok(status) if status.success() => true,
                Ok(status) => {
                    diagnostics.push(format!("taskkill a renvoyé {status}"));
                    false
                }
                Err(error) => {
                    diagnostics.push(format!("taskkill n’a pas démarré : {error}"));
                    false
                }
            };
            if !stopped_tree {
                if let Err(error) = child.kill() {
                    if child.try_wait().ok().flatten().is_none() {
                        diagnostics.push(format!("arrêt direct du processus impossible : {error}"));
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            #[cfg(unix)]
            {
                let stopped_tree = i32::try_from(child.id()).is_ok_and(|process_id| {
                    // The child was started in its own process group; a negative
                    // PID sends SIGKILL to that group and every inherited child.
                    unsafe { libc::kill(-process_id, libc::SIGKILL) == 0 }
                });
                if !stopped_tree {
                    let error = std::io::Error::last_os_error();
                    if let Err(kill_error) = child.kill() {
                        if child.try_wait().ok().flatten().is_none() {
                            diagnostics.push(format!(
                                "arrêt du groupe média impossible : {error}; arrêt du processus impossible : {kill_error}"
                            ));
                        }
                    }
                }
            }
            #[cfg(not(unix))]
            if let Err(error) = child.kill() {
                if child.try_wait().ok().flatten().is_none() {
                    diagnostics.push(format!("arrêt du processus impossible : {error}"));
                }
            }
        }
    }
    if let Err(error) = child.wait() {
        diagnostics.push(format!("attente du processus impossible : {error}"));
    }
    for reader in [stdout_reader, stderr_reader].into_iter().flatten() {
        match reader.join() {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => diagnostics.push(format!("lecture d’un flux impossible : {error}")),
            Err(_) => diagnostics.push("un lecteur de flux s’est interrompu anormalement".into()),
        }
    }
    diagnostics
}

fn include_cleanup_diagnostics(mut primary: String, diagnostics: Vec<String>) -> String {
    if !diagnostics.is_empty() {
        primary.push_str(" Nettoyage incomplet : ");
        primary.push_str(&diagnostics.join("; "));
    }
    primary
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaInspectionErrorKind {
    InvalidInput,
    Io,
    ToolUnavailable,
    Cancelled,
    TimedOut,
    OutputLimit,
    ProcessFailed,
    InvalidOutput,
}

impl MediaInspectionErrorKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::InvalidInput => "Entrée invalide",
            Self::Io => "Erreur d’E/S",
            Self::ToolUnavailable => "FFprobe indisponible",
            Self::Cancelled => "Inspection FFprobe annulée",
            Self::TimedOut => "Délai FFprobe dépassé",
            Self::OutputLimit => "Limite de sortie FFprobe dépassée",
            Self::ProcessFailed => "Échec du processus FFprobe",
            Self::InvalidOutput => "Sortie FFprobe invalide",
        }
    }
}

#[derive(Debug)]
pub struct MediaInspectionError {
    kind: MediaInspectionErrorKind,
    message: String,
}

impl MediaInspectionError {
    fn new(kind: MediaInspectionErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn kind(&self) -> MediaInspectionErrorKind {
        self.kind
    }

    pub fn user_message(&self) -> String {
        format!("{} : {}", self.kind.label(), self.message)
    }

    pub fn invalid_output(message: impl Into<String>) -> Self {
        Self::new(MediaInspectionErrorKind::InvalidOutput, message)
    }

    pub fn with_context(mut self, context: &str) -> Self {
        self.message.insert_str(0, context);
        self
    }

    pub fn with_suffix(mut self, suffix: &str) -> Self {
        self.message.push_str(suffix);
        self
    }

    #[cfg(test)]
    fn with_cleanup_diagnostics(self, diagnostics: &[String]) -> Self {
        if diagnostics.is_empty() {
            self
        } else {
            self.with_suffix(&format!(
                " Nettoyage FFprobe incomplet : {}",
                diagnostics.join("; ")
            ))
        }
    }
}

impl std::fmt::Display for MediaInspectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for MediaInspectionError {}

pub fn execute_local_checks(plan: RunPlan) -> Result<RunPlan, String> {
    Database::open()?.validate_plan_project(&plan)?;
    let Some(resources) = local_resource_request(&plan)? else {
        return execute_local_checks_inner(plan);
    };
    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser le worker natif : {error}"))?;
    let install_root = distribution_root(&executable)?;
    let supervisor = install_root.join("native/track-content-desktop/resource-supervisor.mjs");
    if !supervisor.is_file() {
        return Err(format!(
            "Le superviseur de ressources partagé est introuvable : {}",
            supervisor.display()
        ));
    }
    let node_executable = node_executable(&install_root, cfg!(debug_assertions))?;
    let desktop_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le scheduler Desktop ne peut pas être résolu.".to_owned()
        })?
        .join("TrackContent/Desktop");
    let scheduler_dir = crate::worktree_runtime::resource_scheduler_dir()?;
    let mut command = Command::new(&node_executable);
    hide_background_console(&mut command);
    command
        .current_dir(&install_root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", &desktop_data)
        .env("TRACK_RESOURCE_SCHEDULER_DIR", &scheduler_dir)
        .env(
            "TRACK_WORKTREE_IS_PRIMARY",
            if crate::worktree_runtime::is_primary_worktree() {
                "1"
            } else {
                "0"
            },
        )
        .envs(crate::worktree_runtime::worktree_id().map(|id| ("TRACK_WORKTREE_ID", id)))
        .arg(supervisor)
        .args(["--binary"])
        .arg(executable)
        .args(["--run-id", plan.run_id.as_str(), "--memory-mib"])
        .arg(resources.memory_mib.to_string())
        .args(["--cpu-threads"])
        .arg(resources.cpu_threads.to_string());
    if let Some(runtime_dir) = node_executable
        .parent()
        .filter(|_| node_executable.is_file())
    {
        let existing_path = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![runtime_dir.to_path_buf()];
        paths.extend(std::env::split_paths(&existing_path));
        if let Ok(path) = std::env::join_paths(paths) {
            command.env("PATH", path);
        }
    }
    for lock in &resources.locks {
        command.args(["--lock", lock]);
    }
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| {
            format!(
                "Impossible de lancer Node.js pour demander un bail au scheduler partagé : {error}"
            )
        })?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(1000)
            .collect::<String>();
        return Err(if detail.is_empty() {
            format!(
                "Le worker natif supervisé s’est terminé avec le code {}.",
                output.status
            )
        } else {
            detail
        });
    }
    if !output.stderr.is_empty() {
        eprintln!("{}", String::from_utf8_lossy(&output.stderr).trim());
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Le superviseur natif a renvoyé un plan JSON invalide : {error}"))
}

pub fn execute_checks_with_inherited_lease(run_id: &str) -> Result<RunPlan, String> {
    let database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    database.validate_plan_project(&plan)?;
    let resources = local_resource_request(&plan)?;
    if let Some(resources) = resources {
        verify_inherited_lease(&resources)?;
    }
    execute_local_checks_inner(plan)
}

#[derive(Debug)]
struct LocalResourceRequest {
    memory_mib: u32,
    cpu_threads: u32,
    locks: Vec<String>,
}

fn local_resource_request(plan: &RunPlan) -> Result<Option<LocalResourceRequest>, String> {
    let mut memory_mib = 0;
    let mut cpu_threads = 0;
    let mut locks = std::collections::BTreeSet::new();
    let mut has_local_operation = false;
    for task in &plan.tasks {
        if task.local_operation.is_none() {
            continue;
        }
        has_local_operation = true;
        let estimate = task.resource_estimate.as_ref().ok_or_else(|| format!(
            "La tâche locale {} n’a pas d’estimation de ressources; recrée le plan avec une recette v2.", task.id
        ))?;
        memory_mib = memory_mib.max(estimate.memory_mib);
        cpu_threads = cpu_threads.max(estimate.cpu_threads);
        locks.extend(task.resource_locks.iter().cloned());
    }
    if !has_local_operation {
        return Ok(None);
    }
    if memory_mib == 0 || cpu_threads == 0 {
        return Err("Le plan local déclare un budget RAM/CPU nul.".to_owned());
    }
    Ok(Some(LocalResourceRequest {
        memory_mib,
        cpu_threads,
        locks: locks.into_iter().collect(),
    }))
}

fn verify_inherited_lease(request: &LocalResourceRequest) -> Result<(), String> {
    let encoded = std::env::var("TRACK_CONTENT_RESOURCE_LEASE").map_err(|_| {
        "Exécution refusée : le worker natif doit hériter d’un bail du scheduler partagé."
            .to_owned()
    })?;
    let lease: Value = serde_json::from_str(&encoded)
        .map_err(|_| "Le bail de ressources hérité n’est pas un JSON valide.".to_owned())?;
    let lease_id = lease
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "Le bail de ressources hérité ne contient pas d’identifiant.".to_owned())?;
    if lease_id.len() != 36
        || !lease_id
            .chars()
            .all(|character| character.is_ascii_hexdigit() || character == '-')
    {
        return Err("Le bail de ressources hérité ne contient pas d’identifiant.".to_owned());
    }
    let resources = lease
        .get("resources")
        .ok_or_else(|| "Le bail hérité ne contient aucun budget.".to_owned())?;
    validate_lease_budget(resources, request)?;

    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser le worker natif : {error}"))?;
    let distribution = distribution_root(&executable)?;
    let working_directory = std::env::current_dir()
        .map_err(|error| format!("Impossible de résoudre le dossier du scheduler : {error}"))?;
    let scheduler_override = Some(crate::worktree_runtime::resource_scheduler_dir()?);
    let desktop_data = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR").map(PathBuf::from);
    let lease_path = resource_scheduler_root(
        &distribution,
        &working_directory,
        scheduler_override.as_deref(),
        desktop_data.as_deref(),
    )
    .join("leases")
    .join(format!("{lease_id}.json"));
    let started = Instant::now();
    verify_inherited_lease_file(
        &lease_path,
        lease_id,
        request,
        std::process::id(),
        || started.elapsed(),
        |path| fs::read(path),
        thread::sleep,
    )
}

fn verify_inherited_lease_file(
    lease_path: &Path,
    lease_id: &str,
    request: &LocalResourceRequest,
    expected_pid: u32,
    mut elapsed: impl FnMut() -> Duration,
    mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
    mut wait: impl FnMut(Duration),
) -> Result<(), String> {
    let mut last_read_error = None;
    loop {
        match read(lease_path) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(persisted) => {
                    // A readable record supersedes any transient read or parse failure.
                    last_read_error = None;
                    let same_lease = persisted.get("id").and_then(Value::as_str) == Some(lease_id);
                    let own_pid =
                        persisted
                            .get("pids")
                            .and_then(Value::as_array)
                            .is_some_and(|pids| {
                                pids.iter()
                                    .any(|pid| pid.as_u64() == Some(u64::from(expected_pid)))
                            });
                    if same_lease && own_pid {
                        let persisted_resources = persisted.get("resources").ok_or_else(|| {
                            "Le bail enregistré ne contient aucun budget.".to_owned()
                        })?;
                        return validate_lease_budget(persisted_resources, request);
                    }
                }
                Err(error) => {
                    last_read_error = Some(format!(
                        "Le fichier de bail du scheduler {} contient un JSON invalide : {error}",
                        lease_path.display()
                    ));
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // The scheduler may not have published the lease record yet.
            }
            Err(error) => {
                last_read_error = Some(format!(
                    "Impossible de lire le fichier de bail du scheduler {} : {error}",
                    lease_path.display()
                ));
            }
        }

        if elapsed() >= INHERITED_LEASE_WAIT {
            return Err(last_read_error.unwrap_or_else(|| {
                "Le PID du worker n’apparaît pas dans le fichier actif du scheduler partagé; exécution refusée.".to_owned()
            }));
        }
        wait(INHERITED_LEASE_POLL_INTERVAL);
    }
}

/// Same precedence and relative-path resolution as tools/resource-scheduler.mjs.
fn resource_scheduler_root(
    distribution: &Path,
    cwd: &Path,
    explicit: Option<&Path>,
    data: Option<&Path>,
) -> PathBuf {
    let chosen = if let Some(path) = explicit.filter(|path| !path.as_os_str().is_empty()) {
        path.to_path_buf()
    } else if let Some(path) = data.filter(|path| !path.as_os_str().is_empty()) {
        path.join("resource-scheduler")
    } else {
        distribution.join("work/resource-scheduler")
    };
    if chosen.is_absolute() {
        chosen
    } else {
        cwd.join(chosen)
    }
}

/// Locate the same resource-scheduler layout in development and in a user install.
/// The distributable preserves `tools/` and `native/track-content-desktop/` beside
/// the executable, so no Cargo build directory is required at runtime.
fn distribution_root(executable: &Path) -> Result<PathBuf, String> {
    for candidate in executable.ancestors() {
        if candidate.join("tools/resource-scheduler.mjs").is_file()
            && candidate
                .join("native/track-content-desktop/resource-supervisor.mjs")
                .is_file()
        {
            return Ok(candidate.to_path_buf());
        }
    }
    Err(format!(
        "Dossier d’installation incomplet près de {} : tools/resource-scheduler.mjs et native/track-content-desktop/resource-supervisor.mjs sont requis.",
        executable.display()
    ))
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

fn validate_lease_budget(resources: &Value, request: &LocalResourceRequest) -> Result<(), String> {
    let memory_mib = resources
        .get("memoryMiB")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let cpu_threads = resources
        .get("cpuThreads")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let granted_locks: std::collections::HashSet<&str> = resources
        .get("locks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if memory_mib < u64::from(request.memory_mib)
        || cpu_threads < u64::from(request.cpu_threads)
        || request
            .locks
            .iter()
            .any(|lock| !granted_locks.contains(lock.as_str()))
    {
        return Err(
            "Le bail hérité est inférieur au budget ou aux verrous requis par cette recette."
                .to_owned(),
        );
    }
    Ok(())
}

fn execute_local_checks_inner(plan: RunPlan) -> Result<RunPlan, String> {
    let mut database = Database::open()?;
    database.recover_interrupted()?;
    let mut plan = database.claim_run(&plan.run_id, std::process::id())?;

    let mut any_local = false;
    let mut any_failed = false;
    for index in 0..plan.tasks.len() {
        let operation = plan.tasks[index].local_operation;
        if let Some(operation) = operation {
            any_local = true;
            if plan.tasks[index].status == "completed" && plan.tasks[index].result.is_some() {
                continue;
            }
            let dependencies_ready = plan.tasks[index].depends_on.iter().all(|dependency| {
                plan.tasks
                    .iter()
                    .find(|task| task.id == *dependency)
                    .is_some_and(|task| task.status == "completed")
            });
            if !dependencies_ready {
                let dependency_failed = plan.tasks[index].depends_on.iter().any(|dependency| {
                    plan.tasks
                        .iter()
                        .find(|task| task.id == *dependency)
                        .is_some_and(|task| {
                            task.status == "failed" || task.status == "blocked_dependency"
                        })
                });
                plan.tasks[index].status = if dependency_failed {
                    "blocked_dependency"
                } else {
                    "waiting_dependencies"
                }
                .to_owned();
                plan.tasks[index].error = Some(if dependency_failed {
                    "Une étape précédente a échoué; cette opération est bloquée.".to_owned()
                } else {
                    "Cette opération attend la fin de ses dépendances.".to_owned()
                });
                any_failed |= dependency_failed;
                database.save_progress(&plan)?;
                continue;
            }

            plan.tasks[index].status = "running".to_owned();
            plan.tasks[index].error = None;
            plan.tasks[index].started_at_ms = Some(timestamp_ms());
            plan.tasks[index].finished_at_ms = None;
            plan.tasks[index].duration_ms = None;
            database.save_progress(&plan)?;
            let operation_started = Instant::now();
            match run_operation(&plan, operation) {
                Ok(summary) => {
                    plan.tasks[index].status = "completed".to_owned();
                    plan.tasks[index].result = Some(summary);
                    plan.tasks[index].error = None;
                }
                Err(error) => {
                    plan.tasks[index].status = "failed".to_owned();
                    plan.tasks[index].result = None;
                    plan.tasks[index].error = Some(error);
                    any_failed = true;
                }
            }
            plan.tasks[index].finished_at_ms = Some(timestamp_ms());
            plan.tasks[index].duration_ms = Some(
                operation_started
                    .elapsed()
                    .as_millis()
                    .min(u64::MAX as u128) as u64,
            );
            database.save_progress(&plan)?;
        } else {
            let dependencies_ready = plan.tasks[index].depends_on.iter().all(|dependency| {
                plan.tasks
                    .iter()
                    .find(|task| task.id == *dependency)
                    .is_some_and(|task| task.status == "completed")
            });
            let dependency_failed = plan.tasks[index].depends_on.iter().any(|dependency| {
                plan.tasks
                    .iter()
                    .find(|task| task.id == *dependency)
                    .is_some_and(|task| {
                        task.status == "failed" || task.status == "blocked_dependency"
                    })
            });
            plan.tasks[index].status = if dependency_failed {
                "blocked_dependency".to_owned()
            } else if !dependencies_ready {
                "waiting_dependencies".to_owned()
            } else {
                match plan.tasks[index].executor {
                    crate::domain::ExecutorKind::AgentPlan => "awaiting_agent".to_owned(),
                    crate::domain::ExecutorKind::HumanReview => "awaiting_review".to_owned(),
                    crate::domain::ExecutorKind::ReadOnlyTool => {
                        "unsupported_local_task".to_owned()
                    }
                }
            };
        }
    }

    plan.status = if any_failed {
        "checks_failed".to_owned()
    } else if any_local {
        "checks_completed".to_owned()
    } else {
        "awaiting_agent".to_owned()
    };
    plan.worker_pid = None;
    database.save_progress(&plan)?;
    Ok(plan)
}

fn timestamp_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn run_operation(plan: &RunPlan, operation: LocalOperation) -> Result<String, String> {
    match operation {
        LocalOperation::ProbeMedia => {
            let path = input_path(plan, "application_capture")?;
            probe_media(&path)
        }
        LocalOperation::InventoryMedia => {
            let key = if plan.recipe_id == "hybrid" {
                "existing_media"
            } else {
                "source_media"
            };
            let path = input_path(plan, key)?;
            inventory_media(&path)
        }
        LocalOperation::InspectDataFile => {
            let path = input_path(plan, "data_source")?;
            inspect_data_file(&path)
        }
    }
}

fn input_path(plan: &RunPlan, key: &str) -> Result<PathBuf, String> {
    let raw = plan
        .inputs
        .get(key)
        .ok_or_else(|| format!("L’entrée locale « {key} » manque dans ce plan."))?;
    let path = PathBuf::from(raw);
    if !path.exists() {
        return Err(format!(
            "La source indiquée n’existe plus : {}",
            path.display()
        ));
    }
    Ok(path)
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbe {
    pub duration_seconds: Option<f64>,
    pub container: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub video_codec: Option<String>,
    pub audio_codecs: Vec<String>,
    pub has_video: bool,
    pub has_audio: bool,
}

/// Bounded, read-only media inspection shared by the local worker and native modules.
pub fn inspect_media_file(path: &Path) -> Result<MediaProbe, MediaInspectionError> {
    inspect_media_file_cancellable(path, &AtomicBool::new(false))
}

pub fn inspect_media_file_cancellable(
    path: &Path,
    cancelled: &AtomicBool,
) -> Result<MediaProbe, MediaInspectionError> {
    let metadata = fs::metadata(path).map_err(|error| {
        let kind = if error.kind() == std::io::ErrorKind::NotFound {
            MediaInspectionErrorKind::InvalidInput
        } else {
            MediaInspectionErrorKind::Io
        };
        MediaInspectionError::new(
            kind,
            format!("Impossible de lire {} : {error}", path.display()),
        )
    })?;
    if !metadata.is_file() {
        return Err(MediaInspectionError::new(
            MediaInspectionErrorKind::InvalidInput,
            format!("La source n’est pas un fichier : {}", path.display()),
        ));
    }
    let mut command = Command::new("ffprobe");
    hide_background_console(&mut command);
    command
        .args(["-v", "error", "-show_entries", "format=duration,format_name:stream=codec_type,codec_name,width,height,avg_frame_rate,r_frame_rate", "-of", "json"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = run_media_command_cancellable(
        &mut command,
        MAX_FFPROBE_OUTPUT,
        32 * 1024,
        Duration::from_secs(30),
        Some(cancelled),
    )
    .map_err(|error| {
        let kind = if cancelled.load(Ordering::Acquire) || error.contains("annulée") {
            MediaInspectionErrorKind::Cancelled
        } else if error.contains("dépassé son délai") {
            MediaInspectionErrorKind::TimedOut
        } else if error.contains("dépassé sa limite de sortie") {
            MediaInspectionErrorKind::OutputLimit
        } else if error.starts_with("Impossible de démarrer") {
            MediaInspectionErrorKind::ToolUnavailable
        } else {
            MediaInspectionErrorKind::Io
        };
        MediaInspectionError::new(kind, error)
    })?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr)
            .trim()
            .chars()
            .take(500)
            .collect::<String>();
        return Err(MediaInspectionError::new(
            MediaInspectionErrorKind::ProcessFailed,
            if detail.is_empty() {
                format!("FFprobe s’est terminé avec le code {}.", output.status)
            } else {
                format!("FFprobe : {detail}")
            },
        ));
    }

    let value: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        MediaInspectionError::invalid_output(format!(
            "La sortie JSON FFprobe est invalide : {error}"
        ))
    })?;
    let format = value.get("format").and_then(Value::as_object);
    let duration_seconds = format
        .and_then(|object| object.get("duration"))
        .and_then(|value| {
            value
                .as_str()
                .and_then(|s| s.parse().ok())
                .or_else(|| value.as_f64())
        });
    let container = format
        .and_then(|object| object.get("format_name"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let streams = value
        .get("streams")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            MediaInspectionError::invalid_output("FFprobe n’a trouvé aucune piste exploitable.")
        })?;
    let video = streams
        .iter()
        .find(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("video"));
    let audio_codecs = streams
        .iter()
        .filter(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("audio"))
        .filter_map(|stream| {
            stream
                .get("codec_name")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect::<Vec<_>>();
    Ok(MediaProbe {
        duration_seconds: duration_seconds.filter(|value| value.is_finite() && *value > 0.0),
        container,
        width: video
            .and_then(|stream| stream.get("width").and_then(Value::as_u64))
            .and_then(|value| u32::try_from(value).ok()),
        height: video
            .and_then(|stream| stream.get("height").and_then(Value::as_u64))
            .and_then(|value| u32::try_from(value).ok()),
        frame_rate: video.and_then(|stream| {
            stream
                .get("avg_frame_rate")
                .and_then(Value::as_str)
                .and_then(parse_frame_rate)
                .or_else(|| {
                    stream
                        .get("r_frame_rate")
                        .and_then(Value::as_str)
                        .and_then(parse_frame_rate)
                })
        }),
        video_codec: video.and_then(|stream| {
            stream
                .get("codec_name")
                .and_then(Value::as_str)
                .map(str::to_owned)
        }),
        has_video: video.is_some(),
        has_audio: !audio_codecs.is_empty(),
        audio_codecs,
    })
}

fn parse_frame_rate(value: &str) -> Option<f64> {
    let (numerator, denominator) = value.split_once('/')?;
    let numerator = numerator.parse::<f64>().ok()?;
    let denominator = denominator.parse::<f64>().ok()?;
    let rate = numerator / denominator;
    (rate.is_finite() && rate > 0.0 && rate <= 1000.0).then_some(rate)
}

fn probe_media(path: &Path) -> Result<String, String> {
    let probe = inspect_media_file(path).map_err(|error| error.user_message())?;
    let container = probe.container.as_deref().unwrap_or("inconnu");
    let duration = probe
        .duration_seconds
        .map(|value| format!("{value:.3}"))
        .unwrap_or_else(|| "inconnue".to_owned());
    let mut streams = Vec::new();
    if let Some(codec) = probe.video_codec.as_deref() {
        streams.push(format!(
            "vidéo: {codec}{}",
            match (probe.width, probe.height) {
                (Some(w), Some(h)) => format!(", {w}×{h}"),
                _ => String::new(),
            }
        ));
    }
    streams.extend(
        probe
            .audio_codecs
            .iter()
            .map(|codec| format!("audio: {codec}")),
    );
    Ok(format!(
        "{} · conteneur {container} · durée {duration} s · {}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("média"),
        streams.join("; ")
    ))
}

fn read_bounded<R: Read>(mut reader: R, limit: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let mut kept = Vec::with_capacity(limit.min(16 * 1024));
    let mut scratch = [0_u8; 8192];
    let mut truncated = false;
    loop {
        let count = reader.read(&mut scratch)?;
        if count == 0 {
            break;
        }
        let available = limit.saturating_sub(kept.len());
        let to_keep = available.min(count);
        kept.extend_from_slice(&scratch[..to_keep]);
        truncated |= to_keep < count;
    }
    Ok((kept, truncated))
}

fn inventory_media(root: &Path) -> Result<String, String> {
    let root_metadata = fs::symlink_metadata(root)
        .map_err(|error| format!("Impossible de lire {} : {error}", root.display()))?;
    if root_metadata.file_type().is_symlink() {
        return Err(
            "La source racine est un lien symbolique; sélectionne le fichier ou dossier réel."
                .to_owned(),
        );
    }
    if root_metadata.is_file() {
        let mut names = Vec::new();
        let count = usize::from(is_media_file(root));
        let bytes = if count == 1 { root_metadata.len() } else { 0 };
        if count == 1 {
            names.push(
                root.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("(nom non UTF-8)")
                    .to_owned(),
            );
        }
        return Ok(inventory_summary(count, bytes, &names, false));
    }
    if !root_metadata.is_dir() {
        return Err("La source n’est ni un fichier standard ni un dossier.".to_owned());
    }

    let mut stack = vec![(root.to_path_buf(), 0_usize)];
    let mut media_count = 0_usize;
    let mut total_bytes = 0_u64;
    let mut names = Vec::new();
    let mut visited_entries = 0_usize;
    let mut truncated = false;
    while let Some((directory, depth)) = stack.pop() {
        if depth > 12 {
            truncated = true;
            continue;
        }
        let entries = fs::read_dir(&directory)
            .map_err(|error| format!("Impossible de lire {} : {error}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| {
                format!(
                    "Impossible de lire une entrée dans {} : {error}",
                    directory.display()
                )
            })?;
            visited_entries += 1;
            if visited_entries > 10_000 {
                truncated = true;
                break;
            }
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path).map_err(|error| {
                format!(
                    "Impossible de lire les métadonnées de {} : {error}",
                    path.display()
                )
            })?;
            if metadata.file_type().is_symlink() {
                continue;
            }
            if metadata.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !metadata.is_file() || !is_media_file(&path) {
                continue;
            }
            media_count += 1;
            total_bytes = total_bytes.saturating_add(metadata.len());
            if names.len() < 10 {
                names.push(
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("(nom non UTF-8)")
                        .to_owned(),
                );
            }
            if media_count >= MAX_MEDIA_FILES {
                truncated = true;
                break;
            }
        }
        if visited_entries > 10_000 || media_count >= MAX_MEDIA_FILES {
            break;
        }
    }
    Ok(inventory_summary(
        media_count,
        total_bytes,
        &names,
        truncated,
    ))
}

fn inventory_summary(count: usize, total_bytes: u64, names: &[String], truncated: bool) -> String {
    let examples = if names.is_empty() {
        "aucun média reconnu".to_owned()
    } else {
        names.join(", ")
    };
    format!(
        "{count} fichier(s) image/vidéo/audio · {} Mio cumulés · exemples : {examples}{}",
        total_bytes / (1024 * 1024),
        if truncated {
            " · inventaire plafonné"
        } else {
            ""
        }
    )
}

fn is_media_file(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        extension.as_str(),
        "mp4"
            | "mov"
            | "mkv"
            | "webm"
            | "avi"
            | "m4v"
            | "mp3"
            | "wav"
            | "m4a"
            | "aac"
            | "flac"
            | "ogg"
            | "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "gif"
            | "bmp"
            | "tif"
            | "tiff"
    )
}

fn inspect_data_file(path: &Path) -> Result<String, String> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "json" => inspect_json(path),
        "csv" => inspect_csv(path),
        extension => Err(format!(
            "Format « .{extension} » non pris en charge; utilise un fichier .json ou .csv."
        )),
    }
}

fn read_small_file(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire les métadonnées de {} : {error}",
            path.display()
        )
    })?;
    if metadata.len() > MAX_DATA_BYTES {
        return Err("Le fichier dépasse la limite d’inspection de 10 Mio.".to_owned());
    }
    let file = fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {} : {error}", path.display()))?;
    let mut bytes = Vec::with_capacity(metadata.len().min(MAX_DATA_BYTES) as usize);
    file.take(MAX_DATA_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de lire {} : {error}", path.display()))?;
    if bytes.len() as u64 > MAX_DATA_BYTES {
        return Err(
            "Le fichier a dépassé la limite d’inspection de 10 Mio pendant la lecture.".to_owned(),
        );
    }
    Ok(bytes)
}

fn inspect_json(path: &Path) -> Result<String, String> {
    let bytes = read_small_file(path)?;
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("JSON invalide : {error}"))?;
    let summary = match &value {
        Value::Array(items) => format!("{} enregistrement(s)", items.len()),
        Value::Object(object) => format!("objet de {} champ(s)", object.len()),
        _ => "valeur JSON scalaire".to_owned(),
    };
    let fields = value
        .as_array()
        .and_then(|items| items.first())
        .and_then(Value::as_object)
        .or_else(|| value.as_object());
    let field_names = fields
        .map(|object| {
            object
                .keys()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|| "aucun champ".to_owned());
    Ok(format!(
        "{} · {summary} · champs : {field_names}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("données")
    ))
}

fn inspect_csv(path: &Path) -> Result<String, String> {
    let bytes = read_small_file(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|error| format!("CSV non UTF-8 : {error}"))?;
    let mut records = 0_usize;
    let mut first_record = Vec::new();
    let mut record = Vec::new();
    let mut in_quotes = false;
    let mut at_field_start = true;
    let data = text.as_bytes();
    let mut index = 0;
    while index < data.len() {
        let byte = data[index];
        if in_quotes {
            if byte == b'"' {
                if data.get(index + 1) == Some(&b'"') {
                    record.push(b'"');
                    index += 1;
                } else {
                    in_quotes = false;
                }
            } else {
                record.push(byte);
            }
        } else {
            match byte {
                b'"' if at_field_start => {
                    in_quotes = true;
                    at_field_start = false;
                }
                b',' => {
                    record.push(0);
                    at_field_start = true;
                }
                b'\n' => {
                    if records == 0 {
                        first_record = std::mem::take(&mut record);
                    }
                    records += 1;
                    record.clear();
                    at_field_start = true;
                }
                b'\r' if data.get(index + 1) == Some(&b'\n') => {}
                b'\r' => {
                    if records == 0 {
                        first_record = std::mem::take(&mut record);
                    }
                    records += 1;
                    record.clear();
                    at_field_start = true;
                }
                other => {
                    record.push(other);
                    at_field_start = false;
                }
            }
        }
        index += 1;
    }
    if in_quotes {
        return Err("CSV invalide : guillemet non fermé.".to_owned());
    }
    if !record.is_empty() || (records == 0 && !data.is_empty()) {
        if records == 0 {
            first_record = record.clone();
        }
        records += 1;
    }
    let headers = first_record
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).trim().to_owned())
        .filter(|field| !field.is_empty())
        .take(20)
        .collect::<Vec<_>>();
    Ok(format!(
        "{} · {} ligne(s) de données · {} colonne(s) · en-têtes : {}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("données"),
        records.saturating_sub(1),
        headers.len(),
        if headers.is_empty() {
            "aucun".to_owned()
        } else {
            headers.join(", ")
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::io::Write;

    const MEDIA_CHILD_MODE: &str = "TRACK_CONTENT_MEDIA_COMMAND_TEST_CHILD";

    fn media_test_child(mode: &str) -> Command {
        let executable = std::env::current_exe().expect("the test executable must be available");
        let mut command = Command::new(executable);
        command
            .args([
                "--exact",
                "worker::tests::media_command_test_child",
                "--nocapture",
            ])
            .env(MEDIA_CHILD_MODE, mode)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    #[test]
    fn media_command_test_child() {
        match std::env::var(MEDIA_CHILD_MODE).as_deref() {
            Ok("sleep") => thread::sleep(Duration::from_secs(15)),
            Ok("noisy") => {
                let mut stdout = std::io::stdout().lock();
                let chunk = [b'x'; 8192];
                loop {
                    stdout
                        .write_all(&chunk)
                        .expect("the parent keeps draining output");
                }
            }
            _ => {}
        }
    }

    #[test]
    fn media_command_timeout_kills_and_reaps_the_child() {
        let started = Instant::now();
        let error = run_media_command_cancellable(
            &mut media_test_child("sleep"),
            1024,
            1024,
            Duration::from_millis(750),
            None,
        )
        .unwrap_err();
        assert!(error.contains("dépassé son délai"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn media_command_cancellation_kills_and_reaps_the_child() {
        let cancelled = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&cancelled);
        let cancel_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            signal.store(true, Ordering::Release);
        });
        let started = Instant::now();
        let error = run_media_command_cancellable(
            &mut media_test_child("sleep"),
            1024,
            1024,
            Duration::from_secs(5),
            Some(&cancelled),
        )
        .unwrap_err();
        cancel_thread
            .join()
            .expect("the cancellation signal completes");
        assert!(error.contains("annulée"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn media_command_output_cap_stops_a_noisy_child() {
        let started = Instant::now();
        let error = run_media_command_cancellable(
            &mut media_test_child("noisy"),
            4096,
            4096,
            Duration::from_secs(5),
            None,
        )
        .unwrap_err();
        assert!(error.contains("limite de sortie"), "{error}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    const TEST_LEASE_ID: &str = "11111111-1111-4111-8111-111111111111";
    const TEST_WORKER_PID: u32 = 4242;

    fn test_resource_request() -> LocalResourceRequest {
        LocalResourceRequest {
            memory_mib: 128,
            cpu_threads: 2,
            locks: vec!["cargo-target:test".to_owned()],
        }
    }

    fn test_lease_record(pids: &[u32]) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "id": TEST_LEASE_ID,
            "pids": pids,
            "resources": {
                "memoryMiB": 128,
                "cpuThreads": 2,
                "locks": ["cargo-target:test"],
            },
        }))
        .unwrap()
    }

    fn verify_test_lease(
        mut read: impl FnMut(&Path) -> std::io::Result<Vec<u8>>,
    ) -> (Result<(), String>, Duration) {
        let elapsed = Cell::new(Duration::ZERO);
        let result = verify_inherited_lease_file(
            Path::new("scheduler/leases/test-lease.json"),
            TEST_LEASE_ID,
            &test_resource_request(),
            TEST_WORKER_PID,
            || elapsed.get(),
            |path| read(path),
            |duration| elapsed.set(elapsed.get().saturating_add(duration)),
        );
        (result, elapsed.get())
    }

    struct FailingReader {
        yielded_data: bool,
    }

    impl Read for FailingReader {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            if !self.yielded_data {
                self.yielded_data = true;
                buffer[..3].copy_from_slice(b"abc");
                return Ok(3);
            }
            Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "injected read failure",
            ))
        }
    }

    #[test]
    fn media_inspection_reports_missing_and_non_file_inputs() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-probe-errors-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&directory).unwrap();
        let missing = directory.join("missing.mp4");

        let missing_input_error = inspect_media_file(&missing).unwrap_err();
        assert_eq!(
            missing_input_error.kind(),
            MediaInspectionErrorKind::InvalidInput
        );
        assert!(
            missing_input_error
                .to_string()
                .contains("Impossible de lire")
        );

        let input_error = inspect_media_file(&directory).unwrap_err();
        assert_eq!(input_error.kind(), MediaInspectionErrorKind::InvalidInput);
        assert!(input_error.to_string().contains("n’est pas un fichier"));

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn media_inspection_user_message_includes_category_and_cause() {
        let error = MediaInspectionError::invalid_output("JSON incomplet");
        assert_eq!(
            error.user_message(),
            "Sortie FFprobe invalide : JSON incomplet"
        );
    }

    #[test]
    fn ffprobe_cleanup_diagnostics_are_appended_to_the_primary_error() {
        let primary = MediaInspectionError::new(
            MediaInspectionErrorKind::TimedOut,
            "FFprobe a dépassé le délai.",
        );
        let combined = primary.with_cleanup_diagnostics(&[
            "arrêt du processus : accès refusé".to_owned(),
            "thread de lecture stdout interrompu".to_owned(),
        ]);

        assert_eq!(combined.kind(), MediaInspectionErrorKind::TimedOut);
        assert_eq!(
            combined.to_string(),
            "FFprobe a dépassé le délai. Nettoyage FFprobe incomplet : arrêt du processus : accès refusé; thread de lecture stdout interrompu"
        );
    }

    #[test]
    fn bounded_reader_propagates_read_errors_after_partial_data() {
        let error = read_bounded(
            FailingReader {
                yielded_data: false,
            },
            8,
        )
        .unwrap_err();

        assert_eq!(error.kind(), std::io::ErrorKind::Other);
        assert_eq!(error.to_string(), "injected read failure");
    }

    #[test]
    fn bounded_reader_preserves_eof_and_truncation_behavior() {
        let (bytes, truncated) = read_bounded(std::io::Cursor::new(b"abc"), 3).unwrap();
        assert_eq!(bytes, b"abc");
        assert!(!truncated);

        let (bytes, truncated) = read_bounded(std::io::Cursor::new(b"abc"), 2).unwrap();
        assert_eq!(bytes, b"ab");
        assert!(truncated);
    }

    #[test]
    fn parses_common_video_frame_rates_without_accepting_invalid_values() {
        assert_eq!(parse_frame_rate("30/1"), Some(30.0));
        assert!((parse_frame_rate("30000/1001").unwrap() - 29.970_029_97).abs() < 0.000_001);
        assert_eq!(parse_frame_rate("0/0"), None);
        assert_eq!(parse_frame_rate("n/a"), None);
        assert_eq!(parse_frame_rate("3000/1"), None);
    }

    #[test]
    fn locates_a_packaged_install_without_a_cargo_target_directory() {
        let root = std::env::temp_dir().join(format!(
            "track-content-install-layout-{}",
            uuid::Uuid::new_v4()
        ));
        let desktop = root.join("native/track-content-desktop");
        fs::create_dir_all(&desktop).unwrap();
        fs::create_dir_all(root.join("tools")).unwrap();
        fs::write(desktop.join("resource-supervisor.mjs"), "").unwrap();
        fs::write(root.join("tools/resource-scheduler.mjs"), "").unwrap();
        let executable = desktop.join("track-content-desktop.exe");

        assert_eq!(distribution_root(&executable).unwrap(), root);

        fs::remove_dir_all(desktop.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn worker_uses_the_same_scheduler_root_as_node_in_a_user_install() {
        let base = std::env::temp_dir().join("scheduler-root-test");
        let distribution = base.join("Programs/Track Content Desktop");
        let data = base.join("TrackContent/Desktop");
        let explicit = base.join("custom-scheduler");
        assert_eq!(
            resource_scheduler_root(&distribution, &distribution, None, Some(&data)),
            data.join("resource-scheduler")
        );
        assert_eq!(
            resource_scheduler_root(&distribution, &distribution, Some(&explicit), Some(&data)),
            explicit
        );
        assert_eq!(
            resource_scheduler_root(
                &distribution,
                &distribution,
                Some(Path::new("relative")),
                Some(&data)
            ),
            distribution.join("relative")
        );
        assert_eq!(
            resource_scheduler_root(
                &distribution,
                &distribution,
                Some(Path::new("")),
                Some(&data)
            ),
            data.join("resource-scheduler")
        );
        assert_eq!(
            resource_scheduler_root(&distribution, &distribution, None, None),
            distribution.join("work/resource-scheduler")
        );
    }

    #[test]
    fn inherited_lease_waits_for_a_missing_record_then_accepts_the_expected_worker() {
        let mut reads = VecDeque::from([
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "lease not published yet",
            )),
            Ok(test_lease_record(&[TEST_WORKER_PID])),
        ]);
        let mut read_count = 0;

        let (result, elapsed) = verify_test_lease(|_| {
            read_count += 1;
            reads.pop_front().expect("test reader has a result")
        });

        assert_eq!(result, Ok(()));
        assert_eq!(read_count, 2);
        assert_eq!(elapsed, INHERITED_LEASE_POLL_INTERVAL);
    }

    #[test]
    fn inherited_lease_reports_io_path_and_cause_after_the_wait_window() {
        let (result, elapsed) = verify_test_lease(|_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected lease read failure",
            ))
        });

        let error = result.unwrap_err();
        assert!(error.contains("test-lease.json"));
        assert!(error.contains("injected lease read failure"));
        assert_eq!(elapsed, INHERITED_LEASE_WAIT);
    }

    #[test]
    fn inherited_lease_reports_json_path_and_decode_cause_after_the_wait_window() {
        let invalid_json = b"{ invalid".to_vec();
        let (result, elapsed) = verify_test_lease(|_| Ok(invalid_json.clone()));

        let error = result.unwrap_err();
        assert!(error.contains("test-lease.json"));
        assert!(error.contains("JSON invalide"));
        assert!(error.contains("line 1 column"));
        assert_eq!(elapsed, INHERITED_LEASE_WAIT);
    }

    #[test]
    fn inherited_lease_without_the_expected_pid_remains_fail_closed() {
        let (result, elapsed) = verify_test_lease(|_| Ok(test_lease_record(&[9876])));

        assert_eq!(
            result.unwrap_err(),
            "Le PID du worker n’apparaît pas dans le fichier actif du scheduler partagé; exécution refusée."
        );
        assert_eq!(elapsed, INHERITED_LEASE_WAIT);
    }

    #[test]
    fn release_worker_requires_bundled_node_while_development_can_use_path() {
        let root = std::env::temp_dir().join(format!(
            "track-content-worker-node-runtime-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(node_executable(&root, true).unwrap(), PathBuf::from("node"));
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
}
