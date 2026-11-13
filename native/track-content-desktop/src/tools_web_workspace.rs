#[cfg(windows)]
use crate::terminal::{ManagedProcessHandle, ManagedProcessSpec};
use eframe::egui;
#[cfg(windows)]
mod project_context;
#[cfg(any(windows, test))]
use serde::Deserialize;
#[cfg(windows)]
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(any(windows, test))]
use std::time::{Duration, Instant};

fn tools_origin() -> String {
    crate::worktree_runtime::app_origin().unwrap_or_else(|_| "http://127.0.0.1:0".to_owned())
}

fn tools_url() -> String {
    format!("{}/tools?tool=reuse", tools_origin())
}

fn tools_session_url() -> String {
    format!("{}/api/desktop/session", tools_origin())
}
#[cfg(windows)]
const TOOLS_IPC_BRIDGE_SCRIPT: &str = "(()=>{try{Object.defineProperty(window,'ipc',{configurable:true,value:{postMessage(value){globalThis.trackContentPostMessage(String(value))}}})}catch{}})();";
#[cfg(any(windows, test))]
const LIFECYCLE_ACK_TIMEOUT: Duration = Duration::from_secs(25);
#[cfg(any(windows, test))]
const MAX_WEB_LIFECYCLE_MESSAGE_BYTES: usize = 4096;
#[cfg(any(windows, test))]
const MAX_WEB_LIFECYCLE_PENDING_COUNT: usize = 1_000_000;
#[cfg(windows)]
const MAX_SESSION_AUTO_RESTARTS: u8 = 2;
#[cfg(windows)]
const CONNECTION_RECOVERY_DELAY: Duration = Duration::from_secs(45);
const TOOLS_DOWNLOAD_EXTENSIONS: &[&str] = &[
    "aac", "avif", "csv", "flac", "gif", "jpeg", "jpg", "json", "m4a", "md", "mov", "mp3", "mp4",
    "ogg", "opus", "pdf", "png", "srt", "svg", "txt", "vtt", "wav", "webm", "webp", "zip",
];

fn lifecycle_ack_is_safe(operation: &str, status: &str, pending_count: usize) -> bool {
    matches!(operation, "close" | "reload" | "surface-change")
        && status == "saved"
        && pending_count == 0
}

#[cfg(any(windows, test))]
fn is_canonical_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    uuid::Uuid::parse_str(value).is_ok_and(|parsed| {
        parsed.to_string() == value
            && matches!(bytes.get(14).copied(), Some(b'1'..=b'8'))
            && matches!(bytes.get(19).copied(), Some(b'8' | b'9' | b'a' | b'b'))
    })
}

#[cfg(any(windows, test))]
fn parse_web_lifecycle_message(uri: &str, body: &str) -> Option<WebLifecycleMessage> {
    if body.len() > MAX_WEB_LIFECYCLE_MESSAGE_BYTES || !tools_lifecycle_url(uri) {
        return None;
    }

    let message = serde_json::from_str::<WebLifecycleMessage>(body).ok()?;
    (message.schema_version == 1
        && is_canonical_uuid(&message.session_id)
        && is_canonical_uuid(&message.request_id)
        && matches!(
            message.operation.as_str(),
            "close" | "reload" | "surface-change"
        )
        && matches!(message.status.as_str(), "saved" | "cached" | "failed")
        && message.pending_count <= MAX_WEB_LIFECYCLE_PENDING_COUNT)
        .then_some(message)
}

#[cfg(any(windows, test))]
fn lifecycle_result_is_current(
    pending: Option<(&str, &str, Instant)>,
    active_session_id: Option<&str>,
    result_session_id: &str,
    result_request_id: &str,
    result_operation: &str,
    received_at: Instant,
) -> bool {
    pending.is_some_and(|(request_id, operation, started_at)| {
        request_id == result_request_id
            && operation == result_operation
            && received_at
                .checked_duration_since(started_at)
                .is_some_and(|elapsed| elapsed < LIFECYCLE_ACK_TIMEOUT)
    }) && active_session_id == Some(result_session_id)
}

fn lifecycle_recovery_action_available(
    document_load_finished: bool,
    recovery_available: bool,
    lifecycle_pending: bool,
) -> bool {
    !lifecycle_pending && (!document_load_finished || recovery_available)
}

fn session_probe_event_is_current(
    event_generation: u64,
    current_generation: u64,
    probe_active: bool,
) -> bool {
    probe_active && event_generation == current_generation
}

#[cfg(windows)]
fn elapsed_label(started_at: Instant) -> String {
    let seconds = started_at.elapsed().as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(windows)]
fn read_log_tail(path: &Path, max_bytes: u64) -> Result<String, String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible de lire le journal : {error}"))?;
    let length = file
        .metadata()
        .map_err(|error| format!("Impossible de lire les métadonnées du journal : {error}"))?
        .len();
    let start = length.saturating_sub(max_bytes);
    file.seek(SeekFrom::Start(start))
        .map_err(|error| format!("Impossible de parcourir le journal : {error}"))?;
    let mut bytes = Vec::with_capacity(length.saturating_sub(start) as usize);
    file.read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de charger le journal : {error}"))?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 {
        if let Some(first_line_end) = text.find('\n') {
            text.drain(..=first_line_end);
        }
    }
    Ok(text)
}

#[cfg(windows)]
fn append_session_log(path: &Path, message: &str) {
    if let Ok(mut log) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = writeln!(log, "[desktop-probe] {message}");
    }
}

#[cfg(windows)]
fn append_session_diagnostic(path: &Path, diagnostic: &SessionDiagnostic) {
    if let Ok(mut log) = std::fs::OpenOptions::new().append(true).open(path) {
        let _ = writeln!(log, "{}", diagnostic.log_line());
    }
}

#[cfg(any(windows, test))]
#[derive(Clone)]
struct SessionDiagnostic {
    code: &'static str,
    stage: &'static str,
    transient: bool,
    message: String,
}

#[cfg(windows)]
impl SessionDiagnostic {
    fn summary(&self) -> String {
        format!(
            "{} · {} · reprise possible : {}",
            self.code,
            self.message,
            if self.transient { "oui" } else { "non" }
        )
    }

    fn log_line(&self) -> String {
        let message = self.message.replace('\r', " ").replace('\n', " ");
        format!(
            "[diagnostic] {}",
            serde_json::json!({
                "code": self.code,
                "stage": self.stage,
                "transient": self.transient,
                "message": message,
            })
        )
    }
}

#[cfg(windows)]
fn latest_session_diagnostic(log: &str) -> Option<(String, String)> {
    log.lines().rev().find_map(|line| {
        let json = line.strip_prefix("[diagnostic] ")?;
        let value = serde_json::from_str::<serde_json::Value>(json).ok()?;
        let mut code = value.get("code")?.as_str()?.to_owned();
        let mut message = value.get("message")?.as_str()?.to_owned();
        if let Some(details) = value.get("details") {
            if let Some(cause_code) = details
                .get("cause_code")
                .and_then(serde_json::Value::as_str)
            {
                code = format!("{code} (cause {cause_code})");
                if let Some(cause) = details.get("cause").and_then(serde_json::Value::as_str) {
                    message = format!("{message} Cause : {cause}.");
                }
            }
        }
        Some((code, message))
    })
}

pub fn tools_navigation_url(target: &str) -> Result<url::Url, String> {
    let parsed = url::Url::parse(target).map_err(|_| "URL Tools invalide.".to_owned())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("Navigation refusée : seules les URL HTTP/HTTPS sans identifiants intégrés sont acceptées.".to_owned());
    }
    Ok(parsed)
}

fn tools_lifecycle_url(target: &str) -> bool {
    let Ok(app_port) = crate::worktree_runtime::app_port() else {
        return false;
    };
    let Ok(parsed) = url::Url::parse(target) else {
        return false;
    };
    parsed.scheme() == "http"
        && parsed.host_str() == Some("127.0.0.1")
        && parsed.port_or_known_default() == Some(app_port)
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && matches!(parsed.path(), "/tools" | "/tools/")
}

fn compatible_tools_session(value: &serde_json::Value) -> Result<(String, String), String> {
    let expected = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        == Some(1)
        && value.get("service_id").and_then(serde_json::Value::as_str)
            == Some("track-content-web-dev")
        && value
            .get("protocol_version")
            .and_then(serde_json::Value::as_u64)
            == Some(1)
        && value.get("environment").and_then(serde_json::Value::as_str) == Some("development")
        && value.get("tools_path").and_then(serde_json::Value::as_str) == Some("/tools")
        && crate::worktree_runtime::worktree_id()
            .as_deref()
            .is_none_or(|expected| {
                value.get("worktree_id").and_then(serde_json::Value::as_str) == Some(expected)
            })
        && value
            .pointer("/persistence/kind")
            .and_then(serde_json::Value::as_str)
            == Some("cloudflare-d1")
        && value
            .pointer("/persistence/ready")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        && value
            .pointer("/persistence/mode")
            .and_then(serde_json::Value::as_str)
            == Some("local-development");
    if !expected {
        return Err(
            "La session locale ne correspond pas au protocole Tools/D1 attendu.".to_owned(),
        );
    }
    let instance_id = value
        .get("instance_id")
        .and_then(serde_json::Value::as_str)
        .filter(|value| uuid::Uuid::parse_str(value).is_ok())
        .ok_or_else(|| {
            "La session locale ne fournit pas un identifiant d’instance UUID valide.".to_owned()
        })?;
    let owner_key = value
        .get("owner_key")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "La session locale ne fournit pas de propriétaire D1.".to_owned())?;
    Ok((instance_id.to_owned(), owner_key.to_owned()))
}

