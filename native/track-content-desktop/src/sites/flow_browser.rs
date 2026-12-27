//! Sites, Tools, and HyperFrames use isolated surfaces of the sandboxed CEF Chrome component.
#[path = "flow_browser/capture_actions.rs"]
mod capture_actions;
#[path = "flow_browser/cdp.rs"]
pub(crate) mod cdp;
#[path = "flow_browser/controller.rs"]
mod controller;
#[path = "flow_browser/embed.rs"]
pub(super) mod embed;
#[path = "flow_browser/human_verification.rs"]
pub(crate) mod human_verification;
#[path = "flow_browser/lifecycle.rs"]
mod lifecycle;
#[path = "flow_browser/local_surface.rs"]
mod local_surface;
#[path = "flow_browser/media_import.rs"]
mod media_import;
#[path = "flow_browser/native_downloads.rs"]
mod native_downloads;
#[path = "flow_browser/page_recovery.rs"]
mod page_recovery;
#[path = "flow_browser/presentation.rs"]
mod presentation;
#[path = "flow_browser/profile_recovery.rs"]
mod profile_recovery;
#[path = "flow_browser/provider_provenance.rs"]
mod provider_provenance;
#[path = "flow_browser/session_worker.rs"]
mod session_worker;
#[path = "flow_browser/status.rs"]
mod status;
#[path = "flow_browser/windows.rs"]
mod windows;
#[cfg(windows)]
pub(in crate::sites) fn prewarm_runtime_validation() {
    embed::request_runtime_validation();
}

use super::browser_extensions;
use super::browser_sessions::{self, BrowserSession, Catalog, DEFAULT_SESSION_ID};
use super::tab_suspender::TabSuspender;
use super::browser_tabs::PageState;
use super::browser_tabs::{self, Snapshot};
use crate::host_window::{HostRect, HostWakeup};
use crate::workspace_hub::store::cef_sessions_catalog_path;
pub(super) use embed::PageInfo;
pub(super) use page_recovery::TABS_BUSY;
use page_recovery::StartupPage;
use embed::{
    Component,
    protocol::{Bounds, Command, PageId},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) use local_surface::CefLocalSurface;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(90);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(30);
const SESSION_RECORD_WRITE_INTERVAL: Duration = Duration::from_millis(250);
const TITLE_ONLY_SNAPSHOT_SAVE_INTERVAL: Duration = Duration::from_secs(30);
pub(super) const BROWSER_HOME_URL: &str = embed::protocol::DEFAULT_HOME_URL;
pub(super) fn cdp_status() -> serde_json::Value {
    status::status()
}
pub(super) fn runtime_status() -> serde_json::Value {
    match embed::runtime_identity() {
        Ok(runtime) => serde_json::json!({
            "available": true,
            "engine": "CEF Chrome style",
            "cef": runtime.cef,
            "chromium": runtime.chromium,
            "protocol_version": runtime.protocol_version,
            "runtime_root": runtime.root,
            "files": runtime.hashes,
            "sandbox": "cef_bootstrap",
            "bookmarks_page_api": "verified",
            "live_verified": false
        }),
        Err(message) => serde_json::json!({
            "available": false,
            "engine": "CEF Chrome style",
            "protocol_version": embed::protocol::PROTOCOL_VERSION,
            "message": message,
            "live_verified": false
        }),
    }
}

pub(super) fn destination(input: &str) -> Option<String> {
    if input.trim().is_empty() {
        return Some("chrome://bookmarks/".to_owned());
    }
    if matches!(input.trim(), "chrome://bookmarks" | "chrome://bookmarks/") {
        return Some("chrome://bookmarks/".to_owned());
    }
    if matches!(input.trim(), "chrome://extensions" | "chrome://extensions/") {
        return Some("chrome://extensions/".to_owned());
    }
    let url = super::normalize_navigation_url(input).ok()?;
    if url.host_str() == Some("accounts.google.com")
        && url.path().contains("/signin/rejected")
        && url.query_pairs().any(|(key, value)| {
            key == "continue"
                && url::Url::parse(&value).ok().is_some_and(|target| {
                    target.scheme() == "https" && target.host_str() == Some("flow.google.com")
                })
        })
    {
        return Some("https://flow.google.com/".to_owned());
    }
    Some(url.to_string())
}

pub(super) fn saved_page_url(input: &str) -> Option<String> {
    if input == "about:blank" {
        return Some(BROWSER_HOME_URL.to_owned());
    }
    destination(input)
}

fn profile() -> Result<PathBuf, String> {
    let path = crate::desktop_data::root()?
        .join("cef-browser")
        .join("profile");
    Ok(path.components().collect())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionRecord {
    schema_version: u32,
    executable: PathBuf,
    #[serde(default)]
    runtime_identity: Option<embed::RuntimeIdentity>,
    process_id: u32,
    process_created_at: u64,
    #[serde(default)]
    window: Option<u64>,
    #[serde(default)]
    parent_window: u64,
    #[serde(default)]
    parent_process_id: u32,
    #[serde(default)]
    parent_process_created_at: u64,
    controlled: bool,
    #[serde(default)]
    requested_bounds: Option<Bounds>,
}

fn read_record(path: &Path) -> Result<Option<SessionRecord>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Session navigateur inaccessible : {e}")),
    };
    let mut bytes = Vec::new();
    file.take(8193)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    parse_record(&bytes).map(Some)
}

fn parse_record(bytes: &[u8]) -> Result<SessionRecord, String> {
    if bytes.len() > 8192 {
        return Err("Session navigateur trop grande; fichier conservé.".into());
    }
    let record: SessionRecord = serde_json::from_slice(bytes)
        .map_err(|e| format!("Session navigateur illisible; fichier conservé : {e}"))?;
    if !matches!(record.schema_version, 3..=5)
        || record.process_id == 0
        || record.process_created_at == 0
        || (record.schema_version >= 5
            && (record.parent_process_id == 0 || record.parent_process_created_at == 0))
    {
        return Err("Version de session navigateur inconnue; fichier conservé.".into());
    }
    Ok(record)
}

fn write_record(path: &Path, record: &SessionRecord) -> Result<(), String> {
    let temporary = path.with_file_name(format!("session-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        serde_json::to_writer(&mut file, record)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        Ok::<_, std::io::Error>(())
    })();
    if let Err(e) = result {
        let cleanup = fs::remove_file(&temporary);
        return Err(format!(
            "Enregistrement de la session échoué : {e}{}",
            match cleanup {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound =>
                    format!("; nettoyage échoué : {e}"),
                _ => String::new(),
            }
        ));
    }
    Ok(())
}

struct FlowSession {
    component: Component,
    record: Option<SessionRecord>,
    started_at: Instant,
    view_created: bool,
    worker_sender: SyncSender<SessionWorkerCommand>,
    worker_events: Receiver<SessionWorkerEvent>,
    pending_record: Option<(u64, SessionRecord)>,
    record_in_flight: Option<u64>,
    record_sequence: u64,
    record_retry_at: Option<Instant>,
    record_flush_at: Option<Instant>,
    loaded_extension_ids: HashSet<String>,
    extensions_catalog: Option<browser_extensions::Catalog>,
}

struct ExtensionIoResult {
    catalog: Option<browser_extensions::Catalog>,
    fingerprint: Option<u64>,
    notice: Option<String>,
    error: Option<String>,
}

enum SessionWorkerCommand {
    WriteRecord {
        sequence: u64,
        record: SessionRecord,
    },
}

enum SessionWorkerEvent {
    RecordWritten {
        sequence: u64,
        result: Result<(), String>,
    },
    Error(String),
    Exited,
}

struct SessionStartRequest {
    generation: u64,
    parent_window: u64,
    initial_bounds: Bounds,
    startup_pages: Vec<StartupPage>,
    session_ids: Vec<String>,
    active_index: usize,
    controlled: bool,
    appearance: &'static str,
}

struct SessionStartResult {
    generation: u64,
    session: Option<FlowSession>,
    error: Option<String>,
}

struct SessionStartTask {
    generation: u64,
    cancel: Arc<AtomicBool>,
    receiver: Receiver<Result<SessionStartResult, String>>,
}

impl SessionStartTask {
    fn spawn(request: SessionStartRequest, ctx: HostWakeup) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let (worker_sender, worker_receiver) = mpsc::sync_channel(1);
        let (event_sender, event_receiver) = mpsc::sync_channel(8);
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let generation = request.generation;
        thread::Builder::new()
            .name("flow-cef-session".into())
            .spawn(move || {
                session_worker::run_session_worker(
                    request,
                    worker_cancel,
                    worker_receiver,
                    worker_sender,
                    event_sender,
                    event_receiver,
                    sender,
                    ctx,
                );
            })
            .map_err(|error| format!("Impossible de démarrer le superviseur CEF : {error}"))?;
        Ok(Self {
            generation,
            cancel,
            receiver,
        })
    }

    fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    fn try_take(&mut self) -> Result<Option<Result<SessionStartResult, String>>, String> {
        match self.receiver.try_recv() {
            Ok(result) => Ok(Some(result)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err("Le superviseur CEF s’est arrêté sans résultat de démarrage.".into())
            }
        }
    }
}

impl Drop for SessionStartTask {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl FlowSession {
    fn queue_record(&mut self, record: SessionRecord) {
        self.record_sequence = self.record_sequence.wrapping_add(1);
        self.record = Some(record.clone());
        self.pending_record = Some((self.record_sequence, record));
        self.record_flush_at
            .get_or_insert_with(|| Instant::now() + SESSION_RECORD_WRITE_INTERVAL);
    }
}

#[derive(Clone)]
enum SnapshotIoRequest {
    Load {
        generation: u64,
    },
    Save {
        sequence: u64,
        snapshot: Snapshot,
    },
    #[cfg(test)]
    Clear {
        sequence: u64,
        session_ids: Vec<String>,
    },
}

struct SnapshotIoResult {
    request: SnapshotIoRequest,
    result: Result<Option<Snapshot>, String>,
}

#[derive(Clone)]
enum CatalogIoOperation {
    Load,
    Save { action: Option<CatalogAction> },
}

#[derive(Clone)]
enum CatalogAction {
    Create(String),
    Delete(String),
}

struct CatalogIoResult {
    operation: CatalogIoOperation,
    result: Result<Catalog, String>,
}

struct ProjectPollResult {
    project_id: String,
    generation: u64,
    context: Result<media_import::ProjectContext, String>,
}

fn project_poll_matches_request(
    result: &ProjectPollResult,
    project_id: &str,
    generation: u64,
) -> bool {
    result.project_id == project_id && result.generation == generation
}

fn project_context_now_us() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_micros().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

fn session_start_is_current(
    result_generation: u64,
    task_generation: u64,
    current_generation: u64,
    app_active: bool,
    has_session: bool,
) -> bool {
    app_active
        && !has_session
        && result_generation == task_generation
        && result_generation == current_generation
}

pub(super) struct FlowBrowser {
    presentation: lifecycle::Presentation,
    session: Option<FlowSession>,
    startup_task: Option<SessionStartTask>,
    session_generation: u64,
    snapshot_io_task: Option<super::jobs_poll::Task<SnapshotIoResult>>,
    snapshot_io_in_flight: Option<SnapshotIoRequest>,
    pending_snapshot_io: Option<SnapshotIoRequest>,
    snapshot_io_sequence: u64,
    snapshot_restore_generation: Option<u64>,
    pending_snapshot: Option<Snapshot>,
    snapshot_retry_at: Option<Instant>,
    status: String,
    error_feedback: Option<String>,
    controller: Option<controller::Controller>,
    requested_url: String,
    pages: Vec<PageInfo>,
    pub(in crate::sites) tab_suspender: TabSuspender,
    last_page_by_session: HashMap<String, PageId>,
    controller_page_binding: Option<(PageId, String)>,
    session_catalog: Option<Catalog>,
    catalog_io_task: Option<super::jobs_poll::Task<CatalogIoResult>>,
    catalog_io_operation: Option<CatalogIoOperation>,
    catalog_write_blocked: bool,
    pending_activate_session_id: Option<String>,
    state_push_pending: bool,
    snapshot_write_blocked: bool,
    active_page_id: Option<PageId>,
    startup_pages: Vec<StartupPage>,
    startup_active_index: usize,
    restore_tabs_enabled: bool,
    restore_on_next_open: bool,
    last_saved_snapshot: Option<Snapshot>,
    last_title_snapshot_save_at: Option<Instant>,
    /// Vrai dès que les onglets enregistrés ont été lus ou réécrits par ce programme.
    saved_tabs_known: bool,
    /// Pages demandées pendant cette lecture ; vrai : la page sera affichée.
    waiting_pages: Vec<(StartupPage, bool)>,
    pending_open: bool,
    background_requested: bool,
    pending_navigation_url: Option<String>,
    startup_retry_used: bool,
    controlled: bool,
    last_agent_activity_at: Option<Instant>,
    closing_started: Option<Instant>,
    closing_error: Option<String>,
    project: Option<media_import::Project>,
    target_project: Option<media_import::ProjectTarget>,
    active_project_id: String,
    project_generation: u64,
    project_id_observed: bool,
    project_poll_error: Option<String>,
    recovered_project_poll_error: Option<String>,
    project_poll_worker: Option<super::jobs_poll::Task<ProjectPollResult>>,
    project_change_pending: bool,
    last_project_poll: Option<Instant>,
    last_report_operation_id: String,
    ui_signals: capture_actions::UiSignals,
    favicons: Arc<HashMap<String, String>>,
    /// Thème effectif du Shell (`light` ou `dark`), suivi par Chromium.
    pub(in crate::sites) appearance: &'static str,
    pub(in crate::sites) shell_shortcuts: VecDeque<String>,
    import_after_project_choice: Option<(String, String, Vec<String>)>,
    pending_download_destination: Option<String>,
    project_context_history: VecDeque<native_downloads::ProjectContextAtDownload>,
    native_downloads: native_downloads::NativeDownloads,
    resume_picker_after_mode_switch: bool,
    extensions_catalog: browser_extensions::Catalog,
    extensions_catalog_loaded: bool,
    loaded_extension_ids: HashSet<String>,
    extensions_busy: bool,
    extensions_last_error: Option<String>,
    extensions_dir_fingerprint: u64,
    extensions_last_scan_at: Option<Instant>,
    extensions_io_task: Option<super::jobs_poll::Task<ExtensionIoResult>>,
}

impl Default for FlowBrowser {
    fn default() -> Self {
        Self {
            presentation: lifecycle::Presentation::default(),
            session: None,
            startup_task: None,
            session_generation: 0,
            snapshot_io_task: None,
            snapshot_io_in_flight: None,
            pending_snapshot_io: None,
            snapshot_io_sequence: 0,
            snapshot_restore_generation: None,
            pending_snapshot: None,
            snapshot_retry_at: None,
            status: String::new(),
            error_feedback: None,
            controller: None,
            requested_url: String::new(),
            pages: Vec::new(),
            tab_suspender: TabSuspender::new(),
            last_page_by_session: HashMap::new(),
            controller_page_binding: None,
            session_catalog: None,
            catalog_io_task: None,
            catalog_io_operation: None,
            catalog_write_blocked: false,
            pending_activate_session_id: None,
            state_push_pending: false,
            snapshot_write_blocked: false,
            active_page_id: None,
            startup_pages: Vec::new(),
            startup_active_index: 0,
            restore_tabs_enabled: true,
            restore_on_next_open: true,
            last_saved_snapshot: None,
            last_title_snapshot_save_at: None,
            saved_tabs_known: false,
            waiting_pages: Vec::new(),
            pending_open: false,
            background_requested: false,
            pending_navigation_url: None,
            startup_retry_used: false,
            controlled: false,
            last_agent_activity_at: None,
            closing_started: None,
            closing_error: None,
            project: None,
            target_project: None,
            active_project_id: String::new(),
            project_generation: 0,
            project_id_observed: false,
            project_poll_error: None,
            recovered_project_poll_error: None,
            project_poll_worker: None,
            project_change_pending: false,
            last_project_poll: None,
            last_report_operation_id: String::new(),
            ui_signals: capture_actions::UiSignals::default(),
            favicons: Arc::default(),
            appearance: "dark",
            shell_shortcuts: VecDeque::new(),
            import_after_project_choice: None,
            pending_download_destination: None,
            project_context_history: VecDeque::new(),
            native_downloads: native_downloads::NativeDownloads::new(),
            resume_picker_after_mode_switch: false,
            extensions_catalog: browser_extensions::Catalog::default(),
            extensions_catalog_loaded: false,
            loaded_extension_ids: HashSet::new(),
            extensions_busy: false,
            extensions_last_error: None,
            extensions_dir_fingerprint: 0,
            extensions_last_scan_at: None,
            extensions_io_task: None,
        }
    }
}

/// Partie de l’état du contrôleur affichée par le mode capture : un changement
/// (média sélectionné, progression, verrou) est poussé aussitôt vers l’interface.
fn visible_controller_state(
    state: &controller::State,
) -> (controller::Phase, bool, bool, Option<String>) {
    (
        state.phase.clone(),
        state.connected,
        state.download_retry_available,
        state
            .pending_import
            .as_ref()
            .map(|pending| pending.operation_id.clone()),
    )
}

/// Une reprise réutilise l’identifiant d’opération : l’heure distingue ses rapports.
fn report_key(report: &media_import::ImportReport) -> String {
    format!("{}@{}", report.operation_id, report.completed_at_ms)
}

fn tabs_snapshot_path() -> Result<PathBuf, String> {
    let profile = profile()?;
    let directory = profile
        .parent()
        .ok_or("Dossier local du navigateur indisponible.")?;
    Ok(directory.join("browser-tabs.json"))
}

impl FlowBrowser {
    pub(super) fn presentation_phase_label(&self) -> &'static str {
        if self.presentation_failed() {
            return "error";
        }
        match self
            .session
            .as_ref()
            .map(|session| session.component.presentation_phase())
        {
            Some(embed::protocol::PresentationPhase::Visible) => "visible",
            Some(embed::protocol::PresentationPhase::Preparing) => "preparing",
            _ => "hidden",
        }
    }

