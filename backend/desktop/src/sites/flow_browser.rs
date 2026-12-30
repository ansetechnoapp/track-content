//! Sites and local CEF surfaces use isolated profiles of the sandboxed CEF Chrome component.
#[path = "flow_browser/capture_actions.rs"]
mod capture_actions;
#[path = "flow_browser/cdp.rs"]
pub(crate) mod cdp;
#[path = "flow_browser/controller.rs"]
mod controller;
#[path = "flow_browser/embed.rs"]
pub(super) mod embed;
#[path = "flow_browser/extensions_sync.rs"]
mod extensions_sync;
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
#[path = "flow_browser/project_binding.rs"]
mod project_binding;
#[path = "flow_browser/provider_provenance.rs"]
mod provider_provenance;
#[path = "flow_browser/session_catalog.rs"]
mod session_catalog;
#[path = "flow_browser/session_worker.rs"]
mod session_worker;
#[path = "flow_browser/status.rs"]
mod status;
#[path = "flow_browser/tab_snapshot.rs"]
mod tab_snapshot;
#[path = "flow_browser/windows.rs"]
mod windows;

#[cfg(windows)]
pub(in crate::sites) fn prewarm_runtime_validation() {
    embed::request_runtime_validation();
}

use super::browser_extensions;
use super::browser_sessions::{Catalog, DEFAULT_SESSION_ID};
use super::browser_tabs::{PageState, Snapshot};
use super::tab_suspender::TabSuspender;
use crate::host_window::{HostRect, HostWakeup};
pub(super) use embed::PageInfo;
use embed::{
    Component,
    protocol::{Bounds, Command, PageId},
};
use extensions_sync::ExtensionIoResult;
pub(super) use page_recovery::TABS_BUSY;
use page_recovery::StartupPage;
#[cfg(test)]
use project_binding::project_poll_matches_request;
use project_binding::ProjectPollResult;
use serde::{Deserialize, Serialize};
use session_catalog::{CatalogIoOperation, CatalogIoResult};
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
use tab_snapshot::{SnapshotIoRequest, SnapshotIoResult};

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

    pub(in crate::sites) fn take_state_push_pending(&mut self) -> bool {
        std::mem::take(&mut self.state_push_pending)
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
        if self.status != error || self.error_feedback.as_deref() != Some(error.as_str()) {
            self.status = error.clone();
            self.error_feedback = Some(error);
            self.state_push_pending = true;
        }
    }

    fn set_status(&mut self, status: impl Into<String>) {
        let next = status.into();
        if self.status != next || self.error_feedback.is_some() {
            self.status = next;
            self.error_feedback = None;
            self.state_push_pending = true;
        }
    }

    pub(in crate::sites) fn clear_error_feedback(&mut self) {
        if self.error_feedback.take().is_some() {
            self.state_push_pending = true;
        }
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

    pub fn diagnostic_state(&self) -> serde_json::Value {
        let (selected_count, picking, connected, phase_busy) = match self.controller.as_ref() {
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
            && self
                .pending_activate_session_id
                .as_deref()
                .is_some_and(|pending| pending != target_session)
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
            && let Some(session) = self.session.as_mut()
        {
            session.component.navigate(page_id, url.clone())?;
            self.requested_url = url;
            self.pending_navigation_url = None;
            self.pending_open = false;
            self.set_status("Navigation ouverte dans la session CEF préparée.");
        }
        self.persist_pages(false)?;
        let current_project_context = self.has_current_project_context();
        let (pending_status, window_changed_status, record_for_sync, signin_rejected) = {
            let Some(session) = self.session.as_mut() else {
                return Ok(());
            };
            let pending_status = if !session.view_created && self.closing_started.is_none() {
                Some(if session.component.ipc_connected() {
                    "Canal IPC connecté · création de la vue Chromium…"
                } else {
                    "Processus Chromium lancé · attente de la connexion IPC…"
                })
            } else {
                None
            };
            let Some(mut record) = session.record.clone() else {
                return Err("Métadonnées initiales de la session CEF absentes hors fermeture.".into());
            };
            let current_window = session.component.window.map(|window| window as u64);
            let mut window_changed_status = None;
            if record.window != current_window {
                record.window = current_window;
                session.queue_record(record.clone());
                if current_window.is_some() && self.closing_started.is_none() {
                    window_changed_status = Some(if restore_pending {
                        "Restauration des onglets du Navigateur…"
                    } else if self.controlled {
                        "Navigateur intégré · sélection et import des médias disponibles."
                    } else {
                        "Navigateur intégré · ouvre Flow, puis clique sur Sélectionner les médias."
                    });
                }
            }
            let current_window_some = current_window.is_some();
            if self.controlled
                && self.controller.is_none()
                && current_window_some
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
            let signin_rejected = session.component.page.contains("accounts.google.com/")
                && session.component.page.contains("/signin/rejected");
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
                session.queue_record(record.clone());
            }
            (pending_status, window_changed_status, record, signin_rejected)
        };
        let _ = record_for_sync;
        if let Some(status) = pending_status {
            self.set_status(status);
        }
        if let Some(status) = window_changed_status {
            self.set_status(status);
        }
        if signin_rejected {
            self.set_error_feedback(
                "Google refuse la connexion dans ce navigateur. Cette connexion n’est pas validée.",
            );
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
#[path = "flow_browser/tests.rs"]
mod tests;