#[cfg(windows)]
fn tools_session_payload_diagnostic(value: &serde_json::Value) -> SessionDiagnostic {
    let diagnostic = |code, stage, transient, message: &'static str| SessionDiagnostic {
        code,
        stage,
        transient,
        message: message.to_owned(),
    };
    if !value.is_object() {
        return diagnostic(
            "SESSION_RESPONSE_INVALID",
            "session-probe",
            false,
            "La réponse JSON de session n’est pas un objet.",
        );
    }
    if value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        != Some(1)
        || value
            .get("protocol_version")
            .and_then(serde_json::Value::as_u64)
            != Some(1)
    {
        return diagnostic(
            "SESSION_PROTOCOL_MISMATCH",
            "session-probe",
            false,
            "La version du protocole de session est incompatible.",
        );
    }
    if value.get("service_id").and_then(serde_json::Value::as_str) != Some("track-content-web-dev")
    {
        return diagnostic(
            "SESSION_SERVICE_MISMATCH",
            "session-probe",
            false,
            "Le service local ne s’identifie pas comme Track Content.",
        );
    }
    if value.get("environment").and_then(serde_json::Value::as_str) != Some("development") {
        return diagnostic(
            "SESSION_ENVIRONMENT_MISMATCH",
            "session-probe",
            false,
            "Le service local n’est pas en environnement développement.",
        );
    }
    if value.get("tools_path").and_then(serde_json::Value::as_str) != Some("/tools") {
        return diagnostic(
            "TOOLS_ROUTE_MISMATCH",
            "session-probe",
            false,
            "La route /tools attendue est absente.",
        );
    }
    if let Some(expected_worktree) = crate::worktree_runtime::worktree_id()
        && value
            .get("worktree_id")
            .and_then(serde_json::Value::as_str)
            != Some(expected_worktree.as_str())
    {
        return diagnostic(
            "WORKTREE_SESSION_MISMATCH",
            "session-probe",
            false,
            "Le port local répond avec une session qui n’annonce pas l’identité du worktree courant.",
        );
    }
    if value
        .pointer("/persistence/kind")
        .and_then(serde_json::Value::as_str)
        != Some("cloudflare-d1")
    {
        return diagnostic(
            "D1_STORAGE_MISMATCH",
            "d1-check",
            false,
            "Le stockage local annoncé n’est pas D1.",
        );
    }
    if value
        .pointer("/persistence/mode")
        .and_then(serde_json::Value::as_str)
        != Some("local-development")
    {
        return diagnostic(
            "D1_MODE_MISMATCH",
            "d1-check",
            false,
            "Le mode de persistance locale est incompatible.",
        );
    }
    if value
        .pointer("/persistence/ready")
        .and_then(serde_json::Value::as_bool)
        != Some(true)
    {
        return diagnostic(
            "D1_NOT_READY",
            "d1-check",
            true,
            "D1 locale en cours d’initialisation.",
        );
    }
    if !value
        .get("instance_id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|instance| uuid::Uuid::parse_str(instance).is_ok())
    {
        return diagnostic(
            "SESSION_INSTANCE_NOT_READY",
            "session-probe",
            true,
            "L’identifiant d’instance n’est pas encore prêt.",
        );
    }
    if !value
        .get("owner_key")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|owner| !owner.is_empty())
    {
        return diagnostic(
            "SESSION_OWNER_NOT_READY",
            "session-probe",
            true,
            "Le propriétaire de session n’est pas encore prêt.",
        );
    }
    diagnostic(
        "SESSION_CONTRACT_MISMATCH",
        "session-probe",
        false,
        "Le contrat de session Tools/D1 est incompatible.",
    )
}

#[cfg(any(windows, test))]
fn tools_session_http_diagnostic(status: u16, body: &str) -> SessionDiagnostic {
    let payload = serde_json::from_str::<serde_json::Value>(body).ok();
    let code = payload.as_ref().and_then(|value| {
        (value
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            == Some(1))
        .then(|| value.pointer("/error/code"))
        .flatten()
        .and_then(serde_json::Value::as_str)
    });
    let error_text = payload
        .as_ref()
        .and_then(|value| value.get("error"))
        .and_then(serde_json::Value::as_str);
    let failure = match code {
        Some("SESSION_ENVIRONMENT_MISMATCH") => Some((
            "SESSION_ENVIRONMENT_MISMATCH",
            "session-probe",
            false,
            "La route Desktop refuse cette instance hors environnement local.",
        )),
        Some("SESSION_USER_UNAVAILABLE") => Some((
            "SESSION_USER_UNAVAILABLE",
            "session-probe",
            false,
            "L’utilisateur de la session locale n’a pas pu être confirmé.",
        )),
        Some("SESSION_AUTH_CHECK_FAILED") => Some((
            "SESSION_AUTH_CHECK_FAILED",
            "session-probe",
            true,
            "La vérification de la session utilisateur locale a échoué.",
        )),
        Some("D1_NOT_READY") => Some((
            "D1_NOT_READY",
            "d1-check",
            true,
            "D1 locale en cours d’initialisation.",
        )),
        Some("D1_UNAVAILABLE") => Some((
            "D1_UNAVAILABLE",
            "d1-check",
            true,
            "La base D1 locale n’est pas disponible dans cette instance.",
        )),
        Some("D1_INITIALIZATION_FAILED") => Some((
            "D1_INITIALIZATION_FAILED",
            "d1-check",
            true,
            "L’initialisation de la base D1 locale a échoué.",
        )),
        Some("D1_PROBE_FAILED") => Some((
            "D1_PROBE_FAILED",
            "d1-check",
            true,
            "La vérification de disponibilité de D1 a échoué.",
        )),
        _ if error_text == Some("La base D1 locale n’a pas confirmé sa disponibilité.") => {
            Some((
                "D1_NOT_READY",
                "d1-check",
                true,
                "D1 locale en cours d’initialisation.",
            ))
        }
        _ if error_text
            == Some("Session Desktop disponible uniquement en développement local.") =>
        {
            Some((
                "SESSION_ENVIRONMENT_MISMATCH",
                "session-probe",
                false,
                "La route Desktop refuse cette instance hors environnement local.",
            ))
        }
        _ => None,
    };
    if let Some((code, stage, transient, message)) = failure {
        return SessionDiagnostic {
            code,
            stage,
            transient,
            message: format!("{message} (HTTP {status})."),
        };
    }
    SessionDiagnostic {
        code: "SESSION_HTTP_ERROR",
        stage: "session-probe",
        transient: status >= 500,
        message: format!("Route de session indisponible (HTTP {status})."),
    }
}

#[cfg(any(windows, test))]
fn tools_session_http_response_diagnostic(
    status: u16,
    body: Result<String, String>,
) -> SessionDiagnostic {
    match body {
        Ok(body) => tools_session_http_diagnostic(status, &body),
        Err(cause) => tools_session_http_body_read_diagnostic(status, &cause),
    }
}

#[cfg(any(windows, test))]
fn tools_session_http_body_read_diagnostic(status: u16, cause: &str) -> SessionDiagnostic {
    SessionDiagnostic {
        code: "SESSION_HTTP_BODY_READ_FAILED",
        stage: "session-probe",
        transient: status >= 500,
        message: format!(
            "Lecture du corps de la réponse HTTP de session impossible (HTTP {status}) : {cause}"
        ),
    }
}

#[cfg(test)]
fn tools_download_name(suggested: &Path, downloads: &Path) -> Option<PathBuf> {
    let extension = suggested
        .extension()
        .and_then(|value| value.to_str())?
        .to_ascii_lowercase();
    if !TOOLS_DOWNLOAD_EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }
    let stem = suggested
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("export");
    let safe_stem = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .take(80)
        .collect::<String>();
    Some(downloads.join(format!(
        "tools-{}-{safe_stem}.{extension}",
        uuid::Uuid::new_v4().simple()
    )))
}

fn tools_download_rejection() -> String {
    "la source, le format ou le dossier d’export est refusé ou indisponible".to_owned()
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusSeverity {
    Info,
    Success,
    Warning,
    Error,
}

#[cfg(windows)]
pub struct Workspace {
    project_context: project_context::ProjectContext,
    overlay_open: bool,
    event_tx: std::sync::mpsc::Sender<BrowserEvent>,
    event_rx: std::sync::mpsc::Receiver<BrowserEvent>,
    status: String,
    status_severity: StatusSeverity,
    pending_browser_error_feedback: Vec<String>,
    current_url: String,
    open_requested: bool,
    session_requested: bool,
    first_open_attempted: bool,
    session_ready: bool,
    session_instance_id: Option<String>,
    owner_key: Option<String>,
    manager: Option<ManagedProcessHandle>,
    session_probe_cancel: Option<Arc<AtomicBool>>,
    session_probe_generation: u64,
    document_load_finished: bool,
    lifecycle_recovery_available: bool,
    view_suspended: bool,
    recovery_confirmation: bool,
    pending_lifecycle: Option<PendingLifecycle>,
    close_ready: bool,
    close_when_loaded: bool,
    surface_change_result: Option<bool>,
    last_download: Option<PathBuf>,
    session_log_path: Option<PathBuf>,
    session_log_tail: String,
    session_log_error: Option<String>,
    session_log_refreshed_at: Option<Instant>,
    session_started_at: Option<Instant>,
    session_probe_status: Option<String>,
    session_auto_restart_count: u8,
    header_visible: bool,
}

#[cfg(windows)]
enum BrowserEvent {
    ProjectContext(serde_json::Value),
    Navigated(String),
    SessionReady(u64, String, String),
    SessionProgress(u64, SessionDiagnostic),
    SessionRecoverySuggested(u64, SessionDiagnostic),
    SessionFailed(u64, SessionDiagnostic, bool),
    NavigationBlocked(String),
    Popup(String),
    DownloadBlocked(String, String),
    DownloadStarted(String),
    Download(String, Option<String>, bool),
    LifecycleResult(String, String, String, String, usize, Instant),
}

#[cfg(windows)]
struct PendingLifecycle {
    request_id: String,
    operation: &'static str,
    started: Instant,
}

#[cfg(any(windows, test))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WebLifecycleMessage {
    schema_version: u32,
    session_id: String,
    request_id: String,
    operation: String,
    status: String,
    pending_count: usize,
}

#[cfg(windows)]
impl Default for Workspace {
    fn default() -> Self {
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        // Browser lifecycle fixtures use a fresh isolated profile and have no
        // authenticated Tools documents. Keep that diagnostic independent of
        // the real D1 save handshake; ordinary builds always prepare Tools.
        let session_requested = !(cfg!(feature = "gui-diagnostics")
            && std::env::var("TRACK_GUI_BROWSER_ONLY").as_deref() == Ok("1")
            && std::env::var("TRACK_GUI_PROJECT_STATE").as_deref() == Ok("empty"));
        Self {
            project_context: Default::default(),
            overlay_open: false,
            event_tx,
            event_rx,
            status: String::new(),
            status_severity: StatusSeverity::Info,
            pending_browser_error_feedback: Vec::new(),
            current_url: String::new(),
            open_requested: false,
            session_requested,
            first_open_attempted: false,
            session_ready: false,
            session_instance_id: None,
            owner_key: None,
            manager: None,
            session_probe_cancel: None,
            session_probe_generation: 0,
            document_load_finished: false,
            lifecycle_recovery_available: false,
            view_suspended: false,
            recovery_confirmation: false,
            pending_lifecycle: None,
            close_ready: false,
            close_when_loaded: false,
            surface_change_result: None,
            last_download: None,
            session_log_path: None,
            session_log_tail: String::new(),
            session_log_error: None,
            session_log_refreshed_at: None,
            session_started_at: None,
            session_probe_status: None,
            session_auto_restart_count: 0,
            header_visible: true,
        }
    }
}

#[cfg(windows)]
impl Workspace {
    pub fn readiness(&self) -> serde_json::Value {
        serde_json::json!({
            "session_ready": self.session_ready,
            "document_loaded": self.document_load_finished,
            "project_context_resolved": self.project_context.is_resolved(),
            "url": self.current_url, "status": self.status,
            "session_probe": self.session_probe_status
        })
    }

    pub fn header_visible(&self) -> bool {
        self.header_visible
    }

    #[cfg(test)]
    pub fn toggle_header(&mut self) {
        self.header_visible = !self.header_visible;
    }