    /// Distingue un échec de la vue d’une erreur d’action : seule la première
    /// remplace la page, l’autre reste lisible sous une page toujours affichée.
    fn presentation_failed(&self) -> bool {
        self.error_feedback.is_some()
            && match self.session.as_ref() {
                Some(session) => {
                    self.closing_error.is_some() || session.component.has_presentation_error()
                }
                None => self.startup_task.is_none() && !self.pending_open,
            }
    }

    fn poll_catalog_io(&mut self, ctx: &HostWakeup) {
        if let Some(task) = self.catalog_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.catalog_io_task = None;
                    self.catalog_io_operation = None;
                    match result.operation {
                        CatalogIoOperation::Load => match result.result {
                            Ok(catalog) => {
                                let mut registration_error = None;
                                if let Some(session) = &self.session {
                                    for browser_session in catalog.sessions() {
                                        if browser_session.id == DEFAULT_SESSION_ID {
                                            continue;
                                        }
                                        if let Err(error) =
                                            session.component.register_session(&browser_session.id)
                                        {
                                            registration_error = Some(error);
                                            break;
                                        }
                                    }
                                }
                                if let Some(error) = registration_error {
                                    self.catalog_write_blocked = true;
                                    self.set_error_feedback(format!(
                                        "Impossible d’enregistrer les sessions rechargées dans Chromium : {error}"
                                    ));
                                } else {
                                    self.session_catalog = Some(catalog);
                                }
                                self.state_push_pending = true;
                            }
                            Err(error) => {
                                self.catalog_write_blocked = true;
                                self.set_error_feedback(format!("{error} · catalogue conservé."));
                            }
                        },
                        CatalogIoOperation::Save { action } => match result.result {
                            Ok(saved) => {
                                self.session_catalog = Some(saved);
                                self.state_push_pending = true;
                                if let Some(action) = action {
                                    match action {
                                        CatalogAction::Create(session_id) => {
                                            let mut registration_ok = true;
                                            if let Some(session) = &self.session
                                                && let Err(error) =
                                                    session.component.register_session(&session_id)
                                            {
                                                registration_ok = false;
                                                if self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                                {
                                                    self.pending_activate_session_id = None;
                                                }
                                                self.set_error_feedback(error);
                                            }
                                            if registration_ok
                                                && self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                            {
                                                let switch_res =
                                                    self.switch_browser_session_with_auto_extensions(
                                                        &session_id,
                                                    );
                                                if let Err(error) = switch_res {
                                                    self.pending_activate_session_id = None;
                                                    self.set_error_feedback(error);
                                                }
                                            }
                                        }
                                        CatalogAction::Delete(session_id) => {
                                            self.last_page_by_session.remove(&session_id);
                                            let victim_ids: Vec<PageId> = self
                                                .pages
                                                .iter()
                                                .filter(|page| page.session_id == session_id)
                                                .map(|page| page.id)
                                                .collect();
                                            let active_was_deleted = self
                                                .active_page_id
                                                .is_some_and(|id| victim_ids.contains(&id))
                                                || self.pending_activate_session_id.as_deref()
                                                    == Some(session_id.as_str())
                                                || (!self.pages.is_empty()
                                                    && victim_ids.len() == self.pages.len());
                                            if active_was_deleted {
                                                let fallback_page_id = self
                                                    .pages
                                                    .iter()
                                                    .rev()
                                                    .find(|page| {
                                                        page.session_id == DEFAULT_SESSION_ID
                                                    })
                                                    .map(|page| page.id);
                                                self.pending_activate_session_id =
                                                    Some(DEFAULT_SESSION_ID.to_owned());
                                                if let Some(session) = self.session.as_mut() {
                                                    if let Some(fallback_id) = fallback_page_id {
                                                        let _ = session
                                                            .component
                                                            .activate_page(fallback_id);
                                                    } else {
                                                        let _ = session
                                                            .component
                                                            .open_url_in_session(
                                                                BROWSER_HOME_URL,
                                                                DEFAULT_SESSION_ID,
                                                                false,
                                                            );
                                                    }
                                                } else if fallback_page_id.is_none() {
                                                    let _ = self.reopen_cached_page_in_session(
                                                        BROWSER_HOME_URL,
                                                        DEFAULT_SESSION_ID,
                                                    );
                                                }
                                            }
                                            if let Some(session) = self.session.as_mut() {
                                                for page_id in victim_ids {
                                                    let _ = session.component.close_page(page_id);
                                                }
                                            } else {
                                                self.pages
                                                    .retain(|page| page.session_id != session_id);
                                            }
                                        }
                                    }
                                }
                            }
                            Err(error) => {
                                self.pending_activate_session_id = None;
                                if error.starts_with("Le catalogue a changé dans une autre fenêtre")
                                {
                                    self.catalog_write_blocked = true;
                                    self.session_catalog = None;
                                }
                                self.set_error_feedback(error);
                            }
                        },
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.catalog_io_task = None;
                    self.catalog_write_blocked =
                        matches!(self.catalog_io_operation, Some(CatalogIoOperation::Load));
                    self.catalog_io_operation = None;
                    self.set_error_feedback(format!("Worker du catalogue interrompu : {error}"));
                }
                Ok(None) => {}
            }
        }
        if self.catalog_io_task.is_none()
            && self.session_catalog.is_none()
            && !self.catalog_write_blocked
        {
            match cef_sessions_catalog_path() {
                Ok(path) => match super::jobs_poll::Task::spawn(
                    "sites-browser-sessions-load",
                    ctx.clone(),
                    move || {
                        let result = browser_sessions::load(&path);
                        Ok(CatalogIoResult {
                            operation: CatalogIoOperation::Load,
                            result,
                        })
                    },
                ) {
                    Ok(task) => {
                        self.catalog_io_operation = Some(CatalogIoOperation::Load);
                        self.catalog_io_task = Some(task);
                    }
                    Err(error) => {
                        self.catalog_write_blocked = true;
                        self.set_error_feedback(format!(
                            "Impossible de démarrer la lecture du catalogue : {error}"
                        ));
                    }
                },
                Err(error) => {
                    self.catalog_write_blocked = true;
                    self.set_error_feedback(format!("Chemin du catalogue indisponible : {error}"));
                }
            }
        }
        if self.catalog_io_task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn schedule_catalog_save(
        &mut self,
        expected: Catalog,
        catalog: Catalog,
        action: Option<CatalogAction>,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        if self.catalog_write_blocked {
            return Err("Le catalogue invalide ou inconnu est conservé; aucune modification ne sera écrite.".into());
        }
        if self.catalog_io_task.is_some() {
            return Err("La sauvegarde des sessions est déjà en cours.".into());
        }
        let path = cef_sessions_catalog_path()?;
        let expected_catalog = expected.clone();
        let operation_catalog = catalog.clone();
        let operation = CatalogIoOperation::Save {
            action: action.clone(),
        };
        let task =
            super::jobs_poll::Task::spawn("sites-browser-sessions-save", ctx.clone(), move || {
                let result =
                    browser_sessions::save_if_current(&path, &expected_catalog, &operation_catalog)
                        .map(|()| operation_catalog);
                if let (Ok(_), Some(CatalogAction::Delete(session_id))) = (&result, &action) {
                    browser_sessions::unlink_from_channels(session_id);
                }
                Ok(CatalogIoResult {
                    operation: CatalogIoOperation::Save { action },
                    result,
                })
            })?;
        self.catalog_io_operation = Some(operation);
        self.catalog_io_task = Some(task);
        Ok(())
    }

    pub fn create_browser_session(
        &mut self,
        name: &str,
        ctx: &HostWakeup,
    ) -> Result<String, String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        let session = catalog.create(name)?;
        let id = session.id.clone();
        self.pending_activate_session_id = Some(id.clone());
        self.state_push_pending = true;
        if let Err(error) = self.schedule_catalog_save(
            expected,
            catalog,
            Some(CatalogAction::Create(id.clone())),
            ctx,
        ) {
            self.pending_activate_session_id = None;
            return Err(error);
        }
        Ok(id)
    }

    pub fn rename_browser_session(
        &mut self,
        id: &str,
        name: &str,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        catalog.rename(id, name)?;
        self.schedule_catalog_save(expected, catalog, None, ctx)
    }

    pub fn delete_browser_session(
        &mut self,
        id: &str,
        ctx: &HostWakeup,
    ) -> Result<bool, String> {
        let expected = self
            .session_catalog
            .clone()
            .ok_or("Chargement du catalogue de sessions en cours.")?;
        let mut catalog = expected.clone();
        catalog.delete(id)?;
        let was_active = self.active_session_id() == Some(id)
            || self.pending_activate_session_id.as_deref() == Some(id);
        self.schedule_catalog_save(
            expected,
            catalog,
            Some(CatalogAction::Delete(id.to_owned())),
            ctx,
        )?;
        self.state_push_pending = true;
        Ok(was_active)
    }

    pub(in crate::sites) fn take_state_push_pending(&mut self) -> bool {
        std::mem::take(&mut self.state_push_pending)
    }

    pub(in crate::sites) fn clear_pending_session_switch(&mut self) {
        self.pending_activate_session_id = None;
        self.state_push_pending = true;
    }

    pub fn retry_browser_sessions_catalog(&mut self) {
        if self.catalog_io_task.is_none() {
            self.session_catalog = None;
            self.catalog_write_blocked = false;
            self.error_feedback = None;
        }
    }

    pub fn browser_sessions_need_retry(&self) -> bool {
        self.catalog_write_blocked && self.catalog_io_task.is_none()
    }

    pub fn browser_sessions_busy(&self) -> bool {
        self.catalog_io_task.is_some()
    }

    pub fn sessions(&self) -> &[BrowserSession] {
        self.session_catalog
            .as_ref()
            .map(Catalog::sessions)
            .unwrap_or(&[])
    }

    pub fn page_session_id(&self, page_id: PageId) -> Option<&str> {
        self.pages
            .iter()
            .find(|page| page.id == page_id)
            .map(|page| page.session_id.as_str())
    }

    pub fn active_session_id(&self) -> Option<&str> {
        if let Some(pending) = self.pending_activate_session_id.as_deref() {
            return Some(pending);
        }
        if let Some(active) = self.active_page_id
            && let Some(session_id) = self.page_session_id(active)
        {
            return Some(session_id);
        }
        self.startup_pages
            .get(self.startup_active_index)
            .map(|page| page.state.session_id.as_str())
    }

    pub fn switch_browser_session(&mut self, session_id: &str) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine l’action en cours avant de changer de session.".into());
        }
        if !self
            .session_catalog
            .as_ref()
            .is_some_and(|catalog| catalog.contains(session_id))
        {
            return Err("Session navigateur inconnue; aucune page n’a été ouverte.".into());
        }
        let last_used = self
            .last_page_by_session
            .get(session_id)
            .copied()
            .filter(|page_id| {
                self.pages
                    .iter()
                    .any(|page| page.id == *page_id && page.session_id == session_id)
            });
        let result = if let Some(page_id) = last_used.or_else(|| {
            self.pages
                .iter()
                .rev()
                .find(|page| page.session_id == session_id)
                .map(|page| page.id)
        }) {
            self.last_page_by_session
                .insert(session_id.to_owned(), page_id);
            self.activate_page(page_id)
        } else if let Some(session) = self.session.as_mut() {
            session
                .component
                .open_url_in_session(BROWSER_HOME_URL, session_id, false)
        } else {
            self.reopen_cached_page_in_session(BROWSER_HOME_URL, session_id)
        };
        if result.is_ok() {
            self.pending_activate_session_id = Some(session_id.to_owned());
            self.state_push_pending = true;
        }
        result
    }

    #[allow(dead_code)]
    pub fn diagnostic_placement(&self) -> Result<Option<serde_json::Value>, String> {
        let Some(session) = &self.session else {
            return Ok(None);
        };
        let component = &session.component;
        let Some(child) = component.window else {
            return Ok(None);
        };
        let actual = windows::child_placement(component.parent as _, child as _)?;
        Ok(Some(serde_json::json!({
            "requested": component.requested_bounds(),
            "actual": {"x":actual.x,"y":actual.y,"width":actual.width,"height":actual.height,"dpi":actual.dpi},
            "pid":component.pid,
            "parent":component.parent as u64,
            "child":child as u64,
        })))
    }

    pub(in crate::sites) fn set_error_feedback(&mut self, error: impl Into<String>) {
        let error = error.into();
        self.status = error.clone();
        self.error_feedback = Some(error);
        self.state_push_pending = true;
    }

    fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.error_feedback = None;
    }

    pub(in crate::sites) fn clear_error_feedback(&mut self) {
        self.error_feedback = None;
        self.state_push_pending = true;
    }

    fn schedule_startup_retry(&mut self) -> bool {
        if self.startup_retry_used {
            return false;
        }
        self.startup_retry_used = true;
        self.pending_open = true;
        self.closing_error = None;
        self.set_error_feedback(
            "Échec temporaire du démarrage Chromium · nouvelle tentative après fermeture…",
        );
        true
    }

    pub(super) fn has_current_project_context(&self) -> bool {
        let Some(project) = self.project.as_ref() else {
            return false;
        };
        self.project_poll_error.is_none()
            && project.project_id == self.active_project_id
            && self.target_project.as_ref().is_some_and(|target| {
                target.project_id == project.project_id && target.import_block_reason.is_none()
            })
    }

    fn record_project_poll_error(&mut self, error: &str) {
        self.project_poll_error = Some(error.to_owned());
        if let Some(target) = self.target_project.as_mut() {
            target.import_block_reason = Some(format!(
                "Le contexte du projet actif n’a pas pu être vérifié : {error}"
            ));
        }

        let binding_frozen = self.controller.as_ref().is_some_and(|controller| {
            controller.state.phase.busy() || controller.state.pending_import.is_some()
        });
        if binding_frozen {
            return;
        }

        if self.project.is_some() {
            let clear_result = self
                .controller
                .as_mut()
                .map(|controller| controller.send(controller::Command::Project(None)))
                .unwrap_or(Ok(()));
            match clear_result {
                Ok(()) => self.project = None,
                Err(clear_error) => self.set_error_feedback(clear_error),
            }
        }
        self.refresh_download_project_context(&self.active_project_id.clone());
    }

    pub fn diagnostic_state(&self) -> serde_json::Value {
        let (selected_count, picking, connected, phase_busy) =
            match self.controller.as_ref() {
                Some(controller) => (
                    controller.state.selection_ids.as_ref().map_or(0, |ids| ids.len()),
                    controller.state.phase.picking(),
                    controller.state.connected,
                    controller.state.phase.busy(),
                ),
                None => (0, false, false, false),
            };
        let target_project = self.target_project.as_ref().map(|target| {
            serde_json::json!({
                "projectId": target.project_id,
                "title": target.title,
                "importBlockReason": target.import_block_reason
            })
        });
        let presentation_phase = self.presentation_phase_label();
        serde_json::json!({
            "controlled": self.controlled,
            "pending_open": self.pending_open,
            "closing": self.closing_started.is_some(),
            "closingTimedOut": self.closing_started.is_some_and(|started| started.elapsed() >= CLOSE_TIMEOUT),
            "requested_url": self.requested_url,
            "status": self.status,
            "has_session": self.session.is_some(),
            "has_controller": self.controller.is_some(),
            "nativeNavigationReady": self.native_navigation_ready(),
            "navigationReady": self.navigation_ready(),
            "navigationLocked": self.navigation_locked(),
            "controlsReady": self.controls_ready(),
            "picking": picking,
            "selectedCount": selected_count,
            "captureArming": self.resume_picker_after_mode_switch,
            "downloadRetryAvailable": self.download_retry_available(),
            "presentationPhase": presentation_phase,
            "presentationError": self.error_feedback,
            "lastError": self.error_feedback,
            "controllerNotice": self.controller.as_ref().map(|controller| controller.state.notice.clone()).filter(|v| !v.is_empty()),
            "controllerError": self.controller.as_ref().and_then(|controller| controller.state.error.clone()),
            "targetProject": target_project,
            "pendingImport": self.controller.as_ref().and_then(|controller| controller.state.pending_import.as_ref()).map(|pending| serde_json::json!({
                "projectId": pending.project_id,
                "operationId": pending.operation_id
            })),
            "importReport": self.controller.as_ref().and_then(|controller| controller.state.import_report.clone()),
            "busy": phase_busy,
            "connected": connected
        })
    }

    pub(in crate::sites) fn favicons(&self) -> Arc<HashMap<String, String>> {
        Arc::clone(&self.favicons)
    }

    fn poll_controller(&mut self) {
        let Some(controller) = self.controller.as_mut() else {
            return;
        };
        let was_busy = controller.state.phase.busy();
        let before = visible_controller_state(&controller.state);
        controller.poll();
        self.state_push_pending |= before != visible_controller_state(&controller.state);
        // Le contrôleur sonde aussi la page en continu : seules les erreurs qui
        // terminent une action demandée remontent, une fois, à l’utilisateur.
        let connection_lost = self.resume_picker_after_mode_switch
            && controller.state.phase == controller::Phase::Disconnected
            && controller.state.error.is_some();
        let failure = ((was_busy && !controller.state.phase.busy()) || connection_lost)
            .then(|| controller.state.error.clone())
            .flatten();
        let destination_needed = std::mem::take(&mut controller.state.destination_needed);
        let imported = controller
            .state
            .import_report
            .as_ref()
            .map(|report| (report_key(report), report.saved_count, report.project_id.clone()))
            .filter(|(key, ..)| *key != self.last_report_operation_id);
        if destination_needed {
            self.request_project_selector();
        }
        if let Some((key, saved_count, project_id)) = imported {
            self.last_report_operation_id = key;
            self.state_push_pending = true;
            if saved_count > 0 {
                self.announce_imported_media(project_id);
            }
        }
        if connection_lost {
            // Sans contrôleur vivant, l’activation en attente verrouillerait les onglets.
            self.resume_picker_after_mode_switch = false;
        }
        if let Some(error) = failure {
            self.set_error_feedback(error);
        }
    }

    pub fn poll(&mut self, ctx: &HostWakeup, project_id: &str) -> Result<(), String> {
        if self.active_project_id != project_id {
            if let Some(controller) = self.controller.as_ref() {
                // Do not let a download started while the new project is still
                // resolving inherit the previous project's destination.
                controller.set_download_project(None)?;
            }
            self.active_project_id = project_id.to_owned();
            self.project_generation = self.project_generation.wrapping_add(1);
            self.record_download_project_context(project_id, self.project_generation, false);
            if self.project_id_observed && !project_id.trim().is_empty() {
                self.native_downloads
                    .project_selection_started(project_id, self.project_generation);
                self.apply_native_download_effects();
            }
            self.project_id_observed = true;
            let binding_frozen = self.controller.as_ref().is_some_and(|controller| {
                controller.state.phase.busy() || controller.state.pending_import.is_some()
            });
            if !binding_frozen {
                self.project = None;
                self.target_project = None;
            }
            self.project_change_pending = true;
            self.last_project_poll = None;
            if let Some(error) = self.project_poll_error.take() {
                self.recovered_project_poll_error = Some(error);
            }
        } else if !self.project_id_observed {
            self.project_id_observed = true;
            self.record_download_project_context(project_id, self.project_generation, false);
        }
        self.native_downloads.poll(ctx);
        self.apply_native_download_effects();
        self.poll_controller();
        let capture_locked = self.capture_locked();
        if let Some(session) = self.session.as_mut() {
            session.component.sync_capture_lock(capture_locked);
            session.component.sync_appearance(self.appearance);
        }
        if self.controller.as_ref().is_some_and(|controller| {
            controller.state.phase.busy() || controller.state.pending_import.is_some()
        }) {
            return Ok(());
        }
        if self.project_change_pending {
            if let Some(controller) = &mut self.controller {
                controller.send(controller::Command::Project(None))?;
            }
            self.project_change_pending = false;
            self.project = None;
            self.target_project = None;
        }

        let completed_project_poll = self
            .project_poll_worker
            .as_mut()
            .map(super::jobs_poll::Task::try_take);
        if let Some(result) = completed_project_poll {
            match result {
                Ok(Some(Ok(result))) => {
                    self.project_poll_worker = None;
                    if project_poll_matches_request(
                        &result,
                        &self.active_project_id,
                        self.project_generation,
                    ) {
                        let context = match result.context {
                            Ok(context) => {
                                if let Some(error) = self.project_poll_error.take() {
                                    self.recovered_project_poll_error = Some(error);
                                }
                                context
                            }
                            Err(error) => {
                                self.record_project_poll_error(&error);
                                return Err(error);
                            }
                        };
                        let next_project = context.import_project;
                        let changed = self.project.as_ref().map(|project| {
                            (
                                &project.project_id,
                                &project.title,
                                project.revision,
                                &project.draft_id,
                            )
                        }) != next_project.as_ref().map(|project| {
                            (
                                &project.project_id,
                                &project.title,
                                project.revision,
                                &project.draft_id,
                            )
                        });
                        let explicit_destination = self.pending_download_destination.as_deref()
                            == Some(self.active_project_id.as_str());
                        if changed {
                            if let Some(controller) = &mut self.controller {
                                let command = if explicit_destination {
                                    match next_project.clone() {
                                        Some(project) => {
                                            controller::Command::ProjectDestination(project)
                                        }
                                        None => controller::Command::Project(None),
                                    }
                                } else {
                                    controller::Command::Project(next_project.clone())
                                };
                                controller.send(command)?;
                            }
                            self.project = next_project;
                            if explicit_destination {
                                self.pending_download_destination = None;
                            }
                        } else if explicit_destination
                            && let (Some(controller), Some(project)) =
                                (&mut self.controller, self.project.clone())
                        {
                            controller.send(controller::Command::ProjectDestination(project))?;
                            self.pending_download_destination = None;
                        }
                        self.native_downloads.project_context_available(
                            self.project.clone(),
                            &self.active_project_id,
                            self.project_generation,
                        );
                        self.apply_native_download_effects();
                        self.target_project = Some(context.target);
                        self.refresh_download_project_context(project_id);
                    }
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.project_poll_worker = None;
                    self.record_project_poll_error(&error);
                    return Err(error);
                }
                Ok(None) => {}
            }
        }

        if let Some((target_id, page, selection_ids)) = self.import_after_project_choice.as_ref() {
            let same_selection = self.controller.as_ref().is_some_and(|controller| {
                controller.selection_destination_is_current(target_id, page, selection_ids)
            });
            if !same_selection {
                self.import_after_project_choice = None;
                self.set_error_feedback("La sélection a changé ou a été réinitialisée. Vérifie les médias, puis relance l’import.");
            } else if self.has_current_project_context()
                && let (Some(controller), Some(project)) =
                    (self.controller.as_mut(), self.project.as_ref())
            {
                controller.send(controller::Command::ImportDeferred {
                    project: project.clone(),
                    expected_selection_ids: selection_ids.clone(),
                })?;
                self.import_after_project_choice = None;
            }
        }

        let due = self
            .last_project_poll
            .is_none_or(|last| last.elapsed() >= Duration::from_millis(800));
        if self.project_poll_worker.is_none() && due {
            self.last_project_poll = Some(Instant::now());
            if project_id.trim().is_empty() {
                self.project = None;
                self.target_project = None;
            } else {
                let worker_project_id = project_id.to_owned();
                let worker_generation = self.project_generation;
                let task = super::jobs_poll::Task::spawn(
                    "sites-flow-project-poll",
                    ctx.clone(),
                    move || {
                        let context = media_import::project_context(&worker_project_id);
                        Ok(ProjectPollResult {
                            project_id: worker_project_id,
                            generation: worker_generation,
                            context,
                        })
                    },
                );
                match task {
                    Ok(task) => self.project_poll_worker = Some(task),
                    Err(error) => {
                        self.record_project_poll_error(&error);
                        return Err(error);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn take_recovered_project_poll_error(&mut self) -> Option<String> {
        self.recovered_project_poll_error.take()
    }

    fn apply_native_download_effects(&mut self) {
        let effects = self.native_downloads.take_effects();
        if effects.destination_needed {
            self.request_project_selector();
        }
        if let Some(project_id) = effects.imported_project {
            self.announce_imported_media(project_id);
        }
        if let Some(status) = effects.status {
            self.set_status(status);
        }
        if let Some(error) = effects.error {
            self.set_error_feedback(error);
        }
    }

    fn record_download_project_context(
        &mut self,
        project_id: &str,
        generation: u64,
        explicit_selection: bool,
    ) {
        let project = self
            .project
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .cloned();
        if !explicit_selection
            && let Some(last) = self.project_context_history.back_mut()
            && last.project_id == project_id
        {
            last.project = project;
            last.generation = last.generation.max(generation);
            return;
        }
        self.project_context_history
            .push_back(native_downloads::ProjectContextAtDownload {
                selected_at_us: project_context_now_us(),
                project_id: project_id.to_owned(),
                project,
                generation,
            });
        while self.project_context_history.len() > 128 {
            self.project_context_history.pop_front();
        }
    }

    fn refresh_download_project_context(&mut self, project_id: &str) {
        let project = self
            .project
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .cloned();
        if let Some(context) = self
            .project_context_history
            .iter_mut()
            .rev()
            .find(|context| context.project_id == project_id)
        {
            context.project = project;
            context.generation = context.generation.max(self.project_generation);
        }
    }

    pub fn current_page(&self) -> Option<&str> {
        let active_id = self.active_page_id?;
        self.pages
            .iter()
            .find(|page| page.id == active_id)
            .map(|page| page.url.as_str())
            .filter(|url| !url.is_empty())
    }

    pub fn pages(&self) -> &[PageInfo] {
        &self.pages
    }

    /// Exposes saved `startup_pages` as non-interactive sleeping rows while
    /// CEF is still starting up so the rail is populated immediately.
    pub(in crate::sites) fn preview_pages_for_snapshot(
        &self,
    ) -> Option<(Vec<PageInfo>, Option<PageId>)> {
        if !self.pages.is_empty() || !self.saved_tabs_known || self.startup_pages.is_empty() {
            return None;
        }
        let pages = self
            .startup_pages
            .iter()
            .enumerate()
            .map(|(idx, page)| PageInfo {
                id: -(idx as PageId) - 1,
                title: page.state.title.clone(),
                url: page.state.url.clone(),
                session_id: page.state.session_id.clone(),
                target_id: None,
                discarded: true,
                detached: false,
                favicon_key: None,
            })
            .collect();
        let active_id = (self.startup_active_index < self.startup_pages.len())
            .then(|| -(self.startup_active_index as PageId) - 1);
        Some((pages, active_id))
    }

    pub fn active_page_id(&self) -> Option<PageId> {
        self.active_page_id
    }

    pub fn has_page_view(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.component.window.is_some())
    }

    /// Offers a manual retry only after startup has stopped and no CEF view remains.
    pub fn can_retry_open(&self) -> bool {
        !self.has_page_view()
            && self.session.is_none()
            && self.startup_task.is_none()
            && !self.pending_open
            && self.closing_started.is_none()
            && (self.startup_retry_used || !self.pages.is_empty())
            && (self.error_feedback.is_some() || self.closing_error.is_some())
    }

    /// Retries a failed CEF startup with its existing pending tab plan.
    /// A user-entered URL still goes through `open`, which intentionally starts
    /// a new navigation plan instead of being mistaken for a retry.
    pub fn retry_pending_startup(&mut self) -> bool {
        if !self.can_retry_open()
            || !self.pages.is_empty()
            || self.startup_pages.is_empty()
            || self.startup_active_index >= self.startup_pages.len()
            || self.restore_on_next_open
            || self.snapshot_restore_generation.is_some()
        {
            return false;
        }

        self.startup_retry_used = false;
        self.advance_session_generation();
        self.requested_url = self.startup_pages[self.startup_active_index].state.url.clone();
        self.pending_navigation_url = None;
        self.pending_open = true;
        self.closing_error = None;
        self.set_status("Nouvelle tentative · reprise des onglets du Navigateur…");
        true
    }

    /// Returns only the startup/close failures that the manual retry can address.
    pub fn retry_error_feedback_messages(&self) -> Vec<String> {
        let mut messages: Vec<String> = Vec::new();
        for error in [
            self.error_feedback.as_deref(),
            self.closing_error.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !messages.iter().any(|existing| existing == error) {
                messages.push(error.to_owned());
            }
        }
        messages
    }

    pub fn native_navigation_ready(&self) -> bool {
        self.session
            .as_ref()
            .and_then(|session| session.component.window)
            .is_some_and(|window| windows::native_chrome_viewport(window as _))
    }

    #[cfg(test)]
    fn queue_snapshot_clear(&mut self) {
        self.snapshot_io_sequence = self.snapshot_io_sequence.wrapping_add(1);
        let session_ids = self
            .session_catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .sessions()
                    .iter()
                    .map(|session| session.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.pending_snapshot_io = Some(SnapshotIoRequest::Clear {
            sequence: self.snapshot_io_sequence,
            session_ids,
        });
        self.snapshot_retry_at = None;
    }

    fn queue_snapshot_save(&mut self, snapshot: Snapshot) {
        self.snapshot_io_sequence = self.snapshot_io_sequence.wrapping_add(1);
        self.pending_snapshot = Some(snapshot.clone());
        self.last_title_snapshot_save_at = Some(Instant::now());
        self.pending_snapshot_io = Some(SnapshotIoRequest::Save {
            sequence: self.snapshot_io_sequence,
            snapshot,
        });
        self.snapshot_retry_at = None;
    }

    fn poll_snapshot_io(&mut self, ctx: &HostWakeup) {
        if let Some(task) = self.snapshot_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.snapshot_io_task = None;
                    self.snapshot_io_in_flight = None;
                    self.apply_snapshot_io_result(result);
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.snapshot_io_task = None;
                    let failed = self.snapshot_io_in_flight.take();
                    self.set_error_feedback(format!(
                        "Worker de sauvegarde des onglets interrompu : {error}"
                    ));
                    self.retry_snapshot_operation(failed);
                }
                Ok(None) => {}
            }
        }
        if self.snapshot_io_task.is_some()
            || self.snapshot_retry_at.is_some_and(|at| Instant::now() < at)
        {
            return;
        }
        let Some(request) = self.pending_snapshot_io.take() else {
            return;
        };
        let worker_request = request.clone();
        match super::jobs_poll::Task::spawn("sites-browser-tabs-io", ctx.clone(), move || {
            let result = tabs_snapshot_path().and_then(|path| match &worker_request {
                SnapshotIoRequest::Load { .. } => browser_tabs::load(&path),
                SnapshotIoRequest::Save { snapshot, .. } => {
                    browser_tabs::save(&path, snapshot).map(|()| None)
                }
                #[cfg(test)]
                SnapshotIoRequest::Clear { session_ids, .. } => {
                    browser_tabs::clear_validated(&path, session_ids).map(|()| None)
                }
            });
            Ok(SnapshotIoResult {
                request: worker_request,
                result,
            })
        }) {
            Ok(task) => {
                self.snapshot_io_in_flight = Some(request);
                self.snapshot_io_task = Some(task);
            }
            Err(error) => {
                self.set_error_feedback(error);
                self.pending_snapshot_io = Some(request);
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
        }
    }

    fn apply_snapshot_io_result(&mut self, result: SnapshotIoResult) {
        match result.request {
            SnapshotIoRequest::Load { generation } => {
                if self.snapshot_restore_generation != Some(generation)
                    || generation != self.session_generation
                {
                    return;
                }
                self.snapshot_restore_generation = None;
                self.saved_tabs_known = true;
                match result.result {
                    Ok(Some(snapshot)) => {
                        let mut filtered_pages = Vec::with_capacity(snapshot.pages.len());
                        let mut filtered_active = 0usize;
                        let mut saw_orphan = false;
                        for (idx, page) in snapshot.pages.iter().enumerate() {
                            let valid = self
                                .session_catalog
                                .as_ref()
                                .is_some_and(|catalog| catalog.contains(&page.session_id));
                            if !valid {
                                saw_orphan = true;
                                continue;
                            }
                            if idx == snapshot.active_index {
                                filtered_active = filtered_pages.len();
                            }
                            filtered_pages.push(PageState {
                                url: if page.url == "about:blank" {
                                    BROWSER_HOME_URL.to_owned()
                                } else {
                                    page.url.clone()
                                },
                                session_id: page.session_id.clone(),
                                title: page.title.clone(),
                                last_in_session: page.last_in_session,
                            });
                        }
                        if saw_orphan
                            && let Ok(path) = tabs_snapshot_path()
                        {
                            browser_tabs::backup_orphan_snapshot(&path);
                        }
                        if filtered_pages.is_empty() {
                            self.startup_pages = vec![StartupPage::lazy(PageState::new(
                                BROWSER_HOME_URL,
                                DEFAULT_SESSION_ID,
                            ))];
                            self.startup_active_index = 0;
                            self.requested_url = BROWSER_HOME_URL.to_owned();
                            self.last_saved_snapshot = None;
                            self.pending_snapshot = None;
                            self.state_push_pending = true;
                            self.set_status(
                                "Sessions absentes du catalogue écartées · sauvegarde conservée en secours.",
                            );
                            self.append_waiting_pages(false);
                            return;
                        }
                        if saw_orphan {
                            filtered_active = filtered_active.min(filtered_pages.len() - 1);
                            self.set_status(
                                "Pages de sessions supprimées écartées (copie browser-tabs.orphans-backup.json créée).",
                            );
                        }
                        let source_active = if saw_orphan {
                            filtered_active
                        } else {
                            snapshot.active_index
                        };
                        let (deduped_pages, deduped_active_index) =
                            browser_tabs::deduplicate_home_pages(filtered_pages, source_active);
                        self.startup_pages = deduped_pages
                            .into_iter()
                            .map(StartupPage::lazy)
                            .collect();
                        self.startup_active_index = deduped_active_index;
                        self.requested_url = self
                            .startup_pages
                            .get(self.startup_active_index)
                            .map(|page| page.state.url.clone())
                            .unwrap_or_else(|| BROWSER_HOME_URL.to_owned());
                        self.last_saved_snapshot = if saw_orphan { None } else { Some(snapshot) };
                        self.pending_snapshot = None;
                        self.state_push_pending = true;
                        if !saw_orphan {
                            self.set_status("Restauration des onglets du Navigateur…");
                        }
                        self.append_waiting_pages(true);
                    }
                    Ok(None) => self.append_waiting_pages(false),
                    Err(error) => {
                        self.snapshot_write_blocked = true;
                        self.restore_on_next_open = self.restore_tabs_enabled;
                        self.set_error_feedback(format!(
                            "{error} · la sauvegarde est conservée; ouverture de l’adresse demandée."
                        ));
                        self.append_waiting_pages(false);
                    }
                }
            }
            SnapshotIoRequest::Save { sequence, snapshot } => match result.result {
                Ok(_) => {
                    self.saved_tabs_known = true;
                    if sequence == self.snapshot_io_sequence {
                        self.last_saved_snapshot = Some(snapshot.clone());
                        self.last_title_snapshot_save_at = Some(Instant::now());
                        if self.pending_snapshot.as_ref() == Some(&snapshot) {
                            self.pending_snapshot = None;
                        }
                    }
                    self.snapshot_retry_at = None;
                }
                Err(error) => {
                    if sequence == self.snapshot_io_sequence {
                        self.set_error_feedback(error);
                        self.pending_snapshot = Some(snapshot.clone());
                        self.pending_snapshot_io =
                            Some(SnapshotIoRequest::Save { sequence, snapshot });
                        self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
                    }
                }
            },
            #[cfg(test)]
            SnapshotIoRequest::Clear { sequence, .. } => match result.result {
                Ok(_) => {
                    self.saved_tabs_known = true;
                    if sequence == self.snapshot_io_sequence {
                        self.last_saved_snapshot = None;
                        self.pending_snapshot = None;
                    }
                    self.snapshot_retry_at = None;
                }
                Err(error) => {
                    if sequence == self.snapshot_io_sequence {
                        self.set_error_feedback(error);
                        self.snapshot_write_blocked = true;
                    }
                }
            },
        }
    }

    fn retry_snapshot_operation(&mut self, failed: Option<SnapshotIoRequest>) {
        let Some(failed) = failed else {
            return;
        };
        match failed {
            SnapshotIoRequest::Load { generation }
                if self.snapshot_restore_generation == Some(generation)
                    && generation == self.session_generation =>
            {
                self.snapshot_restore_generation = None;
                self.restore_on_next_open = self.restore_tabs_enabled;
                self.set_error_feedback(
                    "Lecture du snapshot interrompue; fichier conservé, ouverture de l’adresse demandée.",
                );
                self.append_waiting_pages(false);
            }
            SnapshotIoRequest::Save { sequence, snapshot }
                if sequence == self.snapshot_io_sequence =>
            {
                self.pending_snapshot_io = Some(SnapshotIoRequest::Save { sequence, snapshot });
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
            #[cfg(test)]
            SnapshotIoRequest::Clear {
                sequence,
                session_ids,
            } if sequence == self.snapshot_io_sequence => {
                self.pending_snapshot_io = Some(SnapshotIoRequest::Clear {
                    sequence,
                    session_ids,
                });
                self.snapshot_retry_at = Some(Instant::now() + Duration::from_secs(2));
            }
            _ => {}
        }
    }

    #[cfg(test)]
    pub fn set_restore_tabs_enabled(&mut self, enabled: bool) -> Result<(), String> {
        if self.snapshot_write_blocked {
            return Err("La sauvegarde actuelle est invalide ou d’une version inconnue; elle est conservée.".into());
        }
        if enabled == self.restore_tabs_enabled {
            return Ok(());
        }
        if !enabled {
            if self.session_catalog.is_none() {
                return Err("Le catalogue des sessions est encore en cours de lecture; réessaie avant de désactiver la restauration.".into());
            }
            self.queue_snapshot_clear();
            self.last_saved_snapshot = None;
            self.pending_snapshot = None;
            self.snapshot_restore_generation = None;
            if self.session.is_none() && self.pages.is_empty() {
                self.restore_on_next_open = true;
            }
        } else if self.session.is_none() && self.pages.is_empty() {
            self.restore_on_next_open = true;
        }
        self.restore_tabs_enabled = enabled;
        Ok(())
    }

    pub fn restore_tabs_enabled(&self) -> bool {
        self.restore_tabs_enabled
    }

    /// Sélection ou import dont la page source doit rester en place.
    fn capture_locked(&self) -> bool {
        self.resume_picker_after_mode_switch
            || self.import_busy()
            || self.controller.as_ref().is_some_and(|controller| {
                controller.state.phase.picking() || controller.state.phase.busy()
            })
    }

    pub fn tab_actions_locked(&self) -> bool {
        self.closing_started.is_some()
            || self.capture_locked()
            || self
                .session
                .as_ref()
                .is_some_and(|session| session.component.restore_pending())
    }

    pub fn new_page(&mut self) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine la sélection ou l’import Flow avant de changer de page.".into());
        }
        if let Some(session) = self.session.as_mut() {
            let session_id = self
                .active_page_id
                .and_then(|id| self.pages.iter().find(|page| page.id == id))
                .map(|page| page.session_id.clone())
                .unwrap_or_else(|| DEFAULT_SESSION_ID.to_owned());
            return session.component.new_page(&session_id);
        }
        self.reopen_cached_pages(None)
    }

    pub fn focus_address(&self) -> Result<(), String> {
        let Some(session) = self.session.as_ref() else {
            return Err("Aucune session navigateur CEF active pour focaliser la barre d'adresse.".into());
        };
        session.component.send(embed::protocol::Command::FocusAddress)
    }

    pub fn activate_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine la sélection ou l’import Flow avant de changer de page.".into());
        }
        if let Some(target_session) = self.page_session_id(page_id)
            && self.pending_activate_session_id.as_deref().is_some_and(|pending| pending != target_session)
        {
            self.pending_activate_session_id = None;
            self.state_push_pending = true;
        }
        if let Some(session) = self.session.as_mut() {
            return session.component.activate_page(page_id);
        }
        self.reopen_cached_pages(Some(page_id))
    }

    pub fn close_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine la sélection ou l’import Flow avant de fermer une page.".into());
        }
        let session = self
            .session
            .as_mut()
            .ok_or("Ouvre d’abord le navigateur intégré.")?;
        session.component.close_page(page_id)
    }

    pub fn discard_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.tab_actions_locked() || self.native_downloads.busy() {
            return Err("Termine la sélection ou l’import Flow avant de mettre une page en veille.".into());
        }
        let session = self
            .session
            .as_mut()
            .ok_or("Ouvre d’abord le navigateur intégré.")?;
        session.component.discard_page(page_id)
    }

    pub fn detach_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.tab_actions_locked() || self.native_downloads.busy() {
            return Err("Termine la sélection ou l’import Flow avant de détacher une page.".into());
        }
        let session = self
            .session
            .as_mut()
            .ok_or("Ouvre d’abord le navigateur intégré.")?;
        session.component.detach_page(page_id)
    }

    pub fn reattach_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.tab_actions_locked() || self.native_downloads.busy() {
            return Err("Termine la sélection ou l’import Flow avant de ré-ancrer une page.".into());
        }
        let session = self
            .session
            .as_mut()
            .ok_or("Ouvre d’abord le navigateur intégré.")?;
        session.component.reattach_page(page_id)
    }

    fn persist_pages(&mut self, force: bool) -> Result<(), String> {
        if self.snapshot_write_blocked
            || !self.restore_tabs_enabled
            || self.restore_on_next_open
            || !self.startup_pages.is_empty()
        {
            return Ok(());
        }
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.component.restore_pending())
        {
            return Ok(());
        }
        let (pages, active_index) = page_recovery::build_page_states_from_live(
            &self.pages,
            self.active_page_id,
            &self.last_page_by_session,
        );
        if pages.is_empty() {
            return Ok(());
        }
        let snapshot = match Snapshot::new(pages, active_index) {
            Ok(snapshot) => snapshot,
            Err(_) => {
                // Keep the previous saved snapshot untouched instead of clearing it.
                return Ok(());
            }
        };
        if self.snapshot_retry_at.is_some_and(|at| Instant::now() < at) {
            return Ok(());
        }
        if (!force && self.last_saved_snapshot.as_ref() == Some(&snapshot))
            || self.pending_snapshot.as_ref() == Some(&snapshot)
        {
            return Ok(());
        }
        if !force
            && self
                .last_saved_snapshot
                .as_ref()
                .is_some_and(|saved| saved.structural_eq(&snapshot))
            && self
                .last_title_snapshot_save_at
                .is_some_and(|at| at.elapsed() < TITLE_ONLY_SNAPSHOT_SAVE_INTERVAL)
        {
            return Ok(());
        }
        self.queue_snapshot_save(snapshot);
        Ok(())
    }
    pub fn controls_ready(&self) -> bool {
        self.closing_started.is_none()
            && !self
                .session
                .as_ref()
                .is_some_and(|session| session.component.restore_pending())
            && self
                .controller
                .as_ref()
                .is_some_and(|c| c.state.connected && !c.state.phase.busy())
    }
    pub fn toggle_media_picker(&mut self) -> Result<(), String> {
        let controller = self.controller.as_mut().ok_or("Le contrôleur Flow n’est pas prêt.")?;
        let next = !controller.state.phase.picking();
        controller.send(controller::Command::Picker(next))
    }
    pub fn import_busy(&self) -> bool {
        self.native_downloads.busy()
            || self.controller.as_ref().is_some_and(|controller| {
                controller.state.phase.busy() || controller.state.pending_import.is_some()
            })
    }
    pub fn navigation_locked(&self) -> bool {
        self.closing_started.is_some() || self.resume_picker_after_mode_switch || self.import_busy()
    }
    pub fn navigation_ready(&self) -> bool {
        self.closing_started.is_none()
            && !self
                .session
                .as_ref()
                .is_some_and(|session| session.component.restore_pending())
            && self
                .session
                .as_ref()
                .is_some_and(|s| s.component.window.is_some())
            && !self
                .controller
                .as_ref()
                .is_some_and(|c| c.state.phase.busy())
    }
    pub fn navigation(&self, action: &str) -> Result<(), String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Ouvre d’abord le navigateur.")?;
        let page_id = session
            .component
            .active_page_id()
            .ok_or("Aucune page active dans le navigateur.")?;
        session.component.send(match action {
            "back" => Command::Back { page_id },
            "forward" => Command::Forward { page_id },
            _ => Command::Reload { page_id },
        })
    }

    pub fn import_bookmark(
        &self,
        request: &super::bookmarks::ImportRequest,
    ) -> Result<bool, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Ouvre le gestionnaire natif des favoris avant le transfert.")?;
        let page_id = session
            .component
            .active_page_id()
            .ok_or("Aucune page active dans le navigateur.")?;
        if self.page_session_id(page_id) != Some(DEFAULT_SESSION_ID) {
            return Err("Les favoris Chromium natifs appartiennent à la session d’origine; ouvre son gestionnaire avant le transfert.".into());
        }
        if !matches!(
            session.component.page.as_str(),
            "chrome://bookmarks/" | "chrome://bookmarks"
        ) {
            return Err("Ouvre chrome://bookmarks/ avant de reprendre le transfert.".into());
        }
        session.component.import_bookmark(page_id, request)
    }

    pub fn ensure_site_content_folder(&self, request_id: String) -> Result<bool, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Ouvre le gestionnaire natif des favoris avant la synchronisation.")?;
        let page_id = session
            .component
            .active_page_id()
            .ok_or("Aucune page active dans le navigateur.")?;
        if self.page_session_id(page_id) != Some(DEFAULT_SESSION_ID) {
            return Err("Les favoris Chromium natifs appartiennent à la session d’origine; ouvre son gestionnaire avant la synchronisation.".into());
        }
        if !matches!(
            session.component.page.as_str(),
            "chrome://bookmarks/" | "chrome://bookmarks"
        ) {
            return Err(
                "Ouvre chrome://bookmarks/ avant de préparer le dossier site content.".into(),
            );
        }
        session
            .component
            .ensure_site_content_folder(page_id, request_id)
    }

    pub fn take_bookmark_operation_results(&mut self) -> Vec<embed::BookmarkOperationResult> {
        self.session
            .as_mut()
            .map(|session| session.component.take_bookmark_operation_results())
            .unwrap_or_default()
    }

    pub(in crate::sites) fn mark_agent_activity(&mut self) {
        self.last_agent_activity_at = Some(Instant::now());
    }

    pub(in crate::sites) fn is_controlled(&self) -> bool {
        self.controlled
    }

    pub(in crate::sites) fn is_closing(&self) -> bool {
        self.closing_started.is_some()
    }

    pub(in crate::sites) fn set_controlled_flag(&mut self, controlled: bool) {
        self.controlled = controlled;
    }

    pub(in crate::sites) fn ensure_controlled_for_agent(
        &mut self,
        target_url: Option<&str>,
    ) -> Result<(), String> {
        self.mark_agent_activity();
        if let Some(kind) = self.active_human_verification_kind() {
            let active_host = self
                .session
                .as_ref()
                .map(|session| session.component.page.as_str())
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    self.active_page_id
                        .and_then(|id| self.pages.iter().find(|page| page.id == id))
                        .map(|page| page.url.as_str())
                })
                .and_then(|raw| url::Url::parse(raw).ok())
                .and_then(|parsed| parsed.host_str().map(str::to_owned));
            let target_host = target_url
                .and_then(destination)
                .and_then(|norm| url::Url::parse(&norm).ok())
                .and_then(|parsed| parsed.host_str().map(str::to_owned));
            let same_or_unspecified = target_host.is_none() || target_host == active_host;
            if same_or_unspecified {
                return Err(format!(
                    "BROWSER_HUMAN_VERIFICATION_ACTIVE:{kind}: Une vérification humaine ou une connexion est active dans le navigateur. Terminez-la avant le pilotage agent."
                ));
            }
        }
        let normalized_url = match target_url {
            Some(url) => Some(destination(url).ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?),
            None => None,
        };
        if !self.controlled {
            if !self.is_process_running() && self.closing_started.is_none() {
                self.controlled = true;
                self.open(
                    normalized_url.as_deref().unwrap_or(BROWSER_HOME_URL),
                    normalized_url.is_none(),
                )?;
            } else {
                self.switch_mode(true)?;
                if let Some(url) = normalized_url {
                    if self.startup_pages.is_empty() {
                        self.startup_pages = vec![StartupPage::eager(PageState::new(
                            url.clone(),
                            DEFAULT_SESSION_ID,
                        ))];
                        self.startup_active_index = 0;
                    } else {
                        let idx = self
                            .startup_active_index
                            .min(self.startup_pages.len().saturating_sub(1));
                        self.startup_pages[idx].state.url = url.clone();
                        self.startup_pages[idx].load = true;
                    }
                    self.pending_navigation_url = Some(url.clone());
                    self.requested_url = url;
                    self.pending_open = true;
                }
            }
        } else if let Some(url) = normalized_url {
            self.open(&url, false)?;
        } else if !self.is_process_running() && !self.pending_open {
            self.open(BROWSER_HOME_URL, true)?;
        }
        Ok(())
    }

    fn filter_startup_pages_by_catalog(
        &self,
        states: Vec<PageState>,
        active_idx: usize,
    ) -> (Vec<PageState>, usize) {
        let Some(catalog) = self.session_catalog.as_ref() else {
            return (states, active_idx);
        };
        let mut kept = Vec::with_capacity(states.len());
        let mut next_active = 0usize;
        for (idx, page) in states.into_iter().enumerate() {
            if !catalog.contains(&page.session_id) {
                continue;
            }
            if idx == active_idx {
                next_active = kept.len();
            }
            kept.push(page);
        }
        if kept.is_empty() {
            return (
                vec![PageState::new(BROWSER_HOME_URL, DEFAULT_SESSION_ID)],
                0,
            );
        }
        let clamped = next_active.min(kept.len() - 1);
        (kept, clamped)
    }

    pub(super) fn switch_mode(&mut self, controlled: bool) -> Result<(), String> {
        if self.controlled == controlled {
            return Ok(());
        }
        if self
            .controller
            .as_ref()
            .is_some_and(|c| c.state.phase.busy())
        {
            return Err("Attends la fin de l’import avant de changer de mode.".into());
        }
        if self.closing_started.is_some() {
            // The next process has not started yet. Honour a manual handoff
            // received during shutdown instead of acknowledging and losing it.
            self.controlled = controlled;
            if !controlled {
                self.resume_picker_after_mode_switch = false;
            }
            self.pending_open = true;
            return Ok(());
        }
        let snapshot_restore_pending = self.snapshot_restore_generation.is_some();
        let requested_url = self.requested_url.clone();
        let pending_startup_pages = self.startup_pages.clone();
        let pending_startup_active_index = self.startup_active_index;
        let preserve_pending_startup = self.pages.is_empty() && !pending_startup_pages.is_empty();
        self.startup_retry_used = false;
        if snapshot_restore_pending {
            // Keep the disk snapshot request alive when the mode changes while
            // its asynchronous load is pending.
            self.queue_snapshot_restore(&requested_url);
        } else {
            self.advance_session_generation();
            if preserve_pending_startup {
                // CEF may be starting or connected before it reports its first
                // page. Reuse the startup plan instead of rebuilding it from
                // the still-empty live page list.
                self.startup_pages = pending_startup_pages;
                self.startup_active_index =
                    pending_startup_active_index.min(self.startup_pages.len().saturating_sub(1));
            } else {
                self.snapshot_restore_generation = None;
                self.startup_pages.clear();
                self.startup_active_index = 0;
                let (states, active_idx) = page_recovery::build_page_states_from_live(
                    &self.pages,
                    self.active_page_id,
                    &self.last_page_by_session,
                );
                let (states, active_idx) = self.filter_startup_pages_by_catalog(states, active_idx);
                self.startup_pages = states.into_iter().map(StartupPage::lazy).collect();
                self.startup_active_index = active_idx;
                if self.startup_pages.is_empty()
                    && let Some(page) = self.current_page()
                    && let Some(page) = saved_page_url(page)
                {
                    let session_id = self
                        .active_page_id
                        .and_then(|id| self.pages.iter().find(|page| page.id == id))
                        .map(|page| page.session_id.clone())
                        .filter(|sid| {
                            self.session_catalog
                                .as_ref()
                                .is_none_or(|catalog| catalog.contains(sid))
                        })
                        .unwrap_or_else(|| DEFAULT_SESSION_ID.to_owned());
                    self.startup_pages
                        .push(StartupPage::lazy(PageState::new(page, session_id)));
                }
            }
        }
        if let Some(page) = self.startup_pages.get(self.startup_active_index) {
            self.requested_url = page.state.url.clone();
        }
        self.controlled = controlled;
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.controller.take();
            self.closing_started = Some(Instant::now());
            self.pending_open = true;
            self.set_status("Changement de mode · fermeture du navigateur…");
        } else {
            self.pending_open = true;
        }
        Ok(())
    }

    fn ensure_extensions_catalog_loaded(&mut self) {
        if self.extensions_catalog_loaded {
            return;
        }
        self.extensions_catalog_loaded = true;
        match profile().and_then(|dir| browser_extensions::load_catalog(&dir)) {
            Ok(catalog) => {
                self.extensions_catalog = catalog;
                self.extensions_last_error = None;
            }
            Err(error) => {
                self.extensions_last_error = Some(error);
            }
        }
    }

    pub fn extensions_snapshot(&self) -> serde_json::Value {
        browser_extensions::extensions_snapshot(
            &self.extensions_catalog,
            &self.loaded_extension_ids,
            self.extensions_busy,
            self.extensions_last_error.as_deref(),
        )
    }

    pub(super) fn extension_session_ids(&self) -> Vec<String> {
        self.session_catalog
            .as_ref()
            .map(|catalog| {
                catalog
                    .sessions()
                    .iter()
                    .map(|session| session.id.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| vec![DEFAULT_SESSION_ID.to_owned()])
    }

    pub(super) fn refresh_extensions_catalog_if_stale(&mut self) {
        if self.controlled || self.session.is_none() {
            return;
        }
        self.ensure_extensions_catalog_loaded();
        let Ok(dir) = profile() else {
            return;
        };
        let session_ids = self.extension_session_ids();
        let fp = browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
        if fp == self.extensions_dir_fingerprint {
            return;
        }
        match browser_extensions::sync_webstore_extensions(&dir, &session_ids) {
            Ok(report) => {
                self.extensions_catalog = report.catalog;
                self.extensions_catalog_loaded = true;
                self.extensions_dir_fingerprint = fp;
                self.extensions_last_scan_at = Some(Instant::now());
                self.state_push_pending = true;
            }
            Err(error) => {
                eprintln!("[browser-extensions] pre-switch sync skipped: {error}");
            }
        }
    }

    pub fn sync_extensions(&mut self, ctx: &HostWakeup) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Ok(());
        }
        let session_ids = self.extension_session_ids();
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.extensions_last_scan_at = Some(Instant::now());
        self.state_push_pending = true;
        let task = super::jobs_poll::Task::spawn("sites-browser-extensions-sync", ctx.clone(), move || {
            let outcome = profile().and_then(|dir| {
                let fp = browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
                let report = browser_extensions::sync_webstore_extensions(&dir, &session_ids)?;
                Ok((report, fp))
            });
            Ok(match outcome {
                Ok((report, fp)) => {
                    let notice = match (report.synced_count, report.removed_count) {
                        (s, 0) if s > 0 => Some(format!(
                            "{s} extension(s) Web Store synchronisée(s). Active(s) partout au prochain changement de session."
                        )),
                        (0, r) if r > 0 => Some(format!(
                            "{r} extension(s) retirée(s) du profil partagé. Retrait appliqué partout au prochain changement de session."
                        )),
                        (s, r) if s > 0 && r > 0 => Some(format!(
                            "Extensions synchronisées ({s} ajoutée(s), {r} retirée(s)). Changements appliqués partout au prochain changement de session."
                        )),
                        _ => None,
                    };
                    ExtensionIoResult {
                        catalog: Some(report.catalog),
                        fingerprint: Some(fp),
                        notice,
                        error: None,
                    }
                }
                Err(error) => ExtensionIoResult {
                    catalog: None,
                    fingerprint: None,
                    notice: None,
                    error: Some(error),
                },
            })
        })?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    /// Télécharge les nouvelles versions; elles servent au prochain démarrage.
    pub fn update_extensions(
        &mut self,
        only: Option<String>,
        accept_permissions: bool,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Err("Une opération sur les extensions est déjà en cours.".into());
        }
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        let task = super::jobs_poll::Task::spawn("sites-browser-extensions-update", ctx.clone(), move || {
            let outcome = profile().and_then(|dir| {
                let report = browser_extensions::updates::update_webstore_extensions(
                    &dir,
                    only.as_deref(),
                    accept_permissions,
                )?;
                Ok((report, browser_extensions::load_catalog(&dir)?))
            });
            Ok(match outcome {
                Ok((report, catalog)) => ExtensionIoResult {
                    catalog: Some(catalog),
                    fingerprint: None,
                    notice: (!report.updated.is_empty()).then(|| {
                        format!(
                            "Extensions mises à jour : {}. Actives au prochain démarrage du navigateur.",
                            report.updated.join(", ")
                        )
                    }),
                    error: (!report.errors.is_empty()).then(|| report.errors.join(" ; ")),
                },
                Err(error) => ExtensionIoResult {
                    catalog: None,
                    fingerprint: None,
                    notice: None,
                    error: Some(error),
                },
            })
        })?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    pub fn pick_and_install_local_extension(
        &mut self,
        kind: &str,
        ctx: &HostWakeup,
    ) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Err("Une opération sur les extensions est déjà en cours.".into());
        }
        let kind_owned = kind.trim().to_ascii_lowercase();
        if !matches!(kind_owned.as_str(), "folder" | "crx") {
            return Err("Type d’import d’extension inconnu (folder ou crx attendu).".into());
        }
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        let task = super::jobs_poll::Task::spawn("sites-browser-extensions-pick", ctx.clone(), move || {
            let picked = if kind_owned == "folder" {
                rfd::FileDialog::new()
                    .set_title("Choisir un dossier d’extension décompressé (manifest.json)")
                    .pick_folder()
            } else {
                rfd::FileDialog::new()
                    .set_title("Choisir un paquet d’extension Chrome (.crx)")
                    .add_filter("Extension Chrome", &["crx"])
                    .pick_file()
            };
            let Some(path) = picked else {
                return Ok(ExtensionIoResult {
                    catalog: None,
                    fingerprint: None,
                    notice: None,
                    error: None,
                });
            };
            let outcome = profile().and_then(|dir| {
                let record = browser_extensions::install_local_path(&dir, &path)?;
                let catalog = browser_extensions::load_catalog(&dir)?;
                Ok((record, catalog))
            });
            Ok(match outcome {
                Ok((record, catalog)) => ExtensionIoResult {
                    catalog: Some(catalog),
                    fingerprint: None,
                    notice: Some(format!(
                        "Extension « {} » ({}) ajoutée. Active partout au prochain changement de session.",
                        record.name, record.version
                    )),
                    error: None,
                },
                Err(error) => ExtensionIoResult {
                    catalog: None,
                    fingerprint: None,
                    notice: None,
                    error: Some(error),
                },
            })
        })?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    pub fn install_local_extension(&mut self, path: &str, ctx: &HostWakeup) -> Result<(), String> {
        if self.extensions_io_task.is_some() {
            return Err("Une opération sur les extensions est déjà en cours.".into());
        }
        let target = PathBuf::from(path.trim());
        self.extensions_busy = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        let task = super::jobs_poll::Task::spawn("sites-browser-extensions-install", ctx.clone(), move || {
            let outcome = profile().and_then(|dir| {
                let record = browser_extensions::install_local_path(&dir, &target)?;
                let catalog = browser_extensions::load_catalog(&dir)?;
                Ok((record, catalog))
            });
            Ok(match outcome {
                Ok((record, catalog)) => ExtensionIoResult {
                    catalog: Some(catalog),
                    fingerprint: None,
                    notice: Some(format!(
                        "Extension « {} » ({}) ajoutée. Active partout au prochain changement de session.",
                        record.name, record.version
                    )),
                    error: None,
                },
                Err(error) => ExtensionIoResult {
                    catalog: None,
                    fingerprint: None,
                    notice: None,
                    error: Some(error),
                },
            })
        })?;
        self.extensions_io_task = Some(task);
        Ok(())
    }

    pub fn set_extension_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let dir = profile()?;
        let catalog = browser_extensions::set_enabled(&dir, id, enabled)?;
        self.extensions_catalog = catalog;
        self.extensions_catalog_loaded = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        Ok(())
    }

    pub fn remove_extension(&mut self, id: &str) -> Result<(), String> {
        let dir = profile()?;
        let catalog = browser_extensions::remove_extension(&dir, id)?;
        self.extensions_catalog = catalog;
        self.extensions_catalog_loaded = true;
        self.extensions_last_error = None;
        self.state_push_pending = true;
        Ok(())
    }

    pub fn apply_extensions_restart(&mut self) -> Result<(), String> {
        if self.tab_actions_locked() {
            return Err("Termine la sélection ou l’import avant de redémarrer le navigateur.".into());
        }
        if self.closing_started.is_some() {
            self.pending_open = true;
            return Ok(());
        }
        if self.session.is_none() {
            return Ok(());
        }
        self.advance_session_generation();
        self.startup_retry_used = false;
        self.snapshot_restore_generation = None;
        let (states, active_idx) = page_recovery::build_page_states_from_live(
            &self.pages,
            self.active_page_id,
            &self.last_page_by_session,
        );
        let (states, active_idx) = self.filter_startup_pages_by_catalog(states, active_idx);
        self.startup_pages = states.into_iter().map(StartupPage::lazy).collect();
        self.startup_active_index = active_idx;
        if let Some(page) = self.startup_pages.get(self.startup_active_index) {
            self.requested_url = page.state.url.clone();
        }
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.controller.take();
            self.closing_started = Some(Instant::now());
            self.pending_open = true;
            self.set_status("Application des extensions · redémarrage du navigateur…");
            self.state_push_pending = true;
        }
        Ok(())
    }

    fn poll_extensions_io(&mut self, ctx: &HostWakeup) {
        self.ensure_extensions_catalog_loaded();
        if let Some(task) = self.extensions_io_task.as_mut() {
            match task.try_take() {
                Ok(Some(Ok(result))) => {
                    self.extensions_io_task = None;
                    self.extensions_busy = false;
                    if let Some(fp) = result.fingerprint {
                        self.extensions_dir_fingerprint = fp;
                    }
                    if let Some(catalog) = result.catalog {
                        self.extensions_catalog = catalog;
                        self.extensions_catalog_loaded = true;
                    }
                    if let Some(notice) = result.notice {
                        self.set_status(notice);
                    }
                    self.extensions_last_error = result.error;
                    self.state_push_pending = true;
                }
                Ok(Some(Err(error))) | Err(error) => {
                    self.extensions_io_task = None;
                    self.extensions_busy = false;
                    self.extensions_last_error = Some(error);
                    self.state_push_pending = true;
                }
                Ok(None) => return,
            }
        }
        if !self.controlled
            && self.session.is_some()
            && self
                .extensions_last_scan_at
                .is_none_or(|at| at.elapsed() >= Duration::from_secs(3))
        {
            self.extensions_last_scan_at = Some(Instant::now());
            if let Ok(dir) = profile() {
                let session_ids = self.extension_session_ids();
                let fp = browser_extensions::compute_extensions_dir_fingerprint(&dir, &session_ids);
                if fp != self.extensions_dir_fingerprint {
                    let _ = self.sync_extensions(ctx);
                } else if browser_extensions::updates::check_due(&dir) {
                    let _ = self.update_extensions(None, false, ctx);
                }
            }
        }
    }

    pub fn retry_close_transition(&mut self) -> Result<(), String> {
        let Some(started) = self.closing_started else {
            return Ok(());
        };
        if started.elapsed() <= CLOSE_TIMEOUT {
            return Ok(());
        }
        if let Some(session) = &self.session {
            session.component.send(Command::Close)?;
            self.closing_started = Some(Instant::now());
            self.set_status(
                "Nouvelle demande de fermeture envoyée au composant CEF; attente de sa sortie.",
            );
        } else {
            self.pending_open = true;
            self.closing_started = None;
        }
        Ok(())
    }

    fn advance_session_generation(&mut self) {
        self.session_generation = self.session_generation.wrapping_add(1);
        if let Some(task) = self.startup_task.as_ref() {
            task.cancel();
        }
    }

    fn queue_snapshot_restore(&mut self, url: &str) {
        self.startup_retry_used = false;
        self.advance_session_generation();
        self.requested_url = url.to_owned();
        self.startup_pages = vec![StartupPage::lazy(PageState::new(url, DEFAULT_SESSION_ID))];
        self.startup_active_index = 0;
        self.pending_open = true;
        self.restore_on_next_open = false;
        self.snapshot_restore_generation = Some(self.session_generation);
        self.pending_snapshot_io = Some(SnapshotIoRequest::Load {
            generation: self.session_generation,
        });
    }

    fn should_restore_snapshot(&self, restore_snapshot: bool) -> bool {
        restore_snapshot && self.restore_on_next_open && self.restore_tabs_enabled
    }

    pub fn request_background_start(&mut self) {
        if self.background_requested {
            return;
        }
        self.background_requested = true;
        if self.session.is_some() || self.startup_task.is_some() || self.pending_open {
            return;
        }
        self.advance_session_generation();
        self.requested_url = BROWSER_HOME_URL.to_owned();
        self.startup_pages = vec![StartupPage::lazy(PageState::new(
            BROWSER_HOME_URL,
            DEFAULT_SESSION_ID,
        ))];
        self.startup_active_index = 0;
        self.pending_open = true;
        self.restore_on_next_open = false;
        if self.restore_tabs_enabled {
            self.snapshot_restore_generation = Some(self.session_generation);
            self.pending_snapshot_io = Some(SnapshotIoRequest::Load {
                generation: self.session_generation,
            });
        }
        self.set_status("Préparation du navigateur…");
    }

    pub fn background_requested(&self) -> bool {
        self.background_requested
    }

    pub fn open(&mut self, input: &str, restore_snapshot: bool) -> Result<(), String> {
        let url = destination(input).ok_or("L’adresse doit être un site HTTP ou HTTPS valide.")?;
        self.clear_error_feedback();
        if self.closing_started.is_some() {
            if self.should_restore_snapshot(restore_snapshot) {
                self.closing_error = None;
                self.queue_snapshot_restore(&url);
                return Ok(());
            }
            self.startup_retry_used = false;
            self.advance_session_generation();
            self.closing_error = None;
            if self.startup_pages.is_empty() {
                self.startup_pages = vec![StartupPage::eager(PageState::new(
                    url.clone(),
                    DEFAULT_SESSION_ID,
                ))];
                self.startup_active_index = 0;
            } else if let Some(current) = self.startup_pages.get_mut(self.startup_active_index) {
                current.state.url = url.clone();
                current.load = true;
            }
            self.requested_url = url;
            self.pending_open = true;
            return Ok(());
        }
        if self.snapshot_restore_generation.is_some()
            || self.startup_task.is_some()
            || self.session.as_ref().is_some_and(|session| {
                session.component.process_is_alive()
                    && (session.component.window.is_none() || session.component.restore_pending())
            })
        {
            self.pending_navigation_url = Some(url.clone());
            self.requested_url = url;
            self.pending_open = true;
            self.set_status("Navigation mise en attente de la préparation du navigateur…");
            return Ok(());
        }
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.component.process_is_alive())
        {
            if self.should_restore_snapshot(restore_snapshot) {
                self.queue_snapshot_restore(&url);
                self.session
                    .as_ref()
                    .expect("the active CEF session remains until shutdown is confirmed")
                    .component
                    .send(Command::Close)?;
                self.controller.take();
                self.closing_started = Some(Instant::now());
                self.set_status("Restauration des onglets · fermeture du navigateur actuel…");
                return Ok(());
            }
            let session = self
                .session
                .as_mut()
                .expect("the active CEF session was checked above");
            let page_id = session
                .component
                .active_page_id()
                .ok_or("Aucune page active dans le navigateur.")?;
            self.requested_url = url.clone();
            return session.component.navigate(page_id, url);
        }
        if self.session.is_some() {
            self.controller.take();
            self.session.take();
        }
        if let Some(page_id) = self.active_page_id
            && self.pages.iter().any(|page| page.id == page_id)
        {
            self.reopen_cached_pages(Some(page_id))?;
            self.startup_pages[self.startup_active_index].state.url = url.clone();
            self.startup_pages[self.startup_active_index].load = true;
            self.requested_url = url;
            return Ok(());
        }
        self.startup_retry_used = false;
        self.advance_session_generation();
        self.requested_url = url.clone();
        self.startup_pages = vec![StartupPage::eager(PageState::new(url, DEFAULT_SESSION_ID))];
        self.startup_active_index = 0;
        self.pending_open = true;
        self.pending_navigation_url = None;
        self.snapshot_restore_generation = None;
        if matches!(
            self.pending_snapshot_io,
            Some(SnapshotIoRequest::Load { .. })
        ) {
            self.pending_snapshot_io = None;
        }
        if restore_snapshot && self.restore_on_next_open {
            self.restore_on_next_open = false;
            if self.restore_tabs_enabled {
                self.snapshot_restore_generation = Some(self.session_generation);
                self.pending_snapshot_io = Some(SnapshotIoRequest::Load {
                    generation: self.session_generation,
                });
            }
        }
        self.set_status("Ouverture du navigateur intégré…");
        Ok(())
    }

    fn start_session_worker(
        &mut self,
        ctx: &HostWakeup,
        frame: &dyn wry::raw_window_handle::HasWindowHandle,
        rect: Option<HostRect>,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        if self.catalog_write_blocked {
            return Err("Le catalogue des sessions est invalide ou inconnu; il est conservé et le navigateur n’ouvrira pas de session par défaut à sa place.".into());
        }
        if self.session_catalog.is_none() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return Ok(());
        }
        let status: String = if self.startup_retry_used {
            "Relance unique du navigateur Chromium…".into()
        } else {
            "Démarrage du processus Chromium…".into()
        };
        self.set_status(status);
        let parent = windows::owner_window(frame)?;
        let initial_bounds = match rect {
            Some(rect) => embed::initial_bounds(parent, rect, pixels_per_point)?,
            None => embed::initial_window_bounds(parent)?,
        };
        let request = SessionStartRequest {
            generation: self.session_generation,
            parent_window: parent as u64,
            initial_bounds,
            startup_pages: if self.startup_pages.is_empty() {
                vec![StartupPage::eager(PageState::new(
                    self.requested_url.clone(),
                    DEFAULT_SESSION_ID,
                ))]
            } else {
                self.startup_pages.clone()
            },
            active_index: self.startup_active_index,
            session_ids: self
                .session_catalog
                .as_ref()
                .map(|catalog| {
                    catalog
                        .sessions()
                        .iter()
                        .map(|session| session.id.clone())
                        .collect()
                })
                .unwrap_or_else(|| vec![DEFAULT_SESSION_ID.to_owned()]),
            controlled: self.controlled,
            appearance: self.appearance,
        };
        self.startup_task = Some(SessionStartTask::spawn(request, ctx.clone())?);
        Ok(())
    }

    fn poll_session_start(&mut self, app_active: bool, ctx: &HostWakeup) -> Result<(), String> {
        let completed = match self
            .startup_task
            .as_mut()
            .map(SessionStartTask::try_take)
            .transpose()
        {
            Ok(completed) => completed,
            Err(error) => {
                let generation = self
                    .startup_task
                    .take()
                    .map(|task| task.generation)
                    .unwrap_or_default();
                if generation == self.session_generation {
                    self.pending_open = false;
                    self.snapshot_restore_generation = None;
                    self.set_error_feedback(error);
                }
                return Ok(());
            }
        };
        let Some(Some(result)) = completed else {
            return Ok(());
        };
        let task_generation = self
            .startup_task
            .take()
            .map(|task| task.generation)
            .unwrap_or_default();
        let mut terminal_error = None;
        match result {
            Err(error) => {
                if task_generation == self.session_generation {
                    self.snapshot_restore_generation = None;
                    if self.schedule_startup_retry() {
                        self.set_error_feedback(format!(
                            "Échec du démarrage Chromium · nouvelle tentative après libération du profil : {error}"
                        ));
                    } else {
                        self.pending_open = false;
                        self.set_error_feedback(error.clone());
                        terminal_error = Some(error);
                    }
                }
            }
            Ok(result) => {
                let result_error = result.error;
                let current = session_start_is_current(
                    result.generation,
                    task_generation,
                    self.session_generation,
                    app_active,
                    self.session.is_some(),
                );
                if let Some(session) = result.session {
                    if current {
                        if let Some(error) = result_error {
                            let _ = session.component.send(Command::Close);
                            self.controller.take();
                            self.closing_started = Some(Instant::now());
                            if self.schedule_startup_retry() {
                                self.closing_error = None;
                                self.set_error_feedback(format!(
                                    "Échec du démarrage Chromium · fermeture confirmée avant relance : {error}"
                                ));
                            } else {
                                self.pending_open = false;
                                self.closing_error = Some(error.clone());
                                self.set_error_feedback(error.clone());
                                terminal_error = Some(error);
                            }
                            self.session = Some(session);
                        } else {
                            let mut session = session;
                            self.loaded_extension_ids = session.loaded_extension_ids.clone();
                            if let Some(catalog) = session.extensions_catalog.take() {
                                self.extensions_catalog = catalog;
                                self.extensions_catalog_loaded = true;
                            }
                            self.extensions_last_scan_at = Some(Instant::now());
                            self.state_push_pending = true;
                            let status: String = if self.controlled {
                                "Ouverture du navigateur intégré…"
                            } else {
                                "Ouverture du navigateur manuel…"
                            }
                            .into();
                            self.set_status(status);
                            self.pending_open = false;
                            self.session = Some(session);
                        }
                    } else {
                        let _ = session.component.send(Command::Close);
                        self.session = Some(session);
                        self.closing_started = Some(Instant::now());
                        self.pending_open = true;
                        self.closing_error = None;
                        if let Some(error) = result_error {
                            self.set_error_feedback(format!(
                                "Démarrage CEF périmé en fermeture après une erreur · attente de sortie avant reprise : {error}"
                            ));
                        } else {
                            self.set_status(
                                "Démarrage CEF périmé · fermeture confirmée avant reprise.",
                            );
                        }
                    }
                } else if task_generation == self.session_generation {
                    if let Some(error) = result_error {
                        if self.schedule_startup_retry() {
                            self.set_error_feedback(format!(
                                "Échec du démarrage Chromium · nouvelle tentative après libération du profil : {error}"
                            ));
                        } else {
                            self.pending_open = false;
                            self.set_error_feedback(error.clone());
                            terminal_error = Some(error);
                        }
                    } else {
                        self.set_status(
                            "Démarrage du navigateur annulé; la demande reste en attente.",
                        );
                    }
                }
            }
        }
        ctx.request_repaint();
        terminal_error.map_or(Ok(()), Err)
    }

    fn poll_session_worker_events(&mut self) {
        let mut status = None;
        if let Some(session) = self.session.as_mut() {
            let events = session.worker_events.try_iter().take(8).collect::<Vec<_>>();
            for event in events {
                match event {
                    SessionWorkerEvent::RecordWritten { sequence, result } => {
                        if session.record_in_flight != Some(sequence) {
                            continue;
                        }
                        session.record_in_flight = None;
                        match result {
                            Ok(()) => session.record_retry_at = None,
                            Err(error) => {
                                if sequence == session.record_sequence {
                                    session.pending_record =
                                        session.record.clone().map(|record| (sequence, record));
                                    session.record_retry_at =
                                        Some(Instant::now() + Duration::from_secs(2));
                                    status = Some(error);
                                }
                            }
                        }
                    }
                    SessionWorkerEvent::Error(error) => status = Some(error),
                    SessionWorkerEvent::Exited => {}
                }
            }
        }
        if let Some(status) = status {
            self.set_error_feedback(status);
        }
    }

    fn flush_session_record(&mut self) {
        let mut status: Option<String> = None;
        if let Some(session) = self.session.as_mut() {
            if session.record_in_flight.is_some()
                || session
                    .record_flush_at
                    .is_some_and(|flush_at| Instant::now() < flush_at)
                || session
                    .record_retry_at
                    .is_some_and(|retry_at| Instant::now() < retry_at)
            {
                return;
            }
            let Some((sequence, record)) = session.pending_record.clone() else {
                return;
            };
            match session
                .worker_sender
                .try_send(SessionWorkerCommand::WriteRecord { sequence, record })
            {
                Ok(()) => {
                    session.pending_record = None;
                    session.record_in_flight = Some(sequence);
                    session.record_flush_at = None;
                }
                Err(TrySendError::Full(SessionWorkerCommand::WriteRecord { sequence, record })) => {
                    session.pending_record = Some((sequence, record));
                }
                Err(TrySendError::Disconnected(_)) => {
                    status = Some(
                        "Le superviseur CEF n’accepte plus les mises à jour de session.".into(),
                    );
                }
            }
        }
        if let Some(status) = status {
            self.set_error_feedback(status);
        }
    }

    pub fn set_local_tools_menu_mouse_capture(&self, capture: bool) {
        if let Some(session) = self.session.as_ref() {
            session
                .component
                .set_local_tools_menu_mouse_capture(capture);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sync(
        &mut self,
        ctx: &HostWakeup,
        frame: &dyn wry::raw_window_handle::HasWindowHandle,
        pixels_per_point: f32,
        app_active: bool,
        workspace_active: bool,
        viewport_visible: bool,
        rect: Option<HostRect>,
        local_tools_menu_open: bool,
        popup_rect: Option<HostRect>,
        trigger_rect: Option<HostRect>,
    ) -> Result<(), String> {
        let presentation = lifecycle::Presentation::new(workspace_active, viewport_visible);
        self.presentation = presentation;
        self.poll_catalog_io(ctx);
        self.poll_extensions_io(ctx);
        if self.session_catalog.is_some() {
            self.poll_snapshot_io(ctx);
        }
        let startup_result = self.poll_session_start(app_active, ctx);
        if let Err(error) = &startup_result {
            self.set_error_feedback(error.clone());
            if let Some(task) = self.startup_task.as_ref() {
                task.cancel();
            }
        }
        let result = self.sync_session(
            ctx,
            frame,
            pixels_per_point,
            app_active,
            presentation.viewport_visible,
            rect,
            local_tools_menu_open,
            popup_rect,
            trigger_rect,
        );
        if let Err(error) = result {
            self.set_error_feedback(error.clone());
            let startup_failure = self
                .session
                .as_ref()
                .is_some_and(|session| !session.view_created);
            self.controller.take();
            if let Some(session) = self.session.as_ref() {
                let _ = session.component.send(Command::Close);
                self.closing_started.get_or_insert_with(Instant::now);
            } else {
                if let Some(task) = self.startup_task.as_ref() {
                    task.cancel();
                }
                self.pending_open = false;
                self.closing_started = None;
            }
            self.resume_picker_after_mode_switch = false;
            if startup_failure && self.schedule_startup_retry() {
                ctx.request_repaint();
                return Ok(());
            }
            if startup_failure {
                self.pending_open = false;
            }
            // Preserve the failure through confirmed shutdown. Otherwise the
            // closing status clears it and the manual retry becomes unavailable.
            self.closing_error = Some(error.clone());
            return Err(error);
        }
        startup_result?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_session(
        &mut self,
        ctx: &HostWakeup,
        frame: &dyn wry::raw_window_handle::HasWindowHandle,
        pixels_per_point: f32,
        app_active: bool,
        visible: bool,
        rect: Option<HostRect>,
        local_tools_menu_open: bool,
        popup_rect: Option<HostRect>,
        trigger_rect: Option<HostRect>,
    ) -> Result<(), String> {
        self.poll_session_worker_events();
        self.flush_session_record();
        if let Some(started) = self.closing_started {
            // Continue freeing the bounded transport queue during shutdown; otherwise
            // a producer blocked on events could not consume the queued Close command.
            if let Some(session) = self.session.as_mut() {
                session.component.discard_pending_events();
            }
            let alive = self
                .session
                .as_ref()
                .is_some_and(|session| session.component.process_is_alive());
            if !alive {
                // Release the profile lock only after the CEF host process has exited.
                // A transport reset during this requested close is expected; do not
                // poll its socket or discard the pending mode/URL/selection intent.
                let closing_error = self.closing_error.take();
                self.session.take();
                self.closing_started = None;
                if let Some(error) = closing_error.as_ref() {
                    self.set_error_feedback(error.clone());
                } else {
                    let status: String = if self.pending_open {
                        "Fermeture CEF confirmée · reprise du profil et de la page demandée.".into()
                    } else {
                        "Fermeture CEF confirmée.".into()
                    };
                    self.set_status(status);
                }
                if !self.pending_open
                    && let Some(error) = closing_error
                {
                    return Err(error);
                }
            } else {
                if started.elapsed() > CLOSE_TIMEOUT {
                    self.set_error_feedback("Le composant CEF n’a pas confirmé sa fermeture après 30 secondes. Réessaie la fermeture ou attends; aucun processus ne sera arrêté de force.");
                }
                ctx.request_repaint_after(Duration::from_millis(150));
                return Ok(());
            }
        }
        if self.pending_open
            && app_active
            && self.session.is_none()
            && self.startup_task.is_none()
            && self.snapshot_restore_generation.is_none()
        {
            self.start_session_worker(ctx, frame, rect, pixels_per_point)?;
        }
        if self
            .session
            .as_ref()
            .is_some_and(|session| !session.component.process_is_alive())
        {
            if self.closing_started.is_some() {
                ctx.request_repaint();
                return Ok(());
            }
            let startup_failure = self
                .session
                .as_ref()
                .is_some_and(|session| !session.view_created);
            let ipc_connected = self
                .session
                .as_ref()
                .is_some_and(|session| session.component.ipc_connected());
            self.controller.take();
            self.session.take();
            // Keep the visible page URLs and profiles as recovery intent. CEF IDs
            // are replaced by the next startup; clicks reopen the cached URLs.
            self.controller_page_binding = None;
            self.pending_open = false;
            let error = if startup_failure {
                if ipc_connected {
                    "Le composant Chromium s’est fermé après la connexion IPC, avant la création de sa vue. Clique sur Réessayer dans le bandeau d’erreur pour relancer le navigateur.".to_owned()
                } else {
                    "Le composant Chromium s’est fermé avant la connexion IPC et la création de sa vue. Clique sur Réessayer dans le bandeau d’erreur pour relancer le navigateur.".to_owned()
                }
            } else {
                "Le navigateur s’est fermé. Clique sur Réessayer dans le bandeau d’erreur pour retrouver son profil.".to_owned()
            };
            if startup_failure && self.schedule_startup_retry() {
                ctx.request_repaint();
                return Ok(());
            }
            self.closing_error = None;
            return Err(error);
        }
        let (
            was_restore_pending,
            page_state,
            active_page_id,
            restore_pending,
            window,
            first_view_created,
            presentation_error,
        ) = {
            let Some(session) = self.session.as_mut() else {
                return Ok(());
            };
            let was_restore_pending = session.component.restore_pending();
            session.component.poll()?;
            let presentation_error = session
                .component
                .take_pending_presentation_error_notification();
            let window = session.component.window;
            let first_view_created = window.is_some() && !session.view_created;
            session.view_created |= window.is_some();
            (
                was_restore_pending,
                session.component.pages().to_vec(),
                session.component.active_page_id(),
                session.component.restore_pending(),
                window,
                first_view_created,
                presentation_error,
            )
        };
        if let Some(session) = self.session.as_mut() {
            self.favicons = Arc::clone(session.component.favicons());
            self.shell_shortcuts
                .append(&mut session.component.take_shell_shortcuts());
            if let Some(notice) = session.component.take_notice() {
                self.set_error_feedback(notice);
            }
        }
        let now = Instant::now();
        let page_ids = page_state.iter().map(|page| page.id).collect::<Vec<_>>();
        let live_page_ids = page_ids.iter().copied().collect::<std::collections::HashSet<_>>();
        self.tab_suspender
            .last_active_at
            .retain(|page_id, _| live_page_ids.contains(page_id));
        self.tab_suspender
            .discarded
            .retain(|page_id| live_page_ids.contains(page_id));
        for page in &page_state {
            if page.discarded {
                self.tab_suspender.mark_discarded(page.id);
            } else if active_page_id == Some(page.id) {
                self.tab_suspender.mark_active(page.id, now);
            }
        }
        let protect_all = self.tab_actions_locked() || self.native_downloads.busy();
        let protected_ids = page_state
            .iter()
            .filter_map(|page| (protect_all || page.detached).then_some(page.id))
            .collect::<Vec<_>>();
        let discard_pages = self.tab_suspender.select_pages_to_discard(
            now,
            active_page_id,
            &page_ids,
            protected_ids.as_slice(),
        );
        if !discard_pages.is_empty()
            && let Some(session) = self.session.as_mut()
        {
            for page_id in discard_pages {
                if let Err(error) = session.component.discard_page(page_id) {
                    self.tab_suspender.cancel_discard(page_id);
                    return Err(error);
                }
            }
        }
        if let Some(error) = presentation_error {
            self.set_error_feedback(format!("La surface CEF reste masquée : {error}"));
        }
        if first_view_created {
            self.startup_retry_used = false;
        }
        self.state_push_pending |=
            self.pages != page_state || self.active_page_id != active_page_id;
        self.pages = page_state;
        self.active_page_id = active_page_id;
        self.last_page_by_session
            .retain(|_, page_id| self.pages.iter().any(|page| page.id == *page_id));
        if let Some(active) = self
            .active_page_id
            .and_then(|id| self.pages.iter().find(|page| page.id == id))
        {
            if self.pending_activate_session_id.as_deref() == Some(active.session_id.as_str()) {
                self.pending_activate_session_id = None;
                self.state_push_pending = true;
            }
            self.last_page_by_session
                .insert(active.session_id.clone(), active.id);
        }
        let active_binding = self.active_page_id.and_then(|id| {
            self.pages
                .iter()
                .find(|page| page.id == id)
                .and_then(|page| page.target_id.clone().map(|target| (page.id, target)))
        });
        if self.controller_page_binding != active_binding {
            self.controller_page_binding = active_binding.clone();
            let previous = self.controller.take();
            drop(previous);
        }
        if was_restore_pending && !restore_pending {
            let status: String = if self.controlled {
                "Navigateur intégré · sélection et import des médias disponibles."
            } else {
                "Navigateur intégré · ouvre Flow, puis clique sur Sélectionner les médias."
            }
            .into();
            self.set_status(status);
        }
        if window.is_some() && !restore_pending {
            for (idx, startup) in self.startup_pages.iter().enumerate() {
                if startup.state.last_in_session
                    && let Some(live_page) = self.pages.get(idx)
                    && live_page.session_id == startup.state.session_id
                {
                    self.last_page_by_session
                        .entry(live_page.session_id.clone())
                        .or_insert(live_page.id);
                }
            }
            self.startup_pages.clear();
            self.startup_active_index = 0;
        }
        if !restore_pending
            && let Some(url) = self.pending_navigation_url.clone()
            && let Some(page_id) = active_page_id
            && let Some(session) = self.session.as_mut() {
            session.component.navigate(page_id, url.clone())?;
            self.requested_url = url;
            self.pending_navigation_url = None;
            self.pending_open = false;
            self.set_status("Navigation ouverte dans la session CEF préparée.");
        }
        self.persist_pages(false)?;
        let current_project_context = self.has_current_project_context();
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        if !session.view_created && self.closing_started.is_none() {
            let status: String = if session.component.ipc_connected() {
                "Canal IPC connecté · création de la vue Chromium…"
            } else {
                "Processus Chromium lancé · attente de la connexion IPC…"
            }
            .into();
            self.status = status;
            self.error_feedback = None;
        }
        let Some(mut record) = session.record.clone() else {
            return Err("Métadonnées initiales de la session CEF absentes hors fermeture.".into());
        };
        let current_window = session.component.window.map(|window| window as u64);
        if record.window != current_window {
            record.window = current_window;
            session.queue_record(record.clone());
            if current_window.is_some() && self.closing_started.is_none() {
                let status: String = if restore_pending {
                    "Restauration des onglets du Navigateur…"
                } else if self.controlled {
                    "Navigateur intégré · sélection et import des médias disponibles."
                } else {
                    "Navigateur intégré · ouvre Flow, puis clique sur Sélectionner les médias."
                }
                .into();
                self.status = status;
                self.error_feedback = None;
            }
        }
        if self.controlled
            && self.controller.is_none()
            && current_window.is_some()
            && !restore_pending
            && let Some((_, target_id)) = active_binding.as_ref()
        {
            let mut controller = controller::Controller::start(profile()?, target_id.clone());
            let explicit_destination = current_project_context
                && self.pending_download_destination.as_deref()
                    == self
                        .project
                        .as_ref()
                        .map(|project| project.project_id.as_str());
            if explicit_destination {
                controller.send(controller::Command::ProjectDestination(
                    self.project.clone().ok_or("Projet actif indisponible.")?,
                ))?;
                self.pending_download_destination = None;
            } else {
                controller.send(controller::Command::Project(self.project.clone()))?;
            }
            self.controller = Some(controller);
        }
        if !session.view_created
            && session.started_at.elapsed() > STARTUP_TIMEOUT
            && self.closing_started.is_none()
        {
            return Err(if session.component.ipc_connected() {
                "Le canal IPC CEF est connecté, mais le composant Chromium n’a pas créé sa vue dans le délai prévu.".into()
            } else {
                "Le composant Chromium n’a pas établi le canal IPC avec le logiciel dans le délai prévu.".into()
            });
        }
        if session.component.page.contains("accounts.google.com/")
            && session.component.page.contains("/signin/rejected")
        {
            let error =
                "Google refuse la connexion dans ce navigateur. Cette connexion n’est pas validée."
                    .to_owned();
            self.status = error.clone();
            self.error_feedback = Some(error);
        }
        session.component.sync(
            visible,
            rect,
            pixels_per_point,
            local_tools_menu_open,
            popup_rect,
            trigger_rect,
        )?;
        let requested_bounds = Some(session.component.requested_bounds());
        if record.requested_bounds != requested_bounds {
            record.requested_bounds = requested_bounds;
            session.queue_record(record);
        }
        self.flush_session_record();
        if self.suspend_for_human_verification()? {
            ctx.request_repaint_after(Duration::from_millis(150));
            return Ok(());
        }
        if self.resume_picker_after_mode_switch && self.controls_ready() {
            match self
                .controller
                .as_mut()
                .map(|controller| controller.send(controller::Command::Picker(true)))
            {
                Some(Ok(())) => self.resume_picker_after_mode_switch = false,
                Some(Err(error)) => {
                    self.set_error_feedback(error);
                    self.resume_picker_after_mode_switch = false;
                }
                None => {}
            }
        }
        let download_events = self
            .session
            .as_mut()
            .map(|session| session.component.take_surface_events())
            .unwrap_or_default();
        if !download_events.is_empty() {
            let history = self
                .project_context_history
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            self.native_downloads
                .handle_events(download_events, &history);
            self.apply_native_download_effects();
            self.native_downloads.poll(ctx);
            self.apply_native_download_effects();
        }
        ctx.request_repaint_after(Duration::from_millis(150));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_SESSION_ID, FlowBrowser, PageState, ProjectPollResult, SnapshotIoRequest,
        SnapshotIoResult, StartupPage, destination, media_import, project_poll_matches_request,
        session_start_is_current,
    };

    fn failed_five_page_startup() -> FlowBrowser {
        let mut browser = FlowBrowser {
            startup_pages: vec![
                StartupPage::lazy(PageState::new("https://example.org/one", DEFAULT_SESSION_ID)),
                StartupPage::lazy(PageState::new("https://example.org/two", "work")),
                StartupPage::lazy(PageState::new("https://example.org/three", DEFAULT_SESSION_ID)),
                StartupPage::lazy(PageState::new("https://example.org/four", "research")),
                StartupPage::lazy(PageState::new("https://example.org/five", "work")),
            ],
            startup_active_index: 3,
            requested_url: "https://example.org/four".to_owned(),
            restore_on_next_open: false,
            ..FlowBrowser::default()
        };
        assert!(browser.schedule_startup_retry());
        browser.pending_open = false;
        browser.set_error_feedback("Chromium startup failed again");
        browser
    }

    #[test]
    fn flow_project_results_are_scoped_to_project_and_generation() {
        let result = ProjectPollResult {
            project_id: "project-a".to_owned(),
            generation: 3,
            context: Err("fixture result".to_owned()),
        };

        assert!(project_poll_matches_request(&result, "project-a", 3));
        assert!(!project_poll_matches_request(&result, "project-a", 4));
        assert!(!project_poll_matches_request(&result, "project-b", 3));
    }

    #[test]
    fn chromium_startup_retry_is_limited_to_one_attempt() {
        let mut browser = FlowBrowser::default();

        assert!(browser.schedule_startup_retry());
        assert!(browser.pending_open);
        assert!(browser.startup_retry_used);
        assert!(!browser.schedule_startup_retry());
    }

    #[test]
    fn manual_browser_retry_is_only_offered_after_automatic_startup_retry_fails() {
        let mut browser = FlowBrowser::default();
        browser.set_error_feedback("Flow operation failed");
        assert!(!browser.can_retry_open());

        assert!(browser.schedule_startup_retry());
        browser.pending_open = false;
        browser.set_error_feedback("Chromium startup failed again");
        assert!(browser.can_retry_open());

        browser.pending_open = true;
        assert!(!browser.can_retry_open());
    }

    #[test]
    fn manual_retry_preserves_five_pending_tabs_and_the_active_index_after_startup_failure() {
        let mut browser = failed_five_page_startup();
        let original_generation = browser.session_generation;

        assert!(browser.can_retry_open());
        assert!(browser.retry_pending_startup());

        assert_eq!(browser.startup_pages.len(), 5);
        assert_eq!(browser.startup_active_index, 3);
        assert_eq!(
            browser
                .startup_pages
                .iter()
                .map(|page| (page.state.url.as_str(), page.state.session_id.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("https://example.org/one", DEFAULT_SESSION_ID),
                ("https://example.org/two", "work"),
                ("https://example.org/three", DEFAULT_SESSION_ID),
                ("https://example.org/four", "research"),
                ("https://example.org/five", "work"),
            ]
        );
        assert_eq!(browser.requested_url, "https://example.org/four");
        assert!(browser.pending_open);
        assert!(!browser.startup_retry_used);
        assert_ne!(browser.session_generation, original_generation);
    }

    #[test]
    fn a_new_url_after_failed_startup_starts_a_new_single_page_plan() {
        let mut browser = failed_five_page_startup();

        browser.open("https://example.org/new", false).unwrap();

        assert_eq!(browser.startup_pages.len(), 1);
        assert_eq!(browser.startup_active_index, 0);
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/new");
        assert_eq!(browser.startup_pages[0].state.session_id, DEFAULT_SESSION_ID);
        assert_eq!(browser.requested_url, "https://example.org/new");
        assert!(browser.pending_open);
    }

    #[test]
    fn flow_import_requires_a_verified_context_for_the_active_project() {
        let mut browser = FlowBrowser {
            active_project_id: "project-a".to_owned(),
            project: Some(media_import::Project {
                project_id: "project-a".to_owned(),
                title: "Project A".to_owned(),
                revision: Some(4),
                draft_id: Some("draft-a".to_owned()),
            }),
            target_project: Some(media_import::ProjectTarget {
                project_id: "project-a".to_owned(),
                title: "Project A".to_owned(),
                import_block_reason: None,
            }),
            ..FlowBrowser::default()
        };
        assert!(browser.has_current_project_context());

        browser.project_poll_error = Some("registry unavailable".to_owned());
        assert!(!browser.has_current_project_context());
        browser.project_poll_error = None;

        browser.active_project_id = "project-b".to_owned();
        assert!(!browser.has_current_project_context());
        browser.active_project_id = "project-a".to_owned();

        browser.target_project.as_mut().unwrap().import_block_reason =
            Some("business data missing".to_owned());
        assert!(!browser.has_current_project_context());
    }

    #[test]
    fn session_start_is_adopted_only_for_the_current_visible_request() {
        assert!(session_start_is_current(4, 4, 4, true, false));
        assert!(!session_start_is_current(3, 3, 4, true, false));
        assert!(!session_start_is_current(4, 4, 4, false, false));
        assert!(!session_start_is_current(4, 4, 4, true, true));
        assert!(!session_start_is_current(5, 4, 4, true, false));
    }

    #[test]
    fn explicit_navigation_during_background_restore_waits_without_restart() {
        let mut browser = FlowBrowser::default();
        browser.request_background_start();
        let generation = browser.session_generation;
        assert!(browser.background_requested());
        assert!(browser.pending_open);
        assert!(matches!(
            browser.pending_snapshot_io,
            Some(SnapshotIoRequest::Load { generation: load_generation })
                if load_generation == generation
        ));

        browser.open("https://example.org/target", false).unwrap();

        assert_eq!(browser.session_generation, generation);
        assert_eq!(browser.snapshot_restore_generation, Some(generation));
        assert_eq!(
            browser.pending_navigation_url.as_deref(),
            Some("https://example.org/target")
        );
        assert_eq!(browser.startup_pages[0].state.url, super::BROWSER_HOME_URL);
        assert!(browser.pending_open);
    }

    #[test]
    fn failed_snapshot_load_preserves_the_file_and_unblocks_requested_url() {
        let mut browser = FlowBrowser {
            session_generation: 7,
            snapshot_restore_generation: Some(7),
            restore_on_next_open: false,
            pending_open: true,
            ..FlowBrowser::default()
        };
        browser.apply_snapshot_io_result(SnapshotIoResult {
            request: SnapshotIoRequest::Load { generation: 7 },
            result: Err("permission denied".into()),
        });

        assert_eq!(browser.snapshot_restore_generation, None);
        assert!(browser.pending_open);
        assert!(browser.restore_on_next_open);
        assert!(browser.status.contains("sauvegarde est conservée"));
    }

    #[test]
    fn explicit_url_does_not_override_or_consume_pending_snapshot_restore() {
        let mut browser = FlowBrowser::default();

        browser.open("https://example.org/watch", false).unwrap();

        assert_eq!(
            browser
                .startup_pages
                .iter()
                .map(|page| page.state.url.as_str())
                .collect::<Vec<_>>(),
            ["https://example.org/watch"]
        );
        assert_eq!(browser.snapshot_restore_generation, None);
        assert!(browser.restore_on_next_open);
    }

    #[test]
    fn disabling_restore_before_catalog_load_does_not_queue_snapshot_deletion() {
        let mut browser = FlowBrowser::default();
        assert!(browser.set_restore_tabs_enabled(false).is_err());
        assert!(browser.restore_tabs_enabled());
        assert!(browser.pending_snapshot_io.is_none());
    }

    #[test]
    fn blank_open_can_request_saved_tab_restoration() {
        let mut browser = FlowBrowser::default();

        browser.open("chrome://bookmarks/", true).unwrap();

        assert_eq!(
            browser.snapshot_restore_generation,
            Some(browser.session_generation)
        );
        assert!(!browser.restore_on_next_open);
    }

    #[test]
    fn active_browser_restore_restarts_after_reading_the_saved_tabs() {
        let mut browser = FlowBrowser::default();

        assert!(browser.should_restore_snapshot(true));
        browser.queue_snapshot_restore("https://www.google.com/");

        assert!(browser.pending_open);
        assert_eq!(browser.startup_pages.len(), 1);
        assert_eq!(browser.startup_pages[0].state.url, "https://www.google.com/");
        assert_eq!(
            browser.snapshot_restore_generation,
            Some(browser.session_generation)
        );
        assert!(matches!(
            browser.pending_snapshot_io,
            Some(SnapshotIoRequest::Load { generation }) if generation == browser.session_generation
        ));
        assert!(!browser.restore_on_next_open);
    }

    #[test]
    fn mode_change_during_startup_preserves_restored_tabs_until_cef_reports_pages() {
        let mut browser = FlowBrowser {
            pending_open: true,
            requested_url: "https://example.org/active".to_owned(),
            startup_pages: vec![
                StartupPage::lazy(PageState::new("https://example.org/first", DEFAULT_SESSION_ID)),
                StartupPage::lazy(PageState::new("https://example.org/second", DEFAULT_SESSION_ID)),
                StartupPage::lazy(PageState::new("https://example.org/active", "work")),
            ],
            startup_active_index: 2,
            ..FlowBrowser::default()
        };

        browser.switch_mode(true).unwrap();

        assert!(browser.controlled);
        assert!(browser.pending_open);
        assert_eq!(browser.startup_active_index, 2);
        assert_eq!(browser.startup_pages.len(), 3);
        assert_eq!(browser.startup_pages[2].state.url, "https://example.org/active");
        assert_eq!(browser.startup_pages[2].state.session_id, "work");
    }

    #[test]
    fn persist_pages_filters_oversized_or_excess_pages_without_clearing_saved_snapshot() {
        let mut browser = FlowBrowser {
            restore_tabs_enabled: true,
            restore_on_next_open: false,
            saved_tabs_known: true,
            active_page_id: Some(1),
            pages: vec![
                super::PageInfo {
                    id: 1,
                    title: "Valide".into(),
                    url: "https://example.org/ok".into(),
                    session_id: DEFAULT_SESSION_ID.into(),
                    ..super::PageInfo::default()
                },
                super::PageInfo {
                    id: 2,
                    title: "Trop longue".into(),
                    url: format!("https://example.org/{}", "a".repeat(super::browser_tabs::MAX_PAGE_URL_BYTES + 10)),
                    session_id: DEFAULT_SESSION_ID.into(),
                    ..super::PageInfo::default()
                },
            ],
            ..FlowBrowser::default()
        };
        browser.persist_pages(false).unwrap();
        assert!(matches!(
            browser.pending_snapshot_io,
            Some(SnapshotIoRequest::Save { ref snapshot, .. })
                if snapshot.pages.len() == 1 && snapshot.pages[0].url == "https://example.org/ok"
        ));
    }

    #[test]
    fn persist_pages_throttles_title_only_saves_to_30_seconds() {
        let initial_snap = super::Snapshot::new(
            vec![PageState {
                url: "https://example.org/live".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                title: "Initial".into(),
                last_in_session: true,
            }],
            0,
        )
        .unwrap();
        let mut browser = FlowBrowser {
            restore_tabs_enabled: true,
            restore_on_next_open: false,
            saved_tabs_known: true,
            last_saved_snapshot: Some(initial_snap),
            last_title_snapshot_save_at: Some(std::time::Instant::now()),
            active_page_id: Some(1),
            pages: vec![super::PageInfo {
                id: 1,
                title: "Updated (1)".into(),
                url: "https://example.org/live".into(),
                session_id: DEFAULT_SESSION_ID.into(),
                ..super::PageInfo::default()
            }],
            ..FlowBrowser::default()
        };
        browser.persist_pages(false).unwrap();
        assert!(browser.pending_snapshot_io.is_none());

        browser.last_title_snapshot_save_at =
            Some(std::time::Instant::now() - std::time::Duration::from_secs(31));
        browser.persist_pages(false).unwrap();
        assert!(matches!(
            browser.pending_snapshot_io,
            Some(SnapshotIoRequest::Save { .. })
        ));
    }

    #[test]
    fn snapshot_load_prunes_orphan_session_pages_while_keeping_valid_sessions() {
        let orphan_session = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa11";
        let snapshot = super::Snapshot::new(
            vec![
                PageState::new("https://example.org/orphan", orphan_session),
                PageState {
                    url: "https://example.org/kept".into(),
                    session_id: DEFAULT_SESSION_ID.into(),
                    title: "Kept".into(),
                    last_in_session: true,
                },
            ],
            1,
        )
        .unwrap();
        let mut browser = FlowBrowser {
            session_catalog: Some(super::browser_sessions::Catalog::default()),
            session_generation: 3,
            snapshot_restore_generation: Some(3),
            ..FlowBrowser::default()
        };
        browser.apply_snapshot_io_result(SnapshotIoResult {
            request: SnapshotIoRequest::Load { generation: 3 },
            result: Ok(Some(snapshot)),
        });
        assert!(!browser.snapshot_write_blocked);
        assert_eq!(browser.startup_pages.len(), 1);
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/kept");
        assert_eq!(browser.startup_pages[0].state.title, "Kept");
        assert_eq!(browser.startup_active_index, 0);
        assert!(!browser.startup_pages[0].load);
    }

    #[test]
    fn active_session_id_falls_back_to_startup_active_page_session() {
        let browser = FlowBrowser {
            startup_pages: vec![
                StartupPage::lazy(PageState::new("https://example.org/0", DEFAULT_SESSION_ID)),
                StartupPage::lazy(PageState::new("https://example.org/1", "session-a")),
            ],
            startup_active_index: 1,
            ..FlowBrowser::default()
        };
        assert_eq!(browser.active_session_id(), Some("session-a"));
    }

    #[test]
    fn mode_switch_and_extension_restart_preserve_titles_and_restore_lazily() {
        let mut browser = FlowBrowser {
            pages: vec![
                super::PageInfo {
                    id: 1,
                    title: "Tab Zero".into(),
                    url: "https://example.org/0".into(),
                    session_id: DEFAULT_SESSION_ID.into(),
                    ..super::PageInfo::default()
                },
                super::PageInfo {
                    id: 2,
                    title: "Tab One".into(),
                    url: "https://example.org/1".into(),
                    session_id: DEFAULT_SESSION_ID.into(),
                    ..super::PageInfo::default()
                },
            ],
            active_page_id: Some(2),
            ..FlowBrowser::default()
        };
        browser.switch_mode(true).unwrap();
        assert_eq!(browser.startup_pages.len(), 2);
        assert_eq!(browser.startup_active_index, 1);
        assert_eq!(browser.startup_pages[0].state.title, "Tab Zero");
        assert_eq!(browser.startup_pages[1].state.title, "Tab One");
        assert!(browser.startup_pages.iter().all(|p| !p.load));
    }

    #[test]
    fn switch_mode_drops_pages_from_deleted_sessions() {
        let deleted_session = "e77b1d4e-e305-4cae-8ec4-0d76ba24aa99";
        let mut browser = FlowBrowser {
            session_catalog: Some(super::browser_sessions::Catalog::default()),
            pages: vec![
                super::PageInfo {
                    id: 1,
                    title: "Default Tab".into(),
                    url: "https://example.org/default".into(),
                    session_id: DEFAULT_SESSION_ID.into(),
                    ..super::PageInfo::default()
                },
                super::PageInfo {
                    id: 2,
                    title: "Deleted Session Tab".into(),
                    url: "https://example.org/deleted".into(),
                    session_id: deleted_session.into(),
                    ..super::PageInfo::default()
                },
            ],
            active_page_id: Some(2),
            ..FlowBrowser::default()
        };
        browser.switch_mode(true).unwrap();
        assert_eq!(browser.startup_pages.len(), 1);
        assert_eq!(browser.startup_pages[0].state.session_id, DEFAULT_SESSION_ID);
        assert_eq!(browser.startup_pages[0].state.url, "https://example.org/default");
        assert_eq!(browser.startup_active_index, 0);
    }

    #[test]
    fn mode_change_during_snapshot_load_requeues_restore_for_new_generation() {
        let mut browser = FlowBrowser::default();
        browser.pending_open = true;
        browser.snapshot_restore_generation = Some(browser.session_generation);
        browser.pending_snapshot_io = Some(SnapshotIoRequest::Load {
            generation: browser.session_generation,
        });

        browser.switch_mode(true).unwrap();

        assert!(browser.controlled);
        assert!(browser.pending_open);
        assert_eq!(
            browser.snapshot_restore_generation,
            Some(browser.session_generation)
        );
        assert!(matches!(
            browser.pending_snapshot_io,
            Some(SnapshotIoRequest::Load { generation }) if generation == browser.session_generation
        ));
    }

    #[test]
    fn an_empty_browser_destination_opens_the_native_bookmark_manager() {
        assert_eq!(destination(""), Some("chrome://bookmarks/".to_owned()));
        assert_eq!(
            destination("chrome://bookmarks"),
            Some("chrome://bookmarks/".to_owned())
        );
        assert_eq!(
            destination("chrome://bookmarks/"),
            Some("chrome://bookmarks/".to_owned())
        );
    }

    #[test]
    fn unrelated_browser_internal_pages_remain_blocked() {
        assert_eq!(destination("chrome://settings/"), None);
        assert_eq!(
            destination("https://example.org/path"),
            Some("https://example.org/path".to_owned())
        );
    }
}

#[cfg(test)]
mod session_record_schema_tests {
    use super::parse_record;
    use serde_json::json;

    fn base_record(schema_version: u32) -> serde_json::Value {
        json!({
            "schema_version": schema_version,
            "executable": "track-content-browser.exe",
            "process_id": 47364,
            "process_created_at": 42,
            "window": 11477966,
            "parent_window": 14418512,
            "controlled": true
        })
    }

    #[test]
    fn legacy_schema_3_and_4_records_remain_readable_without_parent_identity() {
        for version in [3, 4] {
            let encoded = base_record(version).to_string();
            let record = parse_record(encoded.as_bytes()).unwrap();
            assert_eq!(record.schema_version, version);
            assert_eq!(record.parent_process_id, 0);
            assert_eq!(record.parent_process_created_at, 0);
        }
    }

    #[test]
    fn schema_5_requires_and_reads_the_parent_process_identity() {
        let mut value = base_record(5);
        value["parent_process_id"] = json!(27608);
        value["parent_process_created_at"] = json!(7);

        let record = parse_record(value.to_string().as_bytes()).unwrap();

        assert_eq!(record.parent_process_id, 27608);
        assert_eq!(record.parent_process_created_at, 7);

        value["parent_process_created_at"] = json!(0);
        assert!(parse_record(value.to_string().as_bytes()).is_err());
    }
}
