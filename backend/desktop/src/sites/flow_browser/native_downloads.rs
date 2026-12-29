//! Manual CEF downloads for the Flow browser.
//!
//! Controlled browsing keeps using CDP's GUID-based download pipeline. This
//! module handles only the browser runtime's manual download events, captures
//! the destination at download start, and leaves a small durable receipt until
//! the imported media is verified.

use super::embed::protocol::{Event, SurfacePolicy};
use super::media_import::{self, ImportReport, Project};
use crate::sites::jobs_poll::Task;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
};
use std::thread;
use std::time::{Duration, Instant};

const MANUAL_DOWNLOAD_DIRECTORY: &str = "manual-downloads";
const RECEIPT_DIRECTORY: &str = "receipts";
const RECEIPT_SCHEMA_VERSION: u32 = 1;
const MAX_RECEIPT_BYTES: u64 = 32 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;
const DOWNLOAD_PREFIX: &str = "flow";
const LOAD_RETRY_DELAY: Duration = Duration::from_secs(3);
const WORKER_TICK: Duration = Duration::from_millis(75);
const MAX_COMMANDS_PER_TICK: usize = 32;
const MAX_IMPORT_RETRIES: u8 = 3;
const MAX_IMPORT_ATTEMPTS: u8 = MAX_IMPORT_RETRIES + 1;
// Audio extensions must stay a subset of what `media_import::media_format`
// can verify from a file header, or the download lands but never imports.
const MEDIA_EXTENSIONS: &[&str] = &[
    "avif", "bmp", "gif", "jpeg", "jpg", "m4v", "mkv", "mov", "mp3", "mp4", "ogg", "png", "wav",
    "webm", "webp", "zip",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct DownloadReceipt {
    schema_version: u32,
    id: String,
    revision: u32,
    filename: String,
    page: String,
    #[serde(default)]
    page_id_at_start: Option<i32>,
    project: Option<Project>,
    active_project_id_at_start: Option<String>,
    project_generation_at_start: u64,
    candidate_project_id: Option<String>,
    #[serde(default)]
    download_failed: bool,
    #[serde(default)]
    import_attempts: u8,
    started_at_ms: i64,
    completed: bool,
}

#[derive(Clone)]
pub(super) struct ProjectContextAtDownload {
    pub selected_at_us: i64,
    pub project_id: String,
    pub project: Option<Project>,
    pub generation: u64,
}

fn project_context_at_download(
    history: &[ProjectContextAtDownload],
    started_at_us: i64,
) -> Option<&ProjectContextAtDownload> {
    history
        .iter()
        .rev()
        .find(|context| context.selected_at_us <= started_at_us)
}

struct ActiveImport {
    id: String,
    task: Task<ImportReport>,
}

struct BusyReset(Arc<AtomicBool>);

impl Drop for BusyReset {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[derive(Default)]
pub(super) struct Effects {
    pub destination_needed: bool,
    pub imported_project: Option<String>,
    pub status: Option<String>,
    pub error: Option<String>,
    retry_available: Option<bool>,
}

impl Effects {
    fn error(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    fn status(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
    }

    fn is_empty(&self) -> bool {
        !self.destination_needed
            && self.imported_project.is_none()
            && self.status.is_none()
            && self.error.is_none()
            && self.retry_available.is_none()
    }

    fn merge(&mut self, other: Self) {
        self.destination_needed |= other.destination_needed;
        if other.imported_project.is_some() {
            self.imported_project = other.imported_project;
        }
        if other.status.is_some() {
            self.status = other.status;
        }
        if other.error.is_some() {
            self.error = other.error;
        }
        if other.retry_available.is_some() {
            self.retry_available = other.retry_available;
        }
    }
}

/// Stable manual download path shared by the CEF policy and its importer.
pub(super) fn download_directory(profile: &Path) -> Result<PathBuf, String> {
    let root = profile
        .parent()
        .ok_or("Profil du navigateur Flow invalide.")?;
    Ok(root.join(MANUAL_DOWNLOAD_DIRECTORY))
}

pub(super) fn surface_policy(profile: &Path) -> Result<SurfacePolicy, String> {
    Ok(SurfacePolicy {
        // Flow is a general-purpose browser surface. The runtime keeps HTTP(S)
        // navigation unrestricted while applying its existing safe-scheme
        // checks to local Chrome pages.
        navigation_origins: None,
        download_directory: download_directory(profile)?,
        allowed_download_extensions: MEDIA_EXTENSIONS
            .iter()
            .map(|extension| (*extension).to_owned())
            .collect(),
        filename_prefix: DOWNLOAD_PREFIX.to_owned(),
        allow_data_downloads: true,
        allow_blob_downloads: true,
        download_origins: None,
    })
}

enum WorkerCommand {
    ProjectSelectionStarted {
        project_id: String,
        generation: u64,
    },
    ProjectContextAvailable {
        project: Option<Project>,
        active_project_id: String,
        generation: u64,
    },
    Events {
        events: Vec<Event>,
        project_history: Vec<ProjectContextAtDownload>,
    },
    RetryPending,
    Shutdown,
}

fn run_worker(
    command_receiver: Receiver<WorkerCommand>,
    effect_sender: SyncSender<Effects>,
    ctx: crate::host_window::HostWakeup,
    busy: Arc<AtomicBool>,
) {
    let mut state = DownloadState::new(Arc::clone(&busy));
    let mut pending = VecDeque::new();
    let mut stopping = false;

    while !stopping {
        if !state.loaded
            && let Err(error) = state.ensure_loaded() {
                state.effects.error(error);
            }

        if state.loaded {
            for _ in 0..MAX_COMMANDS_PER_TICK {
                match command_receiver.try_recv() {
                    Ok(command) => pending.push_back(command),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        stopping = true;
                        break;
                    }
                }
            }

            while let Some(command) = pending.pop_front() {
                if state.handle_command(command) {
                    stopping = true;
                    break;
                }
            }

            if !stopping {
                state.poll(&ctx);
            }
        } else {
            // Keep commands queued until the receipt directory has been read;
            // otherwise a transient disk error could discard a start event.
            match command_receiver.recv_timeout(WORKER_TICK) {
                Ok(WorkerCommand::Shutdown) => stopping = true,
                Ok(command) => pending.push_back(command),
                Err(mpsc::RecvTimeoutError::Disconnected) => stopping = true,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }

        let effects = state.take_effects();
        if !effects.is_empty() {
            match effect_sender.try_send(effects) {
                Ok(()) => ctx.request_repaint(),
                Err(TrySendError::Full(effects)) => state.effects.merge(effects),
                Err(TrySendError::Disconnected(_)) => stopping = true,
            }
        }

        if !stopping && state.loaded {
            // Polling Tasks and receipts is deliberately rate-limited; command
            // bursts cannot turn this owner thread into a tight loop.
            thread::sleep(WORKER_TICK);
        }
    }

    if state.active_import.is_none() {
        busy.store(false, Ordering::Release);
    }
}

pub(super) struct NativeDownloads {
    sender: Option<SyncSender<WorkerCommand>>,
    receiver: Option<Receiver<Effects>>,
    pending_commands: VecDeque<WorkerCommand>,
    effects: Effects,
    busy: Arc<AtomicBool>,
    worker_failed: bool,
    retry_available: bool,
}

impl NativeDownloads {
    pub fn new() -> Self {
        Self {
            sender: None,
            receiver: None,
            pending_commands: VecDeque::new(),
            effects: Effects::default(),
            busy: Arc::new(AtomicBool::new(false)),
            worker_failed: false,
            retry_available: false,
        }
    }

    pub fn project_selection_started(&mut self, project_id: &str, generation: u64) {
        self.queue(WorkerCommand::ProjectSelectionStarted {
            project_id: project_id.to_owned(),
            generation,
        });
    }

    pub fn project_context_available(
        &mut self,
        project: Option<Project>,
        active_project_id: &str,
        generation: u64,
    ) {
        self.queue(WorkerCommand::ProjectContextAvailable {
            project,
            active_project_id: active_project_id.to_owned(),
            generation,
        });
    }

    pub fn handle_events(
        &mut self,
        events: Vec<Event>,
        project_history: &[ProjectContextAtDownload],
    ) {
        if events.is_empty() {
            return;
        }
        self.queue(WorkerCommand::Events {
            events,
            project_history: project_history.to_vec(),
        });
    }

    /// Start the owner worker lazily, forward pending commands without waiting,
    /// and collect its bounded effect stream for the UI thread.
    pub fn poll(&mut self, ctx: &crate::host_window::HostWakeup) {
        self.start_worker(ctx);
        self.flush_commands();
        let mut disconnected = false;
        let mut incoming_effects = Effects::default();
        if let Some(receiver) = self.receiver.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(effects) => incoming_effects.merge(effects),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if !incoming_effects.is_empty() {
            self.merge_worker_effects(incoming_effects);
        }
        if disconnected {
            self.sender = None;
            self.receiver = None;
            if !self.worker_failed {
                self.worker_failed = true;
                self.effects.error(
                    "Le worker de téléchargements CEF s’est arrêté; reçus conservés sur disque.",
                );
                self.retry_available = true;
                self.effects.retry_available = Some(true);
            }
        }
    }

    pub fn take_effects(&mut self) -> Effects {
        std::mem::take(&mut self.effects)
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }

    pub fn retry_available(&self) -> bool {
        self.retry_available
    }

    pub fn retry_pending(&mut self) {
        self.retry_available = false;
        self.effects.retry_available = Some(false);
        if self.worker_failed {
            self.sender = None;
            self.receiver = None;
            self.worker_failed = false;
            self.coalesce_pending(WorkerCommand::RetryPending);
            return;
        }
        self.queue(WorkerCommand::RetryPending);
    }

    fn merge_worker_effects(&mut self, effects: Effects) {
        if let Some(retry_available) = effects.retry_available {
            self.retry_available = retry_available;
        }
        self.effects.merge(effects);
    }

    fn start_worker(&mut self, ctx: &crate::host_window::HostWakeup) {
        if self.sender.is_some() || self.worker_failed {
            return;
        }
        let (command_sender, command_receiver) = mpsc::sync_channel(64);
        let (effect_sender, effect_receiver) = mpsc::sync_channel(64);
        let busy = self.busy.clone();
        let worker_ctx = ctx.clone();
        match thread::Builder::new()
            .name("sites-flow-manual-downloads".to_owned())
            .spawn(move || run_worker(command_receiver, effect_sender, worker_ctx, busy))
        {
            Ok(_) => {
                self.sender = Some(command_sender);
                self.receiver = Some(effect_receiver);
            }
            Err(error) => {
                self.worker_failed = true;
                self.retry_available = true;
                self.effects.retry_available = Some(true);
                self.effects.error(format!(
                    "Worker des téléchargements CEF impossible à démarrer : {error}"
                ));
            }
        }
    }

    fn queue(&mut self, command: WorkerCommand) {
        self.coalesce_pending(command);
        self.flush_commands();
    }

    fn coalesce_pending(&mut self, command: WorkerCommand) {
        match &command {
            WorkerCommand::ProjectSelectionStarted { .. } => self
                .pending_commands
                .retain(|queued| !matches!(queued, WorkerCommand::ProjectSelectionStarted { .. })),
            WorkerCommand::ProjectContextAvailable { .. } => self
                .pending_commands
                .retain(|queued| !matches!(queued, WorkerCommand::ProjectContextAvailable { .. })),
            WorkerCommand::RetryPending => self
                .pending_commands
                .retain(|queued| !matches!(queued, WorkerCommand::RetryPending)),
            WorkerCommand::Events { .. } | WorkerCommand::Shutdown => {}
        }
        self.pending_commands.push_back(command);
    }

    fn flush_commands(&mut self) {
        if self.worker_failed {
            return;
        }
        let Some(sender) = self.sender.clone() else {
            return;
        };
        loop {
            let Some(command) = self.pending_commands.pop_front() else {
                break;
            };
            match sender.try_send(command) {
                Ok(()) => {}
                Err(TrySendError::Full(command)) => {
                    self.pending_commands.push_front(command);
                    break;
                }
                Err(TrySendError::Disconnected(command)) => {
                    self.worker_failed = true;
                    self.retry_available = true;
                    self.effects.retry_available = Some(true);
                    self.effects.error(
                        "Le worker de téléchargements CEF n’accepte plus les commandes; reçus conservés sur disque.",
                    );
                    self.pending_commands.push_front(command);
                    break;
                }
            }
        }
    }
}

impl Drop for NativeDownloads {
    fn drop(&mut self) {
        if let Some(sender) = self.sender.as_ref() {
            let _ = sender.try_send(WorkerCommand::Shutdown);
        }
    }
}

struct DownloadState {
    loaded: bool,
    retry_load_at: Option<Instant>,
    directory: Option<PathBuf>,
    receipts: Option<PathBuf>,
    records: HashMap<String, DownloadReceipt>,
    dirty_receipts: HashMap<String, DownloadReceipt>,
    retry_after: HashMap<String, Instant>,
    destination_prompted: HashSet<String>,
    active_import: Option<ActiveImport>,
    effects: Effects,
    busy: Arc<AtomicBool>,
}

impl DownloadState {
    fn new(busy: Arc<AtomicBool>) -> Self {
        Self {
            loaded: false,
            retry_load_at: None,
            directory: None,
            receipts: None,
            records: HashMap::new(),
            dirty_receipts: HashMap::new(),
            retry_after: HashMap::new(),
            destination_prompted: HashSet::new(),
            active_import: None,
            effects: Effects::default(),
            busy,
        }
    }

    /// Remember an explicit global-project choice for projectless receipts.
    /// The choice is applied only after that exact registry identity resolves.
    pub fn project_selection_started(&mut self, project_id: &str, generation: u64) {
        if project_id.trim().is_empty() {
            return;
        }
        if let Err(error) = self.ensure_loaded() {
            self.effects.error(error);
            return;
        }
        let mut changed = Vec::new();
        for receipt in self.records.values() {
            let mut candidate = receipt.clone();
            if candidate.project.is_none()
                && remember_project_choice(&mut candidate, project_id, generation)
            {
                changed.push(candidate);
            }
        }
        self.persist_changed(changed);
    }

    /// Resolve waiting downloads only against the same identity that was
    /// active at start, or the latest identity explicitly chosen afterwards.
    pub fn project_context_available(
        &mut self,
        project: Option<Project>,
        active_project_id: &str,
        _generation: u64,
    ) {
        let Some(project) = project else { return };
        if let Err(error) = self.ensure_loaded() {
            self.effects.error(error);
            return;
        }
        let mut changed = Vec::new();
        for receipt in self.records.values() {
            if receipt.project.is_some() {
                continue;
            }
            let mut candidate = receipt.clone();
            if should_bind_project(&candidate, &project.project_id, active_project_id) {
                candidate.project = Some(project.clone());
                changed.push(candidate);
            }
        }
        self.persist_changed(changed);
    }

    pub fn handle_events(
        &mut self,
        events: Vec<Event>,
        project_history: &[ProjectContextAtDownload],
    ) {
        if events.is_empty() {
            return;
        }
        if let Err(error) = self.ensure_loaded() {
            self.effects.error(error);
            return;
        }
        for event in events {
            match event {
                Event::DownloadStarted {
                    filename,
                    page_id,
                    page_url,
                    started_at_us,
                } => {
                    let Some((id, display_name)) = parse_download_filename(&filename) else {
                        self.effects.error(format!(
                            "Le téléchargement CEF a un nom de fichier invalide; fichier conservé : {filename}."
                        ));
                        continue;
                    };
                    if self.records.contains_key(&id) {
                        continue;
                    }
                    let clean_page = media_import::clean_url(&page_url);
                    let context = project_context_at_download(project_history, started_at_us);
                    let armed_match = super::provider_provenance::match_armed_assisted_project(
                        (page_id > 0).then_some(page_id),
                        &clean_page,
                    );
                    let (project_id, project, generation) =
                        if let Some((_job_id, armed_pid)) = armed_match {
                            let resolved_project = media_import::project_context(&armed_pid)
                                .ok()
                                .and_then(|c| c.import_project);
                            (
                                armed_pid,
                                resolved_project,
                                context.map_or(0, |context| context.generation),
                            )
                        } else {
                            let pid = context
                                .map(|context| context.project_id.as_str())
                                .unwrap_or("")
                                .to_owned();
                            let proj = context
                                .and_then(|context| context.project.clone())
                                .filter(|candidate| candidate.project_id == pid);
                            (pid, proj, context.map_or(0, |context| context.generation))
                        };
                    let receipt = DownloadReceipt {
                        schema_version: RECEIPT_SCHEMA_VERSION,
                        id: id.clone(),
                        revision: 0,
                        filename,
                        page: clean_page,
                        page_id_at_start: (page_id > 0).then_some(page_id),
                        project,
                        active_project_id_at_start: (!project_id.trim().is_empty())
                            .then_some(project_id),
                        project_generation_at_start: generation,
                        candidate_project_id: None,
                        download_failed: false,
                        import_attempts: 0,
                        started_at_ms: if started_at_us > 0 {
                            started_at_us / 1_000
                        } else {
                            now_ms()
                        },
                        completed: false,
                    };
                    self.records.insert(id.clone(), receipt.clone());
                    if let Err(error) = self.persist_receipt(receipt) {
                        self.effects.error(error);
                        self.effects.retry_available = Some(true);
                        if self
                            .records
                            .get(&id)
                            .is_some_and(|record| record.project.is_none())
                        {
                            self.request_destination(&id);
                        }
                        continue;
                    }
                    let missing_project = self
                        .records
                        .get(&id)
                        .is_some_and(|record| record.project.is_none());
                    if missing_project {
                        self.request_destination(&id);
                        self.effects.status(
                            "Téléchargement en cours · choisis un projet pour l’enregistrer.",
                        );
                    } else {
                        self.effects.status("Téléchargement CEF en cours…");
                    }
                    let _ = display_name;
                }
                Event::DownloadCompleted { filename, success } => {
                    let Some((id, _)) = parse_download_filename(&filename) else {
                        self.effects.error(format!(
                            "Le téléchargement CEF est terminé, mais son reçu est invalide; fichier conservé : {filename}."
                        ));
                        continue;
                    };
                    let Some(mut receipt) = self.records.get(&id).cloned() else {
                        self.effects.error(format!(
                            "Téléchargement CEF terminé sans reçu de début; fichier conservé : {filename}."
                        ));
                        continue;
                    };
                    receipt.completed = success;
                    receipt.download_failed = !success;
                    self.records.insert(id.clone(), receipt.clone());
                    if let Err(error) = self.persist_receipt(receipt.clone()) {
                        self.effects.error(error);
                        self.effects.retry_available = Some(true);
                        continue;
                    }
                    if success {
                        if receipt.project.is_none() {
                            self.request_destination(&id);
                            self.effects.status(
                                "Téléchargement terminé · choisis un projet pour l’enregistrer.",
                            );
                        } else {
                            self.effects
                                .status("Téléchargement terminé · vérification du média…");
                        }
                    } else {
                        self.effects.error(format!(
                            "Le téléchargement CEF a été interrompu; le reçu et le fichier temporaire sont conservés : {}.",
                            filename
                        ));
                    }
                }
                Event::DownloadRejected { filename } => {
                    self.effects.error(format!(
                        "Téléchargement CEF refusé : {filename}. Les images, vidéos et archives ZIP usuelles sont acceptées."
                    ));
                }
                _ => {}
            }
        }
    }

    pub fn poll(&mut self, ctx: &crate::host_window::HostWakeup) {
        if let Err(error) = self.ensure_loaded() {
            self.effects.error(error);
            return;
        }
        if !self.loaded {
            return;
        }
        self.finish_import_if_ready();
        self.recover_completed_files();
        if self.active_import.is_none() {
            self.start_next_import(ctx);
        }
        let waiting_ids = self
            .records
            .values()
            .filter(|receipt| receipt.project.is_none())
            .map(|receipt| receipt.id.clone())
            .collect::<Vec<_>>();
        for id in waiting_ids {
            self.request_destination(&id);
        }
        self.destination_prompted
            .retain(|id| self.records.contains_key(id));
    }

    pub fn take_effects(&mut self) -> Effects {
        std::mem::take(&mut self.effects)
    }

    fn handle_command(&mut self, command: WorkerCommand) -> bool {
        match command {
            WorkerCommand::ProjectSelectionStarted {
                project_id,
                generation,
            } => self.project_selection_started(&project_id, generation),
            WorkerCommand::ProjectContextAvailable {
                project,
                active_project_id,
                generation,
            } => self.project_context_available(project, &active_project_id, generation),
            WorkerCommand::Events {
                events,
                project_history,
            } => self.handle_events(events, &project_history),
            WorkerCommand::RetryPending => self.retry_pending(),
            WorkerCommand::Shutdown => return true,
        }
        false
    }

    fn ensure_loaded(&mut self) -> Result<(), String> {
        if self.loaded {
            return Ok(());
        }
        if self
            .retry_load_at
            .is_some_and(|retry_at| Instant::now() < retry_at)
        {
            return Ok(());
        }
        let result = self.load_receipts();
        match result {
            Ok(()) => {
                self.loaded = true;
                self.retry_load_at = None;
                Ok(())
            }
            Err(error) => {
                self.retry_load_at = Some(Instant::now() + LOAD_RETRY_DELAY);
                Err(error)
            }
        }
    }

    fn load_receipts(&mut self) -> Result<(), String> {
        let profile = super::profile()?;
        let directory = download_directory(&profile)?;
        let receipts = directory.join(RECEIPT_DIRECTORY);
        fs::create_dir_all(&receipts).map_err(|error| {
            format!("Dossier des reçus de téléchargement Flow indisponible : {error}")
        })?;
        self.directory = Some(directory);
        self.receipts = Some(receipts.clone());

        let entries = fs::read_dir(&receipts)
            .map_err(|error| format!("Reçus des téléchargements Flow illisibles : {error}"))?;
        let mut candidates = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let metadata = fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || metadata.len() > MAX_RECEIPT_BYTES
            {
                self.effects.error(format!(
                    "Reçu de téléchargement Flow invalide; fichier conservé : {}.",
                    path.display()
                ));
                continue;
            }
            match serde_json::from_slice::<DownloadReceipt>(
                &fs::read(&path).map_err(|error| error.to_string())?,
            ) {
                Ok(receipt) if valid_receipt(&receipt) => candidates.push((path, receipt)),
                _ => self.effects.error(format!(
                    "Reçu de téléchargement Flow illisible; fichier conservé : {}.",
                    path.display()
                )),
            }
        }
        candidates.sort_by_key(|(_, receipt)| (receipt.id.clone(), receipt.revision));
        for (path, mut receipt) in candidates {
            let Some(directory) = self.directory.as_ref() else {
                continue;
            };
            let file = directory.join(&receipt.filename);
            if should_promote_incomplete_download(&receipt) && recovered_file_is_complete(&file) {
                receipt.completed = true;
                if let Err(error) = self.persist_receipt(receipt.clone()) {
                    self.effects.error(error);
                }
            }
            match self.records.get(&receipt.id) {
                Some(existing) if existing.revision >= receipt.revision => {
                    let _ = fs::remove_file(path);
                }
                _ => {
                    self.records.insert(receipt.id.clone(), receipt);
                }
            }
        }
        self.recover_orphan_downloads()?;
        if self.records.values().any(receipt_requires_manual_retry) {
            self.effects.retry_available = Some(true);
        }
        Ok(())
    }

    fn recover_orphan_downloads(&mut self) -> Result<(), String> {
        let Some(directory) = self.directory.clone() else {
            return Ok(());
        };
        let entries = fs::read_dir(&directory).map_err(|error| error.to_string())?;
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.effects
                        .error(format!("Fichier de téléchargement illisible : {error}"));
                    self.effects.retry_available = Some(true);
                    continue;
                }
            };
            let path = entry.path();
            let Some(filename) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some((id, _)) = parse_download_filename(filename) else {
                continue;
            };
            if self.records.contains_key(&id) || !recovered_file_is_complete(&path) {
                continue;
            }
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    self.effects.error(format!(
                        "Téléchargement orphelin conservé; ses métadonnées sont illisibles : {error}"
                    ));
                    self.effects.retry_available = Some(true);
                    continue;
                }
            };
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || metadata.len() > MAX_DOWNLOAD_BYTES
            {
                continue;
            }
            let receipt = DownloadReceipt {
                schema_version: RECEIPT_SCHEMA_VERSION,
                id: id.clone(),
                revision: 0,
                filename: filename.to_owned(),
                page: String::new(),
                page_id_at_start: None,
                project: None,
                active_project_id_at_start: None,
                project_generation_at_start: 0,
                candidate_project_id: None,
                download_failed: false,
                import_attempts: 0,
                started_at_ms: now_ms(),
                completed: true,
            };
            if let Err(error) = self.persist_receipt(receipt) {
                self.effects.error(format!(
                    "Téléchargement terminé récupéré; reçu à reprendre : {error}"
                ));
                self.effects.retry_available = Some(true);
            } else {
                self.request_destination(&id);
                self.effects.status(
                    "Un téléchargement terminé a été récupéré · choisis son projet de destination.",
                );
            }
        }
        Ok(())
    }

    fn persist_changed(&mut self, receipts: Vec<DownloadReceipt>) {
        for receipt in receipts {
            if let Err(error) = self.persist_receipt(receipt) {
                self.effects.error(error);
                self.effects.retry_available = Some(true);
            }
        }
    }

    fn persist_receipt(&mut self, mut receipt: DownloadReceipt) -> Result<(), String> {
        self.dirty_receipts
            .insert(receipt.id.clone(), receipt.clone());
        let receipts = self
            .receipts
            .as_ref()
            .ok_or("Dossier des reçus Flow non initialisé.")?
            .clone();
        receipt.revision = receipt.revision.saturating_add(1);
        let marker = receipts.join(format!("{}-{:08}.json", receipt.id, receipt.revision));
        let temporary = marker.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
        let result = (|| {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temporary)
                .map_err(|error| error.to_string())?;
            serde_json::to_writer(&mut file, &receipt).map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())?;
            fs::rename(&temporary, &marker).map_err(|error| error.to_string())?;
            Ok::<(), String>(())
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "Reçu du téléchargement Flow non enregistré : {error}."
            ));
        }
        if let Some(old) = self.records.insert(receipt.id.clone(), receipt.clone()) {
            let _ = fs::remove_file(receipts.join(format!("{}-{:08}.json", old.id, old.revision)));
        }
        self.dirty_receipts.remove(&receipt.id);
        Ok(())
    }

    fn recover_completed_files(&mut self) {
        let Some(directory) = self.directory.as_ref() else {
            return;
        };
        let completed = self
            .records
            .values()
            .filter(|receipt| should_promote_incomplete_download(receipt))
            .filter(|receipt| recovered_file_is_complete(&directory.join(&receipt.filename)))
            .map(|receipt| receipt.id.clone())
            .collect::<Vec<_>>();
        for id in completed {
            if let Some(mut receipt) = self.records.get(&id).cloned() {
                receipt.completed = true;
                if let Err(error) = self.persist_receipt(receipt) {
                    self.effects.error(error);
                    self.effects.retry_available = Some(true);
                }
            }
        }
    }

    fn start_next_import(&mut self, ctx: &crate::host_window::HostWakeup) {
        let Some(mut receipt) = self
            .records
            .values()
            .find(|receipt| {
                receipt.completed
                    && !receipt.download_failed
                    && receipt.project.is_some()
                    && self
                        .retry_after
                        .get(&receipt.id)
                        .is_none_or(|retry_at| Instant::now() >= *retry_at)
                    && receipt.import_attempts < MAX_IMPORT_ATTEMPTS
            })
            .cloned()
        else {
            return;
        };
        // Reserve each attempt durably before starting work so a restart cannot
        // silently reset the bounded retry budget.
        match self.reserve_import_attempt(&receipt.id) {
            Ok(true) => {
                let Some(updated) = self.records.get(&receipt.id).cloned() else {
                    return;
                };
                receipt = updated;
            }
            Ok(false) => return,
            Err(error) => {
                self.effects.error(error);
                self.effects.retry_available = Some(true);
                return;
            }
        }
        let Some(project) = receipt.project.clone() else {
            return;
        };
        let Some(directory) = self.directory.as_ref() else {
            return;
        };
        let path = directory.join(&receipt.filename);
        let id = receipt.id.clone();
        let page = receipt.page.clone();
        let name = display_name(&receipt.filename);
        self.busy.store(true, Ordering::Release);
        let task_busy = Arc::clone(&self.busy);
        let task_id = id.clone();
        match Task::spawn("sites-flow-manual-download", ctx.clone(), move || {
            let _busy_reset = BusyReset(task_busy);
            
            (|| {
                let mut batch =
                    media_import::Batch::new_download(project.clone(), &page, &task_id)?;
                let mut report = if batch.has_receipt() {
                    batch.commit()?
                } else {
                    batch.import_download(&path, &name, &AtomicBool::new(false))?;
                    batch.commit()?
                };
                if !report.verified || report.failed_count > 0 {
                    let retry_indexes = report
                        .failures
                        .iter()
                        .map(|failure| failure.selection_index)
                        .collect::<Vec<_>>();
                    if !retry_indexes.is_empty() {
                        report = media_import::Batch::retry(
                            project,
                            &page,
                            "site_download",
                            &format!("browser-download-{task_id}"),
                            &retry_indexes,
                        )?
                        .commit()?;
                    }
                }
                Ok(report)
            })()
        }) {
            Ok(task) => self.active_import = Some(ActiveImport { id, task }),
            Err(error) => {
                self.busy.store(false, Ordering::Release);
                self.schedule_retry(&id);
                self.effects.error(error);
            }
        }
    }

    fn finish_import_if_ready(&mut self) {
        let Some(active) = self.active_import.as_mut() else {
            return;
        };
        let id = active.id.clone();
        match active.task.try_take() {
            Ok(None) => (),
            Err(error) => {
                self.active_import = None;
                self.busy.store(false, Ordering::Release);
                self.schedule_retry(&id);
                self.effects.error(error);
            }
            Ok(Some(Err(error))) => {
                self.active_import = None;
                self.busy.store(false, Ordering::Release);
                self.schedule_retry(&id);
                self.effects.error(format!(
                    "Import du téléchargement suspendu; reçu et fichier conservés : {error}"
                ));
            }
            Ok(Some(Ok(report))) => {
                self.active_import = None;
                self.busy.store(false, Ordering::Release);
                if !report.verified || report.failed_count > 0 {
                    self.schedule_retry(&id);
                    self.effects.error(format!(
                        "Import partiel du téléchargement dans « {} » · {} échec(s); reçu et fichier conservés pour reprise automatique.",
                        report.project_title, report.failed_count,
                    ));
                    return;
                }
                let Some(receipt) = self.records.get(&id).cloned() else {
                    return;
                };
                let path = self
                    .directory
                    .as_ref()
                    .map(|directory| directory.join(&receipt.filename));
                if let Some(path) = path
                    && let Err(error) = remove_if_present(&path)
                {
                    self.schedule_retry(&id);
                    self.effects.error(format!(
                        "Média enregistré et vérifié, mais le fichier temporaire reste dans {} : {error}",
                        path.display()
                    ));
                    return;
                }
                if let Err(error) = self.remove_receipts(&receipt.id) {
                    self.schedule_retry(&id);
                    self.effects.error(format!(
                        "Média enregistré et vérifié, mais le reçu de téléchargement reste conservé : {error}"
                    ));
                    return;
                }
                self.records.remove(&id);
                self.retry_after.remove(&id);
                self.destination_prompted.remove(&id);
                self.effects.imported_project = Some(report.project_id.clone());
                self.effects.status(format!(
                    "{} média(s) téléchargé(s), enregistrés et vérifiés dans « {} ».",
                    report.saved_count, report.project_title
                ));
            }
        }
    }

    fn reserve_import_attempt(&mut self, id: &str) -> Result<bool, String> {
        let Some(mut receipt) = self.records.get(id).cloned() else {
            return Ok(false);
        };
        if receipt.import_attempts >= MAX_IMPORT_ATTEMPTS {
            return Ok(false);
        }
        receipt.import_attempts += 1;
        self.persist_receipt(receipt)?;
        Ok(true)
    }

    fn schedule_retry(&mut self, id: &str) {
        let Some(receipt) = self.records.get(id) else {
            return;
        };
        if receipt.import_attempts >= MAX_IMPORT_ATTEMPTS {
            self.retry_after.remove(id);
            self.effects.retry_available = Some(true);
            self.effects.status(
                "Reprise automatique suspendue après trois relances; le reçu et le fichier sont conservés. Une reprise manuelle est disponible.",
            );
            return;
        }
        let attempts = receipt.import_attempts;
        let delay_seconds = match attempts {
            1 => 5,
            2 => 15,
            _ => 30,
        };
        self.retry_after.insert(
            id.to_owned(),
            Instant::now() + Duration::from_secs(delay_seconds),
        );
        self.effects.status(format!(
            "Reprise de l’import dans {delay_seconds} s (essai {attempts}/{MAX_IMPORT_ATTEMPTS})."
        ));
    }

    fn retry_pending(&mut self) {
        let dirty = self.dirty_receipts.values().cloned().collect::<Vec<_>>();
        for receipt in dirty {
            if let Err(error) = self.persist_receipt(receipt) {
                self.effects.error(error);
                self.effects.retry_available = Some(true);
                return;
            }
        }
        let eligible = self
            .records
            .values()
            .filter(|receipt| {
                receipt.completed && !receipt.download_failed && receipt.project.is_some()
            })
            .map(|receipt| receipt.id.clone())
            .collect::<Vec<_>>();
        if eligible.is_empty() {
            self.effects.retry_available = Some(false);
            self.effects
                .status("Aucun import conservé ne peut être repris.");
            return;
        }
        for id in eligible {
            if let Some(mut receipt) = self.records.get(&id).cloned()
                && receipt.import_attempts > 0
            {
                receipt.import_attempts = 0;
                if let Err(error) = self.persist_receipt(receipt) {
                    self.effects.error(error);
                    self.effects.retry_available = Some(true);
                    return;
                }
            }
            self.retry_after.remove(&id);
        }
        self.effects.retry_available = Some(false);
        self.effects
            .status("Reprise manuelle des imports conservés démarrée.");
    }

    fn request_destination(&mut self, id: &str) {
        if self.destination_prompted.insert(id.to_owned()) {
            self.effects.destination_needed = true;
        }
    }

    fn remove_receipts(&self, id: &str) -> Result<(), String> {
        let Some(receipts) = self.receipts.as_ref() else {
            return Ok(());
        };
        let entries = fs::read_dir(receipts).map_err(|error| error.to_string())?;
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
                && path.file_stem().is_some_and(|stem| {
                    stem.to_string_lossy()
                        .split('-')
                        .take(5)
                        .collect::<Vec<_>>()
                        .join("-")
                        == id
                })
            {
                fs::remove_file(path).map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }
}