    pub fn session_action_label(&self) -> &'static str {
        if self.manager.is_some() && self.session_probe_cancel.is_some() && !self.session_ready {
            "Démarrage de /tools…"
        } else if self.session_probe_cancel.is_some() {
            "Vérification de /tools…"
        } else if !self.session_ready {
            "Démarrer ou vérifier /tools"
        } else if !self.first_open_attempted || self.view_suspended {
            "Ouvrir /tools"
        } else {
            "Vérifier /tools"
        }
    }

    pub fn session_action_enabled(&self) -> bool {
        self.session_probe_cancel.is_none()
    }

    pub fn request_session_from_toolbar(&mut self) {
        self.session_requested = true;
    }

    pub fn navigate_back(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        let (severity, message) = if !host.has_view(crate::webview_host::Surface::Tools) {
            (
                StatusSeverity::Error,
                "La vue /tools n’est pas encore créée.".to_owned(),
            )
        } else {
            match host.navigate_back(crate::webview_host::Surface::Tools) {
                Ok(()) => (
                    StatusSeverity::Success,
                    "Page précédente ouverte.".to_owned(),
                ),
                Err(error) => (
                    StatusSeverity::Error,
                    format!("Impossible de revenir à la page précédente : {error}"),
                ),
            }
        };
        self.set_status(severity, message);
    }

    pub fn navigate_forward(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        let (severity, message) = if !host.has_view(crate::webview_host::Surface::Tools) {
            (
                StatusSeverity::Error,
                "La vue /tools n’est pas encore créée.".to_owned(),
            )
        } else {
            match host.navigate_forward(crate::webview_host::Surface::Tools) {
                Ok(()) => (StatusSeverity::Success, "Page suivante ouverte.".to_owned()),
                Err(error) => (
                    StatusSeverity::Error,
                    format!("Impossible d’avancer dans l’historique /tools : {error}"),
                ),
            }
        };
        self.set_status(severity, message);
    }

    pub fn reload(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        self.request_lifecycle("reload", host);
    }

    pub fn show_panel_status_ui(&mut self, ui: &mut egui::Ui) {
        if !self.header_visible {
            return;
        }

        if !self.status.is_empty() {
            ui.add_space(5.0);
            let (fill, border, ink, label) = match self.status_severity {
                StatusSeverity::Info => (
                    egui::Color32::from_rgb(239, 246, 255),
                    egui::Color32::from_rgb(191, 219, 254),
                    egui::Color32::from_rgb(30, 64, 110),
                    "INFO",
                ),
                StatusSeverity::Success => (
                    egui::Color32::from_rgb(240, 253, 244),
                    egui::Color32::from_rgb(187, 247, 208),
                    egui::Color32::from_rgb(22, 101, 52),
                    "RÉUSSI",
                ),
                StatusSeverity::Warning => (
                    egui::Color32::from_rgb(255, 251, 235),
                    egui::Color32::from_rgb(253, 230, 138),
                    egui::Color32::from_rgb(146, 64, 14),
                    "À VÉRIFIER",
                ),
                StatusSeverity::Error => (
                    egui::Color32::from_rgb(254, 242, 242),
                    egui::Color32::from_rgb(254, 202, 202),
                    egui::Color32::from_rgb(153, 27, 27),
                    "ERREUR",
                ),
            };
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, border))
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(label).size(10.5).strong().color(ink));
                        ui.separator();
                        ui.label(egui::RichText::new(&self.status).size(12.0).color(ink));
                    });
                });
        }

        if self.owner_key.is_some() || self.last_download.is_some() {
            ui.collapsing("Détails de session et de fichiers", |ui| {
                ui.weak("La session Outils utilise un profil intégré distinct des sessions Chrome/Edge.");
                if let Some(owner) = &self.owner_key {
                    ui.small(format!("Session locale vérifiée · propriétaire D1 : {owner}"));
                }
                if let Some(download) = &self.last_download {
                    ui.horizontal_wrapped(|ui| {
                        ui.small(format!("Dernier téléchargement : {}", download.display()));
                        if ui.small_button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(download.display().to_string());
                        }
                    });
                }
            });
        }
    }

    fn set_status(&mut self, severity: StatusSeverity, message: impl Into<String>) {
        let message = message.into();
        if matches!(severity, StatusSeverity::Warning | StatusSeverity::Error)
            && (self.status_severity != severity || self.status != message)
            && !self
                .pending_browser_error_feedback
                .iter()
                .any(|existing| existing == &message)
        {
            self.pending_browser_error_feedback.push(message.clone());
        }
        self.status = message;
        self.status_severity = severity;
    }

    pub fn take_browser_error_feedback(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_browser_error_feedback)
    }

    /// Returns source-state errors that remain active until the underlying
    /// diagnostic recovers. Event feedback stays in `take_browser_error_feedback`.
    pub fn current_browser_state_errors(&self) -> Vec<String> {
        self.session_log_error.iter().cloned().collect()
    }

    fn request_session_auto_restart(&mut self) -> Result<u8, String> {
        if self.session_auto_restart_count >= MAX_SESSION_AUTO_RESTARTS {
            return Err("Le nombre maximal de relances automatiques est atteint.".to_owned());
        }
        let Some(control) = self.manager.as_ref() else {
            return Err(
                "Le canal de contrôle du superviseur local n’est plus disponible.".to_owned(),
            );
        };
        control
            .send_line("{\"schema_version\":1,\"command\":\"restart-app\"}")
            .map_err(|error| {
                format!("Impossible de demander une relance au superviseur : {error}")
            })?;
        self.session_auto_restart_count += 1;
        Ok(self.session_auto_restart_count)
    }

    fn refresh_session_log(&mut self, force: bool) {
        if !force
            && self
                .session_log_refreshed_at
                .is_some_and(|last| last.elapsed() < Duration::from_millis(500))
        {
            return;
        }
        self.session_log_refreshed_at = Some(Instant::now());
        let Some(path) = self.session_log_path.as_deref() else {
            self.session_log_tail.clear();
            self.session_log_error = None;
            return;
        };
        match read_log_tail(path, 128 * 1024) {
            Ok(tail) => {
                let logged_restarts = tail
                    .lines()
                    .filter(|line| line.contains("[app] relance ") && line.contains("/2 démarrée"))
                    .count()
                    .min(MAX_SESSION_AUTO_RESTARTS as usize)
                    as u8;
                self.session_auto_restart_count =
                    self.session_auto_restart_count.max(logged_restarts);
                self.session_log_tail = tail;
                self.session_log_error = None;
            }
            Err(error) => {
                self.session_log_tail.clear();
                self.session_log_error = Some(error);
            }
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_log(&mut self, show_recovery_modal: bool) -> Result<(), String> {
        let data_root = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
            .map(PathBuf::from)
            .ok_or("Dossier Desktop de diagnostic obligatoire.")?;
        let logs = data_root.join("logs");
        std::fs::create_dir_all(&logs).map_err(|error| error.to_string())?;
        let path = logs.join("tools-session-diagnostic.log");
        std::fs::write(
            &path,
            "[diagnostic] Fixture synthétique du panneau de journal /tools.\n[diagnostic] Aucun serveur local, projet ou brouillon CapCut n’a été ouvert.\n[diagnostic] L’application attribue à la vue CEF intégrée le rectangle restant sous ce panneau.\n",
        )
        .map_err(|error| error.to_string())?;
        self.session_log_path = Some(path);
        self.recovery_confirmation = show_recovery_modal;
        self.refresh_session_log(true);
        Ok(())
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Option<egui::Rect> {
        let has_view = host.has_view(crate::webview_host::Surface::Tools);
        ui.small("CDP access : toujours activé. Récupère l’endpoint avec `browser cdp`.");
        let recovery_action_available = has_view
            && lifecycle_recovery_action_available(
                self.document_load_finished,
                self.lifecycle_recovery_available,
                self.pending_lifecycle.is_some(),
            );
        if self.header_visible && recovery_action_available {
            egui::Frame::new()
                .fill(egui::Color32::WHITE)
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(226, 232, 240),
                ))
                .corner_radius(egui::CornerRadius::same(9))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let label = if self.document_load_finished {
                            "Récupérer /tools…"
                        } else {
                            "Réessayer le chargement…"
                        };
                        if ui.button(label).clicked() {
                            self.recovery_confirmation = true;
                        }
                    });
                });
        }
        if self.header_visible {
            if self.manager.is_some() && self.session_probe_cancel.is_some() && !self.session_ready
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let elapsed = self
                        .session_started_at
                        .map(elapsed_label)
                        .unwrap_or_else(|| "00:00".to_owned());
                    let restarts_remaining = MAX_SESSION_AUTO_RESTARTS
                        .saturating_sub(self.session_auto_restart_count);
                    let retry_state = if restarts_remaining == 1 {
                        "1 relance automatique restante · 3 contrôles de 2 min 05 max".to_owned()
                    } else {
                        format!(
                            "{restarts_remaining} relances automatiques restantes · 3 contrôles de 2 min 05 max"
                        )
                    };
                    ui.strong("Démarrage et vérification de /tools + D1");
                    ui.label(format!("{elapsed} écoulées · {retry_state}"));
                });
                let latest = self
                    .session_log_tail
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("En attente de la première étape du superviseur…");
                ui.small(format!("Dernière étape : {latest}"));
                if let Some(probe_status) = &self.session_probe_status {
                    ui.small(format!("Contrôle de session : {probe_status}"));
                }
            }
        }
        let mut cancel_recovery = false;
        let mut confirm_recovery = false;
        if self.recovery_confirmation {
            let title = if self.document_load_finished {
                "Récupérer /tools ?"
            } else {
                "Réessayer le chargement de /tools ?"
            };
            let modal = egui::Modal::new(egui::Id::new("tools-recovery-confirmation")).show(
                ui.ctx(),
                |ui| {
                    ui.set_min_width(420.0);
                    ui.heading(title);
                    let reason = if self.document_load_finished {
                        "Le document /tools est chargé, mais son shell n’a pas répondu à la requête de cycle de vie."
                    } else {
                        "Le document /tools n’a pas confirmé la fin de son chargement."
                    };
                    ui.label(format!("{reason} Recréer la vue conserve le profil Tools et les données déjà persistées, mais peut perdre des changements restés uniquement en mémoire."));
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            cancel_recovery = true;
                        }
                        if ui.button("Recréer la vue").clicked() {
                            confirm_recovery = true;
                        }
                    });
                },
            );
            if modal.should_close() {
                cancel_recovery = true;
            }
        }
        if cancel_recovery {
            self.recovery_confirmation = false;
        }
        if confirm_recovery {
            self.recovery_confirmation = false;
            self.poll_events(host);
            if self.document_load_finished && !self.lifecycle_recovery_available {
                self.set_status(
                    StatusSeverity::Success,
                    "La page /tools vient de répondre; la vue est conservée.",
                );
            } else if self.pending_lifecycle.is_some() {
                self.set_status(
                    StatusSeverity::Warning,
                    "La vue ne peut pas être recréée pendant un contrôle de sauvegarde.",
                );
            } else if host.close_cef(crate::webview_host::Surface::Tools) {
                self.document_load_finished = false;
                self.lifecycle_recovery_available = false;
                self.view_suspended = true;
                if !self.session_ready {
                    self.session_requested = true;
                }
                self.set_status(StatusSeverity::Info, "Vue /tools recréée à la demande; le profil persistant est conservé et le chargement est relancé après vérification de la session.");
            } else {
                self.set_status(StatusSeverity::Error, "La vue /tools a disparu avant la reprise; utilise « Ouvrir /tools » après vérification de la session.");
            }
        }
        let full = ui.available_size_before_wrap();
        let response = ui.allocate_response(full, egui::Sense::hover());
        if !has_view {
            let painter = ui.painter_at(response.rect);
            painter.rect_filled(
                response.rect,
                egui::CornerRadius::same(9),
                egui::Color32::from_rgb(248, 250, 252),
            );
            painter.rect_stroke(
                response.rect,
                egui::CornerRadius::same(9),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240)),
                egui::StrokeKind::Inside,
            );
            let card_width = response.rect.width().min(560.0).max(0.0);
            let card_height = response.rect.height().min(228.0).max(0.0);
            let card = egui::Rect::from_center_size(
                response.rect.center() + egui::vec2(0.0, -9.0),
                egui::vec2(card_width, card_height),
            );
            painter.rect_filled(card, egui::CornerRadius::same(12), egui::Color32::WHITE);
            painter.rect_stroke(
                card,
                egui::CornerRadius::same(12),
                egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240)),
                egui::StrokeKind::Inside,
            );
            painter.circle_filled(
                egui::pos2(card.center().x, card.top() + 44.0),
                17.0,
                egui::Color32::from_rgb(219, 234, 254),
            );
            painter.text(
                egui::pos2(card.center().x, card.top() + 44.0),
                egui::Align2::CENTER_CENTER,
                "↗",
                egui::FontId::proportional(19.0),
                egui::Color32::from_rgb(37, 99, 235),
            );
            painter.text(
                egui::pos2(card.center().x, card.top() + 91.0),
                egui::Align2::CENTER_CENTER,
                "Préparation de votre espace de production",
                egui::FontId::proportional(20.0),
                egui::Color32::from_rgb(15, 23, 42),
            );
            let description = if self.session_ready {
                "Chargement automatique des Outils web…"
            } else {
                "Démarrage et vérification automatiques du service local…"
            };
            painter.text(
                egui::pos2(card.center().x, card.top() + 123.0),
                egui::Align2::CENTER_CENTER,
                description,
                egui::FontId::proportional(13.0),
                egui::Color32::from_rgb(71, 85, 105),
            );
        }
        Some(response.rect)
    }

    pub fn sync_browser(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        visible: bool,
        rect: Option<egui::Rect>,
        terminal: &mut crate::terminal::Workspace,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        self.poll_cef_events(host);
        self.poll_bridge_events(host);
        self.poll_events(host);
        if self.close_when_loaded && self.document_load_finished && self.pending_lifecycle.is_none()
        {
            self.close_when_loaded = false;
            self.request_lifecycle("close", host);
        }
        self.publish_project_context(host);
        self.poll_manager();
        if let Some(error) = host.cef_failure(crate::webview_host::Surface::Tools) {
            self.set_status(StatusSeverity::Error, error.to_owned());
        }
        if self.session_requested {
            self.session_requested = false;
            if host
                .cef_failure(crate::webview_host::Surface::Tools)
                .is_some()
            {
                // This flag is set by the explicit session toolbar action (or
                // initial startup), never by the per-frame preparation loop.
                host.close_cef(crate::webview_host::Surface::Tools);
                self.document_load_finished = false;
                self.view_suspended = true;
            }
            if let Err(error) = self.start_session(ctx, terminal) {
                self.set_status(StatusSeverity::Error, error);
            }
        }
        if self.session_ready && !self.first_open_attempted {
            self.first_open_attempted = true;
            self.open_requested = true;
        }
        if self.session_ready && self.view_suspended {
            self.open_requested = true;
        }
        if self.open_requested && self.session_ready {
            self.open_requested = false;
            let bounds = rect.unwrap_or_else(|| ctx.content_rect());
            let result = self.open(ctx, frame, bounds, host);
            if let Err(error) = result {
                self.set_status(StatusSeverity::Error, error);
            } else {
                self.view_suspended = false;
            }
        }
        if host.has_view(crate::webview_host::Surface::Tools) {
            if visible && let Err(error) = host.activate_cef(crate::webview_host::Surface::Tools) {
                self.set_status(StatusSeverity::Error, error);
            }
            let visible = visible
                && !self.recovery_confirmation
                && !self.overlay_open
                && self.project_context.is_resolved();
            {
                if let Err(error) = host.sync_cef(
                    crate::webview_host::Surface::Tools,
                    ctx,
                    visible,
                    rect,
                    ctx.pixels_per_point(),
                ) {
                    self.set_status(
                        StatusSeverity::Error,
                        format!("Impossible d’ajuster la vue CEF Tools : {error}"),
                    );
                }
            }
            if let Some(url) = host.url(crate::webview_host::Surface::Tools) {
                self.current_url = url;
            }
            if host
                .url(crate::webview_host::Surface::Tools)
                .is_some_and(|url| tools_lifecycle_url(&url))
            {
                if let Err(error) = host.ensure_ipc_bridge(
                    crate::webview_host::Surface::Tools,
                    &tools_origin(),
                    TOOLS_IPC_BRIDGE_SCRIPT,
                ) {
                    self.set_status(StatusSeverity::Error, error);
                }
            }
            self.poll_bridge_events(host);
            self.poll_cef_events(host);
            self.publish_project_context(host);
        }
    }

    pub fn request_safe_close(
        &mut self,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        if self.close_ready || !host.has_view(crate::webview_host::Surface::Tools) {
            return true;
        }
        if !self.document_load_finished {
            self.close_when_loaded = true;
            self.set_status(
                StatusSeverity::Info,
                "La fermeture sera reprise automatiquement après le chargement et la sauvegarde de /tools.",
            );
            return false;
        }
        self.request_lifecycle("close", host);
        false
    }

    pub fn take_close_ready(&mut self) -> bool {
        // Egui delivers the Close command as a close_requested event on the
        // next frame. Keep the save permission latched until the window exits.
        self.close_ready
    }

    /// Returns `true` only when the Tools view can be hidden immediately. For
    /// a mounted view, callers retain the destination until a lifecycle result
    /// is available; an unready page produces a refusal result.
    pub fn request_prepare_hide(
        &mut self,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        if !host.has_view(crate::webview_host::Surface::Tools) {
            return true;
        }
        if !self.document_load_finished {
            self.set_status(
                StatusSeverity::Warning,
                "Le document /tools n’a pas fini de charger; la bascule reste bloquée.",
            );
            self.surface_change_result = Some(false);
            return false;
        }
        if let Some(pending) = &self.pending_lifecycle {
            self.set_status(StatusSeverity::Warning, format!(
                "Changement d’interface refusé pour l’instant; le contrôle {} est déjà en cours.",
                pending.operation
            ));
            self.surface_change_result = Some(false);
            return false;
        }
        self.surface_change_result = None;
        self.request_lifecycle("surface-change", host);
        false
    }

    pub fn take_surface_change_result(&mut self) -> Option<bool> {
        self.surface_change_result.take()
    }

    pub fn needs_polling(&self) -> bool {
        self.manager.is_some() || self.pending_lifecycle.is_some() || self.close_when_loaded
    }

    pub fn show_task_journal_ui(&mut self, ui: &mut egui::Ui) {
        self.refresh_session_log(false);
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        ui.horizontal(|ui| {
            ui.strong("Journal de la tâche /tools");
            if ui.button("Actualiser").clicked() {
                self.refresh_session_log(true);
            }
            if !self.session_log_tail.is_empty() && ui.button("Copier le journal").clicked() {
                ui.ctx().copy_text(self.session_log_tail.clone());
            }
        });
        if let Some(path) = self.session_log_path.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.weak(path.display().to_string());
                if ui.button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(path.display().to_string());
                }
                if ui.button("Ouvrir dans le Bloc-notes").clicked() {
                    match Command::new("notepad.exe").arg(&path).spawn() {
                        Ok(_) => self.set_status(
                            StatusSeverity::Info,
                            "Journal de cette tâche ouvert dans le Bloc-notes; le panneau reste actualisé en direct.",
                        ),
                        Err(error) => self.set_status(
                            StatusSeverity::Error,
                            format!("Impossible d’ouvrir le journal dans le Bloc-notes : {error}"),
                        ),
                    }
                }
            });
        } else {
            ui.weak("Aucun journal de démarrage n’a encore été créé. Démarre ou vérifie /tools depuis la barre supérieure.");
        }
        if let Some(error) = &self.session_log_error {
            ui.colored_label(egui::Color32::from_rgb(153, 27, 27), error);
        }
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.session_log_tail.is_empty() && self.session_log_error.is_none() {
                    ui.weak("Le superviseur n’a encore écrit aucune ligne.");
                } else if !self.session_log_tail.is_empty() {
                    ui.monospace(&self.session_log_tail);
                }
            });
    }

    fn start_session(
        &mut self,
        ctx: &egui::Context,
        terminal: &mut crate::terminal::Workspace,
    ) -> Result<(), String> {
        if self.manager.is_some() {
            if self.session_probe_cancel.is_some() {
                self.set_status(
                    StatusSeverity::Info,
                    "La session locale est déjà en cours de vérification.",
                );
                return Ok(());
            }
            self.set_status(
                StatusSeverity::Info,
                "Nouvelle vérification de /tools et D1 sur le superviseur local existant…",
            );
            self.session_probe_status =
                Some("Attente de la réponse /api/desktop/session…".to_owned());
            self.session_started_at = Some(Instant::now());
            if let Some(path) = self.session_log_path.as_ref() {
                if let Ok(mut log) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                {
                    let _ = writeln!(
                        log,
                        "\n[desktop] nouvelle vérification de /tools et D1 demandée"
                    );
                }
            }
            return self.start_session_probe();
        }
        let root = desktop_source_root()?;
        let node = root.join("native/track-content-desktop/runtime/node.exe");
        if !node.is_file() && !cfg!(debug_assertions) {
            return Err(format!("Runtime Node du dépôt absent : {}", node.display()));
        }
        let node = if node.is_file() {
            node
        } else {
            PathBuf::from("node")
        };
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR) : le journal de session ne peut pas être créé.".to_owned()
            })?;
        let logs = local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("logs");
        std::fs::create_dir_all(&logs)
            .map_err(|error| format!("Impossible de créer le dossier des diagnostics : {error}"))?;
        let session_id = uuid::Uuid::new_v4().to_string();
        let log_path = logs.join(format!("tools-session-{session_id}.log"));
        let mut log_file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&log_path)
            .map_err(|error| format!("Impossible d’ouvrir le journal de session : {error}"))?;
        writeln!(
            log_file,
            "[desktop] démarrage d’une nouvelle tâche Tools (session {session_id})"
        )
        .map_err(|error| format!("Impossible d’initialiser le journal de session : {error}"))?;
        drop(log_file);
        self.session_log_path = Some(log_path.clone());
        self.session_log_tail.clear();
        self.session_log_error = None;
        self.session_log_refreshed_at = None;
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        let app_port = crate::worktree_runtime::app_port()?.to_string();
        let mut env = vec![
            ("TRACK_APP_PORT".into(), app_port.into()),
            ("TRACK_DESKTOP_SESSION_ID".into(), session_id.clone().into()),
        ];
        if let Some(worktree_id) = crate::worktree_runtime::worktree_id() {
            env.push(("TRACK_WORKTREE_ID".into(), worktree_id.into()));
        }
        if node.is_file() {
            let mut paths = vec![node.parent().unwrap_or(&root).to_path_buf()];
            paths.extend(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            ));
            let path = std::env::join_paths(paths).map_err(|error| {
                format!("Impossible de préparer PATH pour les outils locaux : {error}")
            })?;
            env.push(("PATH".into(), path));
        }
        let manager = terminal
            .start_managed_process_tab(
                ctx,
                ManagedProcessSpec {
                    label: "Outils web · superviseur Node".to_owned(),
                    executable: node.clone(),
                    args: vec![
                        root.join("tools/dev-local.mjs").into_os_string(),
                        "--desktop-managed".into(),
                    ],
                    cwd: root,
                    env,
                    log_path: Some(log_path.clone()),
                },
            )
            .map_err(|error| {
                format!(
                    "Impossible de lancer la session locale avec {} dans le Terminal intégré : {error}",
                    node.display()
                )
            })?;
        self.manager = Some(manager);
        self.session_ready = false;
        self.session_started_at = Some(Instant::now());
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        self.session_auto_restart_count = 0;
        self.session_instance_id = None;
        self.owner_key = None;
        self.document_load_finished = false;
        self.lifecycle_recovery_available = false;
        self.set_status(
            StatusSeverity::Info,
            format!(
                "Démarrage de /tools · journal de cette tâche : {}",
                log_path.display()
            ),
        );

        self.start_session_probe()
    }

    fn start_session_probe(&mut self) -> Result<(), String> {
        self.session_probe_generation = self.session_probe_generation.wrapping_add(1);
        let generation = self.session_probe_generation;
        let watch_post_restart_connection = self.session_auto_restart_count == 1;
        self.session_probe_status = Some("Attente de la réponse /api/desktop/session…".to_owned());
        let cancelled = Arc::new(AtomicBool::new(false));
        self.session_probe_cancel = Some(cancelled.clone());
        let tx = self.event_tx.clone();
        let probe = std::thread::Builder::new()
            .name("desktop-tools-session-probe".to_owned())
            .spawn(move || {
                let client = match reqwest::blocking::Client::builder()
                    .connect_timeout(Duration::from_secs(2))
                    // The local route checks auth and performs a D1 query.
                    // Logs show healthy responses taking up to 2.8 s; 3 s
                    // caused false startup failures and repeated restarts.
                    .timeout(Duration::from_secs(12))
                    .build()
                {
                    Ok(client) => client,
                    Err(error) => {
                        let _ = tx.send(BrowserEvent::SessionFailed(generation, SessionDiagnostic {
                            code: "HTTP_CLIENT_INIT_FAILED",
                            stage: "session-probe",
                            transient: false,
                            message: format!("Client HTTP indisponible : {error}"),
                        }, false));
                        return;
                    }
                };
                let deadline = Instant::now() + Duration::from_secs(125);
                let mut last_diagnostic = SessionDiagnostic {
                    code: "SESSION_PROBE_PENDING",
                    stage: "session-probe",
                    transient: true,
                    message: "Le serveur /tools n’a pas encore répondu.".to_owned(),
                };
                let mut reported_cause = None;
                let mut connection_failure_since = None;
                let mut recovery_suggested = false;
                while Instant::now() < deadline && !cancelled.load(Ordering::Relaxed) {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    match client
                        .get(tools_session_url())
                        .timeout(remaining.min(Duration::from_secs(12)))
                        .send()
                    {
                        Ok(response) if response.status().is_success() => {
                            connection_failure_since = None;
                            match response.json::<serde_json::Value>() {
                                Ok(payload) => match compatible_tools_session(&payload) {
                                    Ok((instance, owner)) => {
                                        let _ = tx.send(BrowserEvent::SessionReady(generation, instance, owner));
                                        return;
                                    }
                                    Err(_) => {
                                        let diagnostic = tools_session_payload_diagnostic(&payload);
                                        if !diagnostic.transient {
                                            let _ = tx.send(BrowserEvent::SessionFailed(generation, diagnostic, false));
                                            return;
                                        }
                                        let signature = format!("{}:{}", diagnostic.code, diagnostic.message);
                                        last_diagnostic = diagnostic;
                                        if reported_cause.as_deref() != Some(signature.as_str()) {
                                            reported_cause = Some(signature);
                                            let _ = tx.send(BrowserEvent::SessionProgress(generation, last_diagnostic.clone()));
                                        }
                                        std::thread::sleep(
                                            deadline
                                                .saturating_duration_since(Instant::now())
                                                .min(Duration::from_millis(600)),
                                        );
                                    }
                                },
                                Err(error) => {
                                    let _ = tx.send(BrowserEvent::SessionFailed(generation, SessionDiagnostic {
                                        code: "SESSION_RESPONSE_INVALID",
                                        stage: "session-probe",
                                        transient: false,
                                        message: format!("Réponse JSON de session illisible : {error}"),
                                    }, false));
                                    return;
                                }
                            }
                        }
                        Ok(response) => {
                            connection_failure_since = None;
                            let status = response.status();
                            let detail = response.text().map_err(|error| error.to_string());
                            let diagnostic =
                                tools_session_http_response_diagnostic(status.as_u16(), detail);
                            if !diagnostic.transient {
                                let _ = tx.send(BrowserEvent::SessionFailed(generation, diagnostic, false));
                                return;
                            }
                            let signature = format!("{}:{}", diagnostic.code, diagnostic.message);
                            last_diagnostic = diagnostic;
                            if reported_cause.as_deref() != Some(signature.as_str()) {
                                reported_cause = Some(signature);
                                let _ = tx.send(BrowserEvent::SessionProgress(generation, last_diagnostic.clone()));
                            }
                            std::thread::sleep(
                                deadline
                                    .saturating_duration_since(Instant::now())
                                    .min(Duration::from_millis(600)),
                            );
                        }
                        Err(error) => {
                            if error.is_connect() || error.is_timeout() {
                                let failed_since =
                                    connection_failure_since.get_or_insert_with(Instant::now);
                                if watch_post_restart_connection
                                    && !recovery_suggested
                                    && failed_since.elapsed() >= CONNECTION_RECOVERY_DELAY
                                {
                                    recovery_suggested = true;
                                    let _ = tx.send(BrowserEvent::SessionRecoverySuggested(generation, SessionDiagnostic {
                                        code: "LOOPBACK_CONNECTION_PERSISTENT",
                                        stage: "session-recovery",
                                        transient: true,
                                        message: "Les erreurs de connexion locale persistent depuis 45 secondes après la première relance.".to_owned(),
                                    }));
                                }
                            } else {
                                connection_failure_since = None;
                            }
                            let diagnostic = SessionDiagnostic {
                                code: if error.is_timeout() { "LOOPBACK_REQUEST_TIMEOUT" } else if error.is_connect() { "LOOPBACK_CONNECTION_ERROR" } else { "SESSION_REQUEST_ERROR" },
                                stage: "session-probe",
                                transient: error.is_timeout() || error.is_connect(),
                                message: if error.is_timeout() {
                                    format!("La requête vers {} a dépassé son délai.", tools_origin())
                                } else if error.is_connect() {
                                    format!("Échec de connexion au serveur local {}.", tools_origin())
                                } else {
                                    format!("Échec de la requête de session locale : {error}")
                                },
                            };
                            if !diagnostic.transient {
                                let _ = tx.send(BrowserEvent::SessionFailed(generation, diagnostic, false));
                                return;
                            }
                            let signature = format!("{}:{}", diagnostic.code, diagnostic.message);
                            last_diagnostic = diagnostic;
                            if reported_cause.as_deref() != Some(signature.as_str()) {
                                reported_cause = Some(signature);
                                let _ = tx.send(BrowserEvent::SessionProgress(generation, last_diagnostic.clone()));
                            }
                            std::thread::sleep(
                                deadline
                                    .saturating_duration_since(Instant::now())
                                    .min(Duration::from_millis(600)),
                            );
                        }
                    }
                }
                if !cancelled.load(Ordering::Relaxed) {
                    let _ = tx.send(BrowserEvent::SessionFailed(generation, SessionDiagnostic {
                        code: "SESSION_STARTUP_TIMEOUT",
                        stage: "session-probe",
                        transient: true,
                        message: format!("Le serveur local n’a pas confirmé /tools et D1 après 125 secondes. Dernière cause : {} — {}.", last_diagnostic.code, last_diagnostic.message),
                    }, true));
                }
            })
            .map_err(|error| {
                self.invalidate_session_probe();
                format!("Impossible de démarrer le contrôle de session Tools : {error}. Le superviseur reste disponible pour une nouvelle tentative.")
            });
        if let Err(error) = probe {
            return Err(error);
        }
        Ok(())
    }

    fn poll_manager(&mut self) {
        let result = self
            .manager
            .as_ref()
            .and_then(ManagedProcessHandle::exit_code)
            .map(|code| format!("code {code}"));
        if let Some(result) = result {
            self.manager.take();
            self.invalidate_session_probe();
            self.session_ready = false;
            self.session_started_at = None;
            self.session_probe_status = None;
            self.refresh_session_log(true);
            let prior_diagnostic = latest_session_diagnostic(&self.session_log_tail)
                .filter(|(code, _)| code != "SUPERVISOR_EXIT");
            let supervisor_diagnostic = SessionDiagnostic {
                code: "SUPERVISOR_EXIT",
                stage: "supervisor",
                transient: false,
                message: format!("Le superviseur local s’est arrêté ({result})."),
            };
            if let Some(path) = self.session_log_path.as_deref() {
                append_session_diagnostic(path, &supervisor_diagnostic);
            }
            self.refresh_session_log(true);
            let log = self
                .session_log_path
                .as_ref()
                .map(|path| path.display().to_string());
            let cause = prior_diagnostic.map_or_else(String::new, |(code, message)| {
                format!(" Cause détectée : {code} — {message}.")
            });
            self.set_status(StatusSeverity::Error, match log {
                Some(path) => format!("SUPERVISOR_EXIT · Le superviseur local s’est arrêté ({result}).{cause} Journal de cette tâche : {path}"),
                None => format!("SUPERVISOR_EXIT · Le superviseur local s’est arrêté ({result}).{cause} Aucun chemin de journal n’est disponible."),
            });
        }
    }

    fn poll_cef_events(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        for event in host.take_cef_events(crate::webview_host::Surface::Tools) {
            match event {
                crate::sites::CefSurfaceEvent::NavigationState { is_loading, .. } => {
                    if is_loading {
                        self.document_load_finished = false;
                        self.project_context.invalidate();
                    } else if let Some(url) = host.url(crate::webview_host::Surface::Tools) {
                        let _ = self.event_tx.send(BrowserEvent::Navigated(url));
                    }
                }
                crate::sites::CefSurfaceEvent::NavigationBlocked { target } => {
                    let _ = self
                        .event_tx
                        .send(BrowserEvent::NavigationBlocked(safe_url_label(&target)));
                }
                crate::sites::CefSurfaceEvent::PopupBlocked { target } => {
                    let _ = self
                        .event_tx
                        .send(BrowserEvent::Popup(safe_url_label(&target)));
                }
                crate::sites::CefSurfaceEvent::DownloadStarted { filename, .. } => {
                    let _ = self.event_tx.send(BrowserEvent::DownloadStarted(filename));
                }
                crate::sites::CefSurfaceEvent::DownloadRejected { .. } => {
                    let reason = tools_download_rejection();
                    let _ = self
                        .event_tx
                        .send(BrowserEvent::DownloadBlocked("Outils web".into(), reason));
                }
                crate::sites::CefSurfaceEvent::DownloadCompleted { filename, success } => {
                    let path = tools_download_directory()
                        .map(|directory| directory.join(filename).display().to_string());
                    let _ = self
                        .event_tx
                        .send(BrowserEvent::Download(tools_url(), path, success));
                }
                _ => {}
            }
        }
    }

    fn poll_bridge_events(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        for event in host.take_bridge_events(crate::webview_host::Surface::Tools) {
            match event {
                crate::sites::CefBridgeEvent::Connected => {}
                crate::sites::CefBridgeEvent::Message { url, body } => {
                    if let Some(event) = project_context::parse_message(&url, &body) {
                        let _ = self.event_tx.send(event);
                        continue;
                    }
                    let received_at = Instant::now();
                    let Some(message) = parse_web_lifecycle_message(&url, &body) else {
                        continue;
                    };
                    let _ = self.event_tx.send(BrowserEvent::LifecycleResult(
                        message.session_id,
                        message.request_id,
                        message.operation,
                        message.status,
                        message.pending_count,
                        received_at,
                    ));
                }
                crate::sites::CefBridgeEvent::Failed(error) => self.set_status(
                    StatusSeverity::Error,
                    format!("Pont CDP des Outils web indisponible : {error}"),
                ),
            }
        }
    }

    fn poll_events(&mut self, host: &mut crate::webview_host::EmbeddedWebViewHost) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                BrowserEvent::ProjectContext(message) => {
                    self.receive_project_context_message(message)
                }
                BrowserEvent::Navigated(url) => {
                    self.project_context.invalidate();
                    self.current_url = url;
                    self.document_load_finished = true;
                    self.set_status(StatusSeverity::Info, "Le document /tools a fini de charger; la sauvegarde sera confirmée par le shell web avant toute bascule.");
                }
                BrowserEvent::SessionReady(generation, instance, owner) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    if let Some(cancel) = self.session_probe_cancel.take() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    self.session_instance_id = Some(instance);
                    self.owner_key = Some(owner);
                    self.session_ready = true;
                    self.session_started_at = None;
                    self.session_probe_status = None;
                    self.refresh_session_log(true);
                    self.set_status(StatusSeverity::Success, "Session locale vérifiée : contrat de session /tools confirmé et sonde de lecture D1 réussie.");
                    if !host.has_view(crate::webview_host::Surface::Tools) {
                        self.open_requested = true;
                    }
                }
                BrowserEvent::SessionProgress(generation, diagnostic) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    self.session_probe_status = Some(diagnostic.summary());
                    if let Some(path) = self.session_log_path.as_deref() {
                        append_session_diagnostic(path, &diagnostic);
                        self.refresh_session_log(true);
                    }
                }
                BrowserEvent::SessionRecoverySuggested(generation, diagnostic) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    if self.session_auto_restart_count >= MAX_SESSION_AUTO_RESTARTS {
                        continue;
                    }
                    match self.request_session_auto_restart() {
                        Ok(attempt) => {
                            let reason = diagnostic.summary();
                            let message = format!(
                                "{reason} Demande de relance automatique {attempt}/{MAX_SESSION_AUTO_RESTARTS}."
                            );
                            if let Some(path) = self.session_log_path.as_deref() {
                                append_session_diagnostic(path, &diagnostic);
                                append_session_log(path, &format!("[recovery] {message}"));
                            }
                            if let Some(cancel) = self.session_probe_cancel.take() {
                                cancel.store(true, Ordering::Relaxed);
                            }
                            self.set_status(StatusSeverity::Warning, format!(
                                "{reason} Le superviseur tente la relance {attempt}/{MAX_SESSION_AUTO_RESTARTS} du serveur possédé par cette tâche."
                            ));
                            if let Err(probe_error) = self.start_session_probe() {
                                self.session_started_at = None;
                                self.set_status(StatusSeverity::Error, probe_error);
                            }
                            self.refresh_session_log(true);
                        }
                        Err(error) => {
                            let message =
                                format!("{} Relance impossible : {error}", diagnostic.summary());
                            self.session_probe_status = Some(message.clone());
                            if let Some(path) = self.session_log_path.as_deref() {
                                append_session_diagnostic(path, &diagnostic);
                                append_session_log(path, &format!("[recovery] {message}"));
                            }
                            self.refresh_session_log(true);
                        }
                    }
                }
                BrowserEvent::SessionFailed(generation, diagnostic, timed_out) => {
                    if !session_probe_event_is_current(
                        generation,
                        self.session_probe_generation,
                        self.session_probe_cancel.is_some(),
                    ) {
                        continue;
                    }
                    if let Some(cancel) = self.session_probe_cancel.take() {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    self.session_ready = false;
                    self.session_probe_status = None;
                    if let Some(path) = self.session_log_path.as_deref() {
                        append_session_diagnostic(path, &diagnostic);
                        self.refresh_session_log(true);
                    }
                    if timed_out && self.session_auto_restart_count < MAX_SESSION_AUTO_RESTARTS {
                        if let Ok(attempt) = self.request_session_auto_restart() {
                            self.set_status(
                                StatusSeverity::Warning,
                                format!("{} Le superviseur tente la relance automatique {attempt}/{MAX_SESSION_AUTO_RESTARTS} du serveur lancé par cette tâche; les services déjà actifs restent intacts. Le journal montre la progression.", diagnostic.summary()),
                            );
                            if let Err(probe_error) = self.start_session_probe() {
                                self.session_started_at = None;
                                self.set_status(StatusSeverity::Error, probe_error);
                            }
                            self.refresh_session_log(true);
                            continue;
                        }
                    }
                    self.session_started_at = None;
                    self.refresh_session_log(true);
                    let message = self.session_log_path.as_ref().map_or_else(
                        || diagnostic.summary(),
                        |path| {
                            format!(
                                "{} Journal de cette tâche : {}",
                                diagnostic.summary(),
                                path.display()
                            )
                        },
                    );
                    self.set_status(StatusSeverity::Error, message);
                }
                BrowserEvent::NavigationBlocked(url) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Navigation refusée : {url}"),
                    );
                }
                BrowserEvent::Popup(url) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Fenêtre secondaire refusée : {url}"),
                    );
                }
                BrowserEvent::DownloadBlocked(url, reason) => {
                    self.set_status(
                        StatusSeverity::Warning,
                        format!("Téléchargement refusé depuis {url} : {reason}"),
                    );
                }
                BrowserEvent::DownloadStarted(url) => {
                    self.set_status(
                        StatusSeverity::Info,
                        format!("Téléchargement démarré : {url}."),
                    );
                }
                BrowserEvent::Download(url, path, success) => {
                    let (severity, message) = match (success, path) {
                        (true, Some(path)) => {
                            self.last_download = Some(PathBuf::from(&path));
                            (
                                StatusSeverity::Success,
                                format!(
                                    "Téléchargement terminé depuis {} · {}",
                                    safe_url_label(&url),
                                    path
                                ),
                            )
                        }
                        (true, None) => (
                            StatusSeverity::Error,
                            format!(
                                "Téléchargement terminé depuis {}, mais CEF n’a pas fourni le chemin local; consulte le journal.",
                                safe_url_label(&url)
                            ),
                        ),
                        (false, _) => (
                            StatusSeverity::Warning,
                            format!("Téléchargement interrompu depuis {}.", safe_url_label(&url)),
                        ),
                    };
                    self.set_status(severity, message);
                }
                BrowserEvent::LifecycleResult(
                    session_id,
                    request_id,
                    operation,
                    status,
                    pending_count,
                    received_at,
                ) => {
                    let matches_pending = lifecycle_result_is_current(
                        self.pending_lifecycle.as_ref().map(|pending| {
                            (
                                pending.request_id.as_str(),
                                pending.operation,
                                pending.started,
                            )
                        }),
                        self.session_instance_id.as_deref(),
                        &session_id,
                        &request_id,
                        &operation,
                        received_at,
                    );
                    if !matches_pending {
                        continue;
                    }
                    self.pending_lifecycle = None;
                    self.lifecycle_recovery_available = false;
                    if lifecycle_ack_is_safe(&operation, &status, pending_count) {
                        if operation == "close" {
                            self.close_ready = true;
                            self.set_status(
                                StatusSeverity::Success,
                                "Les documents sont synchronisés dans D1; fermeture sûre.",
                            );
                        } else if operation == "reload" {
                            if host.has_view(crate::webview_host::Surface::Tools) {
                                if let Err(error) = host.reload(crate::webview_host::Surface::Tools)
                                {
                                    self.lifecycle_recovery_available = true;
                                    self.set_status(StatusSeverity::Error, format!(
                                        "Les documents sont protégés, mais le rechargement CEF a échoué : {error}"
                                    ));
                                    continue;
                                }
                            } else {
                                self.set_status(StatusSeverity::Error, "Les documents sont synchronisés, mais la vue /tools a disparu avant le rechargement.");
                                continue;
                            }
                            self.set_status(
                                StatusSeverity::Success,
                                "Les documents sont synchronisés; rechargement lancé.",
                            );
                        } else if operation == "surface-change" {
                            self.surface_change_result = Some(true);
                            self.set_status(StatusSeverity::Success, "Les documents sont synchronisés dans D1; changement d’interface autorisé.");
                        }
                    } else {
                        let (severity, message) = match status.as_str() {
                            "cached" if pending_count > 0 => (StatusSeverity::Warning, format!("Action retenue : D1 n’a pas confirmé la sauvegarde; {pending_count} élément(s) restent en attente dans la copie locale. La page /tools reste ouverte.")),
                            "cached" => (StatusSeverity::Warning, "Action retenue : D1 n’a pas confirmé l’état de synchronisation. La page /tools reste ouverte.".to_owned()),
                            "failed" => (StatusSeverity::Error, "Action retenue : la vérification de sauvegarde a échoué. La page /tools reste ouverte.".to_owned()),
                            _ => (StatusSeverity::Error, format!("Action retenue : l’accusé de sauvegarde est incohérent ({pending_count} élément(s) en attente). La page /tools reste ouverte.")),
                        };
                        self.set_status(severity, message);
                        if operation == "surface-change" {
                            self.surface_change_result = Some(false);
                        }
                    }
                }
            }
        }
        if self
            .pending_lifecycle
            .as_ref()
            .is_some_and(|pending| pending.started.elapsed() >= LIFECYCLE_ACK_TIMEOUT)
        {
            let pending = self.pending_lifecycle.take();
            let operation = pending
                .as_ref()
                .map(|pending| pending.operation)
                .unwrap_or("fermeture");
            if operation == "surface-change" {
                self.surface_change_result = Some(false);
            }
            self.set_status(StatusSeverity::Warning, format!(
                "Le contrôle de sauvegarde avant {operation} n’a pas répondu. Le document reste ouvert; une récupération est disponible."
            ));
            self.lifecycle_recovery_available = true;
        }
    }

    fn invalidate_session_probe(&mut self) {
        self.session_probe_generation = self.session_probe_generation.wrapping_add(1);
        if let Some(cancel) = self.session_probe_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn request_lifecycle(
        &mut self,
        operation: &'static str,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
        if self.pending_lifecycle.is_some() {
            self.set_status(
                StatusSeverity::Info,
                "Une vérification de sauvegarde est déjà en cours.",
            );
            return;
        }
        if !host.has_view(crate::webview_host::Surface::Tools) {
            match operation {
                "close" => self.close_ready = true,
                "surface-change" => self.surface_change_result = Some(true),
                "reload" => self.set_status(
                    StatusSeverity::Error,
                    "Impossible de recharger /tools : la vue intégrée n’est pas ouverte.",
                ),
                _ => self.set_status(
                    StatusSeverity::Error,
                    format!("Opération Tools non reconnue : {operation}."),
                ),
            }
            return;
        }
        if !self.document_load_finished {
            self.set_status(
                StatusSeverity::Warning,
                "Le document /tools n’a pas fini de charger; attends sa fin avant cette action.",
            );
            return;
        }
        let Some(session_id) = &self.session_instance_id else {
            self.set_status(
                StatusSeverity::Error,
                "La session Tools n’a pas d’identifiant vérifié; sauvegarde contrôlée impossible.",
            );
            if operation == "surface-change" {
                self.surface_change_result = Some(false);
            }
            return;
        };
        let request_id = uuid::Uuid::new_v4().to_string();
        let detail = serde_json::json!({
            "schema_version": 1,
            "session_id": session_id,
            "request_id": request_id,
            "operation": operation,
        });
        let detail = match serde_json::to_string(&detail) {
            Ok(detail) => detail,
            Err(error) => {
                self.set_status(
                    StatusSeverity::Error,
                    format!("Impossible de préparer le contrôle de sauvegarde : {error}"),
                );
                if operation == "surface-change" {
                    self.surface_change_result = Some(false);
                }
                return;
            }
        };
        let script = format!(
            "window.dispatchEvent(new CustomEvent('track-content:desktop-lifecycle',{{detail:{detail}}}));"
        );
        let started = Instant::now();
        if !host
            .url(crate::webview_host::Surface::Tools)
            .is_some_and(|url| tools_lifecycle_url(&url))
        {
            self.set_status(
                StatusSeverity::Error,
                "Le contrôle de sauvegarde est limité à la route locale /tools.",
            );
            if operation == "surface-change" {
                self.surface_change_result = Some(false);
            }
            return;
        }
        match host.evaluate_script(crate::webview_host::Surface::Tools, &script) {
            Ok(()) => {
                self.pending_lifecycle = Some(PendingLifecycle {
                    request_id,
                    operation,
                    started,
                });
                self.set_status(
                    StatusSeverity::Info,
                    format!("Synchronisation des documents avant {operation}…"),
                );
            }
            Err(error) => {
                self.lifecycle_recovery_available = true;
                self.set_status(
                    StatusSeverity::Error,
                    format!("La page n’a pas accepté le contrôle de sauvegarde : {error}"),
                );
                if operation == "surface-change" {
                    self.surface_change_result = Some(false);
                }
            }
        }
    }

    fn open(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        rect: egui::Rect,
        host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Result<(), String> {
        self.project_context.invalidate();
        let fallback_url = tools_url();
        let restore_url = if self.current_url.is_empty() {
            fallback_url.as_str()
        } else {
            self.current_url.as_str()
        };
        let initial_url = tools_navigation_url(restore_url)?;
        let downloads = tools_download_directory().ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR) : le dossier de téléchargement Tools ne peut pas être créé."
                .to_owned()
        })?;
        std::fs::create_dir_all(&downloads)
            .map_err(|error| format!("Dossier de téléchargements Tools indisponible : {error}"))?;
        let policy = crate::sites::CefSurfacePolicy {
            navigation_origins: None,
            download_directory: downloads,
            allowed_download_extensions: TOOLS_DOWNLOAD_EXTENSIONS
                .iter()
                .map(|extension| (*extension).to_owned())
                .collect(),
            filename_prefix: "tools".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        host.prepare_cef(
            ctx,
            frame,
            crate::webview_host::Surface::Tools,
            rect,
            ctx.pixels_per_point(),
            "tools-cef-profile",
            initial_url.to_string(),
            policy,
        )?;
        self.current_url = initial_url.to_string();
        self.document_load_finished = false;
        self.lifecycle_recovery_available = false;
        self.set_status(
            StatusSeverity::Info,
            "Chargement de /tools dans son profil CEF dédié; CDP access toujours activé, endpoint via `browser cdp`.",
        );
        Ok(())
    }
}

#[cfg(test)]
mod lifecycle_ack_tests {
    use super::{
        LIFECYCLE_ACK_TIMEOUT, MAX_WEB_LIFECYCLE_MESSAGE_BYTES, lifecycle_ack_is_safe,
        lifecycle_result_is_current, parse_web_lifecycle_message,
    };
    use std::time::Instant;

    const SESSION_ID: &str = "123e4567-e89b-42d3-a456-426614174000";
    const REQUEST_ID: &str = "123e4567-e89b-42d3-b456-426614174001";

    fn allowed_uri() -> String {
        format!(
            "{}/tools?tool=reuse",
            crate::worktree_runtime::app_origin().unwrap()
        )
    }

    fn valid_message() -> String {
        format!(
            r#"{{"schema_version":1,"session_id":"{SESSION_ID}","request_id":"{REQUEST_ID}","operation":"reload","status":"saved","pending_count":0}}"#
        )
    }

    #[cfg(windows)]
    #[test]
    fn saved_close_permission_survives_the_next_viewport_close_event() {
        let mut workspace = super::Workspace::default();
        workspace.close_ready = true;
        assert!(workspace.take_close_ready());
        assert!(workspace.take_close_ready());
    }

    #[test]
    fn parses_only_bounded_messages_from_the_allowed_tools_origin() {
        let allowed = allowed_uri();
        let parsed = parse_web_lifecycle_message(&allowed, &valid_message()).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert_eq!(parsed.session_id, SESSION_ID);
        assert_eq!(parsed.request_id, REQUEST_ID);
        assert_eq!(parsed.operation, "reload");
        assert_eq!(parsed.status, "saved");
        assert_eq!(parsed.pending_count, 0);

        let v1_session_message =
            valid_message().replace(SESSION_ID, "123e4567-e89b-12d3-a456-426614174000");
        assert!(parse_web_lifecycle_message(&allowed, &v1_session_message).is_some());
    }