fn valid_receipt(receipt: &DownloadReceipt) -> bool {
    if receipt.schema_version != RECEIPT_SCHEMA_VERSION
        || receipt.revision == 0
        || receipt.import_attempts > MAX_IMPORT_ATTEMPTS
        || uuid::Uuid::parse_str(&receipt.id).is_err()
        || (receipt.download_failed && receipt.completed)
    {
        return false;
    }
    parse_download_filename(&receipt.filename).is_some_and(|(id, _)| id == receipt.id)
}

fn remember_project_choice(
    receipt: &mut DownloadReceipt,
    project_id: &str,
    _generation: u64,
) -> bool {
    if receipt.active_project_id_at_start.is_some()
        || receipt.candidate_project_id.as_deref() == Some(project_id)
    {
        return false;
    }
    receipt.candidate_project_id = Some(project_id.to_owned());
    true
}

fn should_bind_project(
    receipt: &DownloadReceipt,
    project_id: &str,
    active_project_id: &str,
) -> bool {
    let active_at_start_matches = receipt.active_project_id_at_start.as_deref() == Some(project_id)
        && active_project_id == project_id;
    let explicit_choice_matches = receipt.candidate_project_id.as_deref() == Some(project_id);
    active_at_start_matches || explicit_choice_matches
}

fn should_promote_incomplete_download(receipt: &DownloadReceipt) -> bool {
    !receipt.completed && !receipt.download_failed
}

fn receipt_requires_manual_retry(receipt: &DownloadReceipt) -> bool {
    receipt.completed
        && !receipt.download_failed
        && receipt.project.is_some()
        && receipt.import_attempts >= MAX_IMPORT_ATTEMPTS
}

fn parse_download_filename(filename: &str) -> Option<(String, String)> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains(':')
        || Path::new(filename).file_name()?.to_str()? != filename
    {
        return None;
    }
    let extension = Path::new(filename)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if !MEDIA_EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }
    let stem = Path::new(filename).file_stem()?.to_str()?;
    let mut parts = stem.splitn(3, '-');
    if parts.next()? != DOWNLOAD_PREFIX {
        return None;
    }
    let id = uuid::Uuid::parse_str(parts.next()?).ok()?.to_string();
    let display_stem = parts.next()?.trim();
    if display_stem.is_empty()
        || display_stem.len() > 72
        || !display_stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    Some((id, format!("{display_stem}.{extension}")))
}

fn display_name(filename: &str) -> String {
    parse_download_filename(filename)
        .map(|(_, name)| name)
        .unwrap_or_else(|| "Média Web".to_owned())
}