    #[test]
    fn rejects_invalid_or_oversized_web_lifecycle_messages() {
        let valid = valid_message();
        let invalid_bodies = [
            "{".to_owned(),
            valid.replace("\"schema_version\":1", "\"schema_version\":2"),
            valid.replace("\"operation\":\"reload\"", "\"operation\":\"execute\""),
            valid.replace("\"status\":\"saved\"", "\"status\":\"unknown\""),
            valid.replace("\"pending_count\":0", "\"pending_count\":1000001"),
            valid.replace(REQUEST_ID, "not-a-uuid"),
            valid.replace(SESSION_ID, "123E4567-E89B-42D3-A456-426614174000"),
            valid.replace(SESSION_ID, "123e4567-e89b-02d3-a456-426614174000"),
            valid.replace(SESSION_ID, "123e4567-e89b-42d3-7456-426614174000"),
            valid.replace(
                "\"pending_count\":0}",
                "\"pending_count\":0,\"extra\":true}",
            ),
            " ".repeat(MAX_WEB_LIFECYCLE_MESSAGE_BYTES + 1),
        ];
        for body in invalid_bodies {
            assert!(parse_web_lifecycle_message(&allowed_uri(), &body).is_none());
        }

        let port = crate::worktree_runtime::app_port().unwrap();
        let other_port = if port == 65535 { port - 1 } else { port + 1 };
        let invalid_uris = [
            format!("https://127.0.0.1:{port}/tools"),
            format!("http://localhost:{port}/tools"),
            format!("http://127.0.0.1:{other_port}/tools"),
            format!("http://127.0.0.1:{port}/api/desktop/session"),
        ];
        for uri in &invalid_uris {
            assert!(parse_web_lifecycle_message(uri, &valid).is_none(), "{uri}");
        }
    }

    #[test]
    fn lifecycle_results_require_the_current_session_request_and_operation() {
        let started_at = Instant::now();
        let pending = Some((REQUEST_ID, "reload", started_at));
        let received_at = started_at + LIFECYCLE_ACK_TIMEOUT - std::time::Duration::from_secs(1);
        assert!(lifecycle_result_is_current(
            pending,
            Some(SESSION_ID),
            SESSION_ID,
            REQUEST_ID,
            "reload",
            received_at
        ));
        assert!(!lifecycle_result_is_current(
            pending,
            Some("123e4567-e89b-42d3-a456-426614174002"),
            SESSION_ID,
            REQUEST_ID,
            "reload",
            received_at
        ));
        assert!(!lifecycle_result_is_current(
            pending,
            Some(SESSION_ID),
            SESSION_ID,
            "123e4567-e89b-42d3-a456-426614174002",
            "reload",
            received_at
        ));
        assert!(!lifecycle_result_is_current(
            pending,
            Some(SESSION_ID),
            SESSION_ID,
            REQUEST_ID,
            "close",
            received_at
        ));
        assert!(!lifecycle_result_is_current(
            None,
            Some(SESSION_ID),
            SESSION_ID,
            REQUEST_ID,
            "reload",
            received_at
        ));
        assert!(!lifecycle_result_is_current(
            pending,
            Some(SESSION_ID),
            SESSION_ID,
            REQUEST_ID,
            "reload",
            started_at + LIFECYCLE_ACK_TIMEOUT
        ));
    }