fn recovered_file_is_complete(path: &Path) -> bool {
    let partial = PathBuf::from(format!("{}.crdownload", path.display()));
    if partial.exists() {
        return false;
    }
    fs::symlink_metadata(path).is_ok_and(|metadata| {
        metadata.is_file()
            && !metadata.file_type().is_symlink()
            && metadata.len() > 0
            && metadata.len() <= MAX_DOWNLOAD_BYTES
    })
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt() -> DownloadReceipt {
        let id = uuid::Uuid::new_v4().to_string();
        DownloadReceipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            id: id.clone(),
            revision: 1,
            filename: format!(
                "{DOWNLOAD_PREFIX}-{}-fixture.png",
                uuid::Uuid::parse_str(&id).unwrap().simple()
            ),
            page: "https://flow.google/".to_owned(),
            page_id_at_start: Some(1),
            project: None,
            active_project_id_at_start: None,
            project_generation_at_start: 2,
            candidate_project_id: None,
            download_failed: false,
            import_attempts: 0,
            started_at_ms: 1,
            completed: false,
        }
    }

    #[test]
    fn delayed_download_events_keep_the_project_selected_when_cef_started_them() {
        let history = vec![
            ProjectContextAtDownload {
                selected_at_us: 100,
                project_id: "project-a".to_owned(),
                project: None,
                generation: 1,
            },
            ProjectContextAtDownload {
                selected_at_us: 200,
                project_id: "project-b".to_owned(),
                project: None,
                generation: 2,
            },
        ];

        assert_eq!(
            project_context_at_download(&history, 199).map(|context| context.project_id.as_str()),
            Some("project-a")
        );
        assert_eq!(
            project_context_at_download(&history, 200).map(|context| context.project_id.as_str()),
            Some("project-b")
        );
        assert_eq!(
            project_context_at_download(&history, 99).map(|c| &c.project_id),
            None
        );
    }

    #[test]
    fn manual_filename_accepts_supported_media_downloads() {
        let id = uuid::Uuid::new_v4();
        for extension in ["png", "webp", "mp4", "webm", "zip", "wav", "mp3", "ogg"] {
            let filename = format!("flow-{}-fixture.{extension}", id.simple());
            assert!(parse_download_filename(&filename).is_some(), "{filename}");
        }
        for filename in [
            format!("../flow-{}-fixture.png", id.simple()),
            format!("flow-{}-fixture.exe", id.simple()),
            format!("flow-{}-fixture", id.simple()),
        ] {
            assert!(parse_download_filename(&filename).is_none(), "{filename}");
        }
    }

    #[test]
    fn unresolved_download_tracks_the_latest_project_choice() {
        let mut receipt = receipt();
        assert!(remember_project_choice(
            &mut receipt,
            "project-unavailable",
            3,
        ));
        assert!(remember_project_choice(&mut receipt, "project-valid", 4));
        assert!(!should_bind_project(
            &receipt,
            "project-unavailable",
            "project-valid"
        ));
        assert!(should_bind_project(
            &receipt,
            "project-valid",
            "project-valid"
        ));
    }

    #[test]
    fn restored_project_without_explicit_choice_stays_unbound() {
        let receipt = receipt();
        assert!(!should_bind_project(
            &receipt,
            "project-restored",
            "project-restored"
        ));
    }

    #[test]
    fn explicit_same_id_choice_survives_generation_reset_after_restart() {
        let mut receipt = receipt();
        receipt.project_generation_at_start = 100;
        assert!(remember_project_choice(&mut receipt, "project-restored", 1));
        assert!(should_bind_project(
            &receipt,
            "project-restored",
            "project-restored"
        ));
    }

    #[test]
    fn project_active_at_download_start_remains_the_frozen_destination() {
        let mut receipt = receipt();
        receipt.active_project_id_at_start = Some("project-start".to_owned());
        receipt.project_generation_at_start = 7;
        assert!(should_bind_project(
            &receipt,
            "project-start",
            "project-start"
        ));
        assert!(should_bind_project(
            &receipt,
            "project-start",
            "project-start"
        ));
        assert!(!should_bind_project(
            &receipt,
            "project-other",
            "project-other"
        ));
        assert!(!remember_project_choice(&mut receipt, "project-other", 9));
    }

    #[test]
    fn destination_prompt_is_emitted_once_per_receipt() {
        let mut state = DownloadState::new(Arc::new(AtomicBool::new(false)));
        state.request_destination("download-a");
        assert!(state.effects.destination_needed);
        state.effects = Effects::default();
        state.request_destination("download-a");
        assert!(!state.effects.destination_needed);
        state.request_destination("download-b");
        assert!(state.effects.destination_needed);
    }

    #[test]
    fn failed_transfer_receipt_is_never_promoted_to_importable() {
        let mut receipt = receipt();
        receipt.download_failed = true;
        assert!(!should_promote_incomplete_download(&receipt));
        let encoded = serde_json::to_vec(&receipt).unwrap();
        let restored: DownloadReceipt = serde_json::from_slice(&encoded).unwrap();
        assert!(restored.download_failed);
        receipt.download_failed = false;
        assert!(should_promote_incomplete_download(&receipt));
    }

    #[test]
    fn older_download_receipts_default_to_a_fresh_import_retry_budget() {
        let mut value = serde_json::to_value(receipt()).unwrap();
        value.as_object_mut().unwrap().remove("import_attempts");

        let restored: DownloadReceipt = serde_json::from_value(value).unwrap();

        assert_eq!(restored.import_attempts, 0);
    }

    #[test]
    fn exhausted_import_retries_offer_manual_retry_using_kept_receipt() {
        let mut state = DownloadState::new(Arc::new(AtomicBool::new(false)));
        let directory =
            std::env::temp_dir().join(format!("track-flow-retry-budget-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        state.receipts = Some(directory.clone());
        let mut receipt = receipt();
        receipt.completed = true;
        receipt.project = Some(Project {
            project_id: "project-a".to_owned(),
            title: "Project A".to_owned(),
            revision: None,
            draft_id: None,
        });
        let id = receipt.id.clone();
        state.records.insert(id.clone(), receipt);
        for expected_attempt in 1..=MAX_IMPORT_RETRIES {
            assert!(state.reserve_import_attempt(&id).unwrap());
            assert_eq!(state.records[&id].import_attempts, expected_attempt);
        }
        state.schedule_retry(&id);
        assert_eq!(state.effects.retry_available, None);
        assert!(state.retry_after.contains_key(&id));
        assert!(state.reserve_import_attempt(&id).unwrap());
        assert_eq!(state.records[&id].import_attempts, MAX_IMPORT_ATTEMPTS);
        state.schedule_retry(&id);
        assert_eq!(state.effects.retry_available, Some(true));
        assert!(!state.retry_after.contains_key(&id));
        assert!(!state.reserve_import_attempt(&id).unwrap());
        let saved = fs::read_dir(&directory)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let persisted: DownloadReceipt = serde_json::from_slice(&fs::read(saved).unwrap()).unwrap();
        assert_eq!(persisted.import_attempts, MAX_IMPORT_ATTEMPTS);
        assert!(receipt_requires_manual_retry(&persisted));

        state.retry_pending();
        assert_eq!(state.effects.retry_available, Some(false));
        assert_eq!(state.records[&id].import_attempts, 0);
        assert!(!receipt_requires_manual_retry(&state.records[&id]));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_receipt_write_does_not_bind_project_in_memory() {
        let mut state = DownloadState::new(Arc::new(AtomicBool::new(false)));
        state.loaded = true;
        state.receipts =
            Some(std::env::temp_dir().join(format!("missing-receipts-{}", uuid::Uuid::new_v4())));
        let mut receipt = receipt();
        receipt.active_project_id_at_start = Some("project-a".to_owned());
        let id = receipt.id.clone();
        state.records.insert(id.clone(), receipt);

        state.project_context_available(
            Some(Project {
                project_id: "project-a".to_owned(),
                title: "Project A".to_owned(),
                revision: None,
                draft_id: None,
            }),
            "project-a",
            1,
        );

        assert!(state.records[&id].project.is_none());
        assert!(state.effects.error.is_some());
    }

    #[test]
    fn pending_context_updates_coalesce_without_dropping_download_events() {
        let mut manager = NativeDownloads::new();
        let context = |project_id: &str| WorkerCommand::ProjectContextAvailable {
            project: Some(Project {
                project_id: project_id.to_owned(),
                title: project_id.to_owned(),
                revision: None,
                draft_id: None,
            }),
            active_project_id: project_id.to_owned(),
            generation: 1,
        };
        manager.queue(context("project-a"));
        manager.queue(WorkerCommand::Events {
            events: vec![Event::DownloadRejected {
                filename: "fixture.exe".to_owned(),
            }],
            project_history: vec![],
        });
        manager.queue(context("project-b"));

        assert_eq!(manager.pending_commands.len(), 2);
        assert!(matches!(
            manager.pending_commands.front(),
            Some(WorkerCommand::Events { .. })
        ));
        assert!(matches!(
            manager.pending_commands.back(),
            Some(WorkerCommand::ProjectContextAvailable { active_project_id, .. })
                if active_project_id == "project-b"
        ));
    }

    #[test]
    fn failed_worker_retry_keeps_queued_events_and_restarts_worker() {
        let mut manager = NativeDownloads::new();
        manager.worker_failed = true;
        manager.retry_available = true;
        manager.queue(WorkerCommand::Events {
            events: vec![Event::DownloadRejected {
                filename: "fixture.exe".to_owned(),
            }],
            project_history: vec![],
        });

        manager.retry_pending();

        assert!(!manager.worker_failed);
        assert!(!manager.retry_available());
        assert!(matches!(
            manager.pending_commands.front(),
            Some(WorkerCommand::Events { .. })
        ));
        assert!(matches!(
            manager.pending_commands.back(),
            Some(WorkerCommand::RetryPending)
        ));
    }

    #[test]
    fn download_event_backlog_is_not_dropped_at_the_old_queue_limit() {
        let mut manager = NativeDownloads::new();
        for index in 0..256 {
            manager.queue(WorkerCommand::Events {
                events: vec![Event::DownloadRejected {
                    filename: format!("fixture-{index}.exe"),
                }],
                project_history: vec![],
            });
        }
        assert_eq!(manager.pending_commands.len(), 256);
    }
}