    #[test]
    fn only_fully_synced_acknowledgements_allow_desktop_transitions() {
        for operation in ["close", "reload", "surface-change"] {
            assert!(lifecycle_ack_is_safe(operation, "saved", 0));
            assert!(!lifecycle_ack_is_safe(operation, "saved", 1));
            assert!(!lifecycle_ack_is_safe(operation, "cached", 0));
            assert!(!lifecycle_ack_is_safe(operation, "failed", 0));
        }
        assert!(!lifecycle_ack_is_safe("other", "saved", 0));
    }
}

#[cfg(windows)]
impl Drop for Workspace {
    fn drop(&mut self) {
        self.invalidate_session_probe();
        if let Some(control) = self.manager.as_ref() {
            let _ = control.send_line("{\"schema_version\":1,\"command\":\"shutdown\"}");
        }
    }
}

#[cfg(windows)]
fn desktop_source_root() -> Result<PathBuf, String> {
    let current = std::env::current_dir().ok();
    let executable = std::env::current_exe().ok();
    let candidates = current
        .iter()
        .flat_map(|path| path.ancestors())
        .chain(executable.iter().flat_map(|path| path.ancestors()));
    for candidate in candidates {
        if candidate.join("app/tools/page.tsx").is_file()
            && candidate.join("tools/dev-local.mjs").is_file()
            && candidate.join("package.json").is_file()
        {
            return Ok(candidate.to_path_buf());
        }
    }
    Err("Impossible de trouver le dépôt Track Content depuis le dossier ou l’exécutable courant. Lance le binaire depuis le dépôt existant.".to_owned())
}

#[cfg(windows)]
fn tools_download_directory() -> Option<PathBuf> {
    Some(
        PathBuf::from(crate::desktop_data::local_root_os()?)
            .join("TrackContent")
            .join("Desktop")
            .join("tools-downloads"),
    )
}

fn safe_url_label(value: &str) -> String {
    url::Url::parse(value)
        .ok()
        .map(|url| format!("{}{}", url.host_str().unwrap_or("site"), url.path()))
        .unwrap_or_else(|| "page inconnue".to_owned())
}

#[cfg(not(windows))]
pub struct Workspace {
    header_visible: bool,
}

#[cfg(not(windows))]
impl Default for Workspace {
    fn default() -> Self {
        Self {
            header_visible: true,
        }
    }
}

#[cfg(not(windows))]
impl Workspace {
    pub fn header_visible(&self) -> bool {
        self.header_visible
    }

    #[cfg(test)]
    pub fn toggle_header(&mut self) {
        self.header_visible = !self.header_visible;
    }

    pub fn navigate_back(&mut self, _host: &mut crate::webview_host::EmbeddedWebViewHost) {}

    pub fn navigate_forward(&mut self, _host: &mut crate::webview_host::EmbeddedWebViewHost) {}

    pub fn reload(&mut self, _host: &mut crate::webview_host::EmbeddedWebViewHost) {}

    pub fn show_panel_status_ui(&mut self, _ui: &mut egui::Ui) {}

    pub fn take_browser_error_feedback(&mut self) -> Vec<String> {
        Vec::new()
    }

    pub fn current_browser_state_errors(&self) -> Vec<String> {
        Vec::new()
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> Option<egui::Rect> {
        if self.header_visible {
            ui.heading("Outils web");
            ui.centered_and_justified(|ui| {
                ui.label("La vue intégrée CEF est disponible sur la cible Windows.");
            });
        }
        None
    }

    pub fn sync_browser(
        &mut self,
        _ctx: &egui::Context,
        _frame: &eframe::Frame,
        _visible: bool,
        _rect: Option<egui::Rect>,
        _terminal: &mut crate::terminal::Workspace,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) {
    }

    pub fn request_safe_close(
        &mut self,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        true
    }

    pub fn take_close_ready(&mut self) -> bool {
        false
    }

    pub fn request_prepare_hide(
        &mut self,
        _host: &mut crate::webview_host::EmbeddedWebViewHost,
    ) -> bool {
        true
    }

    pub fn take_surface_change_result(&mut self) -> Option<bool> {
        None
    }

    pub fn needs_polling(&self) -> bool {
        false
    }

    pub fn session_action_label(&self) -> &'static str {
        "Outils web indisponibles"
    }

    pub fn session_action_enabled(&self) -> bool {
        false
    }

    pub fn request_session_from_toolbar(&mut self) {}

    pub fn show_task_journal_ui(&mut self, ui: &mut egui::Ui) {
        ui.weak("Le journal intégré /tools et les téléchargements sont disponibles dans la version Windows de Desktop.");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compatible_tools_session, lifecycle_recovery_action_available,
        session_probe_event_is_current, tools_download_name, tools_lifecycle_url,
        tools_navigation_url, tools_origin, tools_session_http_response_diagnostic,
        tools_session_payload_diagnostic,
    };
    use std::path::Path;

    #[cfg(windows)]
    #[test]
    fn warning_status_is_forwarded_once_to_the_shared_browser_error_panel() {
        use super::{StatusSeverity, Workspace};

        let mut tools = Workspace::default();
        let message = "Téléchargement refusé depuis Outils web.".to_owned();

        tools.set_status(StatusSeverity::Warning, message.clone());
        assert_eq!(tools.take_browser_error_feedback(), [message.clone()]);

        tools.set_status(StatusSeverity::Warning, message.clone());
        assert!(tools.take_browser_error_feedback().is_empty());

        tools.set_status(StatusSeverity::Info, "Le statut a changé.");
        tools.set_status(StatusSeverity::Warning, message.clone());
        assert_eq!(tools.take_browser_error_feedback(), [message]);
    }

    #[cfg(windows)]
    #[test]
    fn status_event_remains_pending_after_status_recovers_to_info() {
        use super::{StatusSeverity, Workspace};

        let mut tools = Workspace::default();
        let event = "Le superviseur tente une relance.".to_owned();

        tools.set_status(StatusSeverity::Warning, event.clone());
        tools.set_status(StatusSeverity::Info, "La vérification reprend.");

        assert_eq!(tools.take_browser_error_feedback(), [event]);
        assert!(tools.take_browser_error_feedback().is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn session_log_error_snapshot_tracks_the_active_read_error() {
        use super::Workspace;

        let mut tools = Workspace::default();
        tools.session_log_error = Some("Journal de session illisible.".to_owned());
        assert_eq!(
            tools.current_browser_state_errors(),
            ["Journal de session illisible."]
        );

        tools.session_log_error = None;
        assert!(tools.current_browser_state_errors().is_empty());
    }

    #[test]
    fn late_session_events_are_ignored_after_cancel_or_retry() {
        let old_attempt = 7;
        let current_attempt = 8;

        assert!(!session_probe_event_is_current(
            old_attempt,
            current_attempt,
            true
        ));
        assert!(!session_probe_event_is_current(
            current_attempt,
            current_attempt,
            false
        ));
        assert!(session_probe_event_is_current(
            current_attempt,
            current_attempt,
            true
        ));
    }

    #[test]
    fn session_http_body_read_failure_preserves_status_and_cause() {
        let diagnostic =
            tools_session_http_response_diagnostic(503, Err("injected body read error".to_owned()));

        assert_eq!(diagnostic.code, "SESSION_HTTP_BODY_READ_FAILED");
        assert_eq!(diagnostic.stage, "session-probe");
        assert!(diagnostic.transient);
        assert!(diagnostic.message.contains("HTTP 503"));
        assert!(diagnostic.message.contains("injected body read error"));
    }

    #[test]
    fn client_session_http_body_read_failure_remains_non_transient() {
        let diagnostic =
            tools_session_http_response_diagnostic(401, Err("injected body read error".to_owned()));

        assert!(!diagnostic.transient);
        assert!(diagnostic.message.contains("HTTP 401"));
        assert!(diagnostic.message.contains("injected body read error"));
    }

    #[test]
    fn recovery_is_available_only_for_unconfirmed_or_unresponsive_views() {
        assert!(lifecycle_recovery_action_available(false, false, false));
        assert!(!lifecycle_recovery_action_available(true, false, false));
        assert!(lifecycle_recovery_action_available(true, true, false));
        assert!(!lifecycle_recovery_action_available(false, true, true));
        assert!(!lifecycle_recovery_action_available(true, true, true));
    }

    #[test]
    fn tools_browser_navigation_allows_http_https_and_keeps_lifecycle_origin_fixed() {
        assert!(tools_navigation_url("http://127.0.0.1:3100/tools?tool=reuse").is_ok());
        assert!(tools_navigation_url("http://127.0.0.1:3100/tools/").is_ok());
        assert!(tools_navigation_url("http://127.0.0.1:3100/studio").is_ok());
        assert!(tools_navigation_url("http://localhost:3100/tools").is_ok());
        assert!(tools_navigation_url("http://127.0.0.1:3101/tools").is_ok());
        assert!(tools_navigation_url("https://example.com/tools").is_ok());
        assert!(!tools_lifecycle_url("https://example.com/tools"));
        assert!(tools_lifecycle_url(&format!(
            "{}/tools?tool=reuse",
            tools_origin()
        )));
        assert!(tools_navigation_url("javascript:alert(1)").is_err());
        assert!(tools_navigation_url("http://user@127.0.0.1:3100/tools").is_err());
    }

    #[test]
    fn session_requires_tools_protocol_owner_and_a_live_local_d1_binding() {
        let value = serde_json::json!({
            "schema_version": 1,
            "service_id": "track-content-web-dev",
            "protocol_version": 1,
            "environment": "development",
            "tools_path": "/tools",
            "instance_id": "123e4567-e89b-42d3-a456-426614174000",
            "worktree_id": crate::worktree_runtime::worktree_id(),
            "owner_key": "local-dev-user",
            "persistence": {"kind": "cloudflare-d1", "ready": true, "mode": "local-development"}
        });
        assert_eq!(
            compatible_tools_session(&value).unwrap(),
            (
                "123e4567-e89b-42d3-a456-426614174000".to_owned(),
                "local-dev-user".to_owned()
            )
        );
        if crate::worktree_runtime::worktree_id().is_some() {
            let mut wrong_worktree = value.clone();
            wrong_worktree["worktree_id"] = serde_json::json!("different-worktree");
            assert!(compatible_tools_session(&wrong_worktree).is_err());

            let mut missing_worktree = value.clone();
            missing_worktree["worktree_id"] = serde_json::Value::Null;
            let diagnostic = tools_session_payload_diagnostic(&missing_worktree);
            assert_eq!(diagnostic.code, "WORKTREE_SESSION_MISMATCH");
            assert!(!diagnostic.transient);
        }
        let mut invalid = value.clone();
        invalid["persistence"]["ready"] = serde_json::json!(false);
        assert!(compatible_tools_session(&invalid).is_err());
        invalid = value;
        invalid["tools_path"] = serde_json::json!("/studio");
        assert!(compatible_tools_session(&invalid).is_err());
        invalid = serde_json::json!({
            "schema_version": 1,
            "service_id": "track-content-web-dev",
            "protocol_version": 1,
            "environment": "development",
            "tools_path": "/tools",
            "instance_id": "x';window.location='https://example.invalid",
            "owner_key": "local-dev-user",
            "persistence": {"kind": "cloudflare-d1", "ready": true, "mode": "local-development"}
        });
        assert!(compatible_tools_session(&invalid).is_err());
    }

    #[test]
    fn downloads_are_renamed_under_the_app_directory_and_restricted_by_extension() {
        let root = Path::new("C:/Users/test/TrackContent/Desktop/tools-downloads");
        let safe = tools_download_name(Path::new("../../prompt with spaces.JSON"), root).unwrap();
        assert_eq!(safe.parent(), Some(root));
        assert_eq!(
            safe.extension().and_then(|value| value.to_str()),
            Some("json")
        );
        assert!(tools_download_name(Path::new("report.exe"), root).is_none());
        assert!(tools_download_name(Path::new("no-extension"), root).is_none());
        assert!(tools_download_name(Path::new("voice-preview.wav"), root).is_some());
        assert!(tools_download_name(Path::new("illustration.svg"), root).is_some());
    }
}
