//! Software-owned browser controls and media selection; no companion extension.
#[path = "controller/downloads.rs"]
mod downloads;
#[path = "controller/page_stream.rs"]
mod page_stream;
use super::{cdp, media_import};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

#[derive(Clone, Deserialize)]
struct Media {
    url: String,
    name: String,
    #[serde(default)]
    source_scheme: String,
    #[serde(default)]
    selection_index: usize,
}

pub(super) enum Command {
    Project(Option<media_import::Project>),
    Picker(bool),
    Import(media_import::Project),
    RetryImport {
        project: media_import::Project,
        operation_id: String,
        selection_indexes: Vec<usize>,
    },
    Reverify {
        project: media_import::Project,
        operation_id: String,
    },
}

enum Event {
    Ready,
    Page {
        project_id: String,
        page: String,
    },
    Selection {
        project_id: String,
        page: String,
        picking: bool,
        selected: usize,
    },
    Busy {
        context: EventContext,
        busy: bool,
    },
    ImportProgress {
        context: EventContext,
        current: usize,
        total: usize,
    },
    Verifying(EventContext),
    ImportStarted {
        context: EventContext,
        operation_id: String,
        directory: String,
    },
    Imported {
        context: EventContext,
        report: media_import::ImportReport,
    },
    Error {
        context: Option<EventContext>,
        error: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EventContext {
    project_id: String,
    page: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Disconnected,
    Ready,
    PreparingSelection,
    Selecting {
        selected: usize,
    },
    PausingSelection {
        selected: usize,
    },
    Paused {
        selected: usize,
    },
    Importing {
        current: usize,
        total: usize,
    },
    Verifying,
    Succeeded,
    Partial {
        selected: usize,
    },
    Failed {
        selected: usize,
    },
}

impl Phase {
    pub fn selected(&self) -> usize {
        match self {
            Self::Selecting { selected }
            | Self::PausingSelection { selected }
            | Self::Paused { selected }
            | Self::Partial { selected }
            | Self::Failed { selected } => *selected,
            _ => 0,
        }
    }

    pub fn picking(&self) -> bool {
        matches!(self, Self::Selecting { .. } | Self::PausingSelection { .. })
    }

    pub fn busy(&self) -> bool {
        matches!(
            self,
            Self::PreparingSelection
                | Self::PausingSelection { .. }
                | Self::Importing { .. }
                | Self::Verifying
        )
    }

    pub fn import_in_progress(&self) -> bool {
        matches!(self, Self::Importing { .. } | Self::Verifying)
    }
}

#[derive(Default)]
pub(super) struct State {
    pub connected: bool,
    pub phase: Phase,
    pub page: String,
    pub notice: String,
    pub error: Option<String>,
    pub import_report: Option<media_import::ImportReport>,
    pub pending_import: Option<PendingImport>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PendingImport {
    pub project_id: String,
    pub operation_id: String,
    pub directory: String,
}

pub(super) struct Controller {
    sender: mpsc::SyncSender<Command>,
    receiver: mpsc::Receiver<Event>,
    stop: Arc<AtomicBool>,
    project: Arc<RwLock<Option<media_import::Project>>>,
    expected_project_id: String,
    target_id: String,
    pub state: State,
}

impl Controller {
    pub fn start(profile: PathBuf, target_id: String) -> Self {
        let expected_target_id = target_id.clone();
        let (sender, commands) = mpsc::sync_channel(16);
        let (events, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let project = Arc::new(RwLock::new(None));
        let worker_project = project.clone();
        std::thread::spawn(move || {
            if let Err(error) = run(
                profile,
                target_id,
                commands,
                &events,
                &worker_stop,
                worker_project,
            ) {
                let _ = events.send(Event::Error {
                    context: None,
                    error,
                });
            }
        });
        Self {
            sender,
            receiver,
            stop,
            project,
            expected_project_id: String::new(),
            target_id: expected_target_id,
            state: State::default(),
        }
    }

    pub fn target_id(&self) -> &str {
        &self.target_id
    }

    pub fn send(&mut self, command: Command) -> Result<(), String> {
        let mut next_phase = None;
        let starts_new_import =
            matches!(&command, Command::Import(_) | Command::RetryImport { .. });
        let project_update = if let Command::Project(project) = &command {
            if self.state.phase.busy() || self.state.pending_import.is_some() {
                return Err(
                    "Le projet cible reste figé tant que l’import ou sa reprise n’est pas confirmé."
                        .to_owned(),
                );
            }
            next_phase = Some(Phase::Ready);
            Some(project.clone())
        } else if let Command::Picker(enabled) = &command {
            if *enabled && self.state.pending_import.is_some() {
                return Err("Reprends d’abord la vérification de l’import en attente.".to_owned());
            }
            next_phase = Some(if *enabled {
                Phase::PreparingSelection
            } else {
                Phase::PausingSelection {
                    selected: self.state.phase.selected(),
                }
            });
            None
        } else if let Command::Import(_) | Command::RetryImport { .. } = &command {
            if self.state.pending_import.is_some() {
                return Err("Reprends d’abord l’opération d’import en attente.".to_owned());
            }
            next_phase = Some(Phase::Importing {
                current: 0,
                total: self.state.phase.selected(),
            });
            None
        } else if matches!(&command, Command::Reverify { .. }) {
            next_phase = Some(Phase::Verifying);
            None
        } else {
            None
        };
        self.sender.try_send(command).map_err(|_| {
            "Le navigateur traite déjà une commande; réessaie dans un instant.".to_owned()
        })?;
        if let Some(project) = project_update {
            // Keep browser-download event attribution aligned with the command
            // only after the worker accepted the project change.
            self.expected_project_id = project
                .as_ref()
                .map(|project| project.project_id.clone())
                .unwrap_or_default();
            *self
                .project
                .write()
                .map_err(|_| "Contexte projet du navigateur indisponible.")? = project;
            self.state.import_report = None;
            self.state.pending_import = None;
            self.state.error = None;
            self.state.notice.clear();
        }
        if matches!(&next_phase, Some(Phase::PreparingSelection)) {
            self.state.import_report = None;
            self.state.error = None;
            self.state.notice.clear();
        }
        if starts_new_import {
            self.state.import_report = None;
            self.state.error = None;
            self.state.notice.clear();
        }
        if let Some(phase) = next_phase {
            self.state.phase = phase;
        }
        Ok(())
    }

    pub fn poll(&mut self) {
        loop {
            match self.receiver.try_recv() {
                Ok(Event::Ready) => {
                    self.state.connected = true;
                    self.state.error = None;
                    self.state.phase = Phase::Ready;
                }
                Ok(Event::Page { project_id, page }) => {
                    if project_id == self.expected_project_id {
                        if !self.state.phase.import_in_progress() {
                            if self.state.page != page {
                                self.state.phase = Phase::Ready;
                            }
                            self.state.page = page;
                        }
                    }
                }
                Ok(Event::Selection {
                    project_id,
                    page,
                    picking,
                    selected,
                }) => {
                    if project_id == self.expected_project_id
                        && page == self.state.page
                        && !matches!(self.state.phase, Phase::Importing { .. } | Phase::Verifying)
                    {
                        self.state.connected = true;
                        self.state.phase = if picking {
                            Phase::Selecting { selected }
                        } else if selected > 0 {
                            Phase::Paused { selected }
                        } else {
                            Phase::Ready
                        };
                    }
                }
                Ok(Event::Busy { context, busy }) if self.context_is_current(&context) => {
                    if busy {
                        if !matches!(self.state.phase, Phase::Importing { total, .. } if total > 0)
                        {
                            self.state.phase = Phase::Importing {
                                current: 0,
                                total: 0,
                            };
                        }
                    } else if matches!(self.state.phase, Phase::Importing { .. } | Phase::Verifying)
                    {
                        self.state.phase = Phase::Ready;
                    }
                }
                Ok(Event::Busy { .. }) => {}
                Ok(Event::ImportProgress {
                    context,
                    current,
                    total,
                }) if self.context_is_current(&context) => {
                    self.state.phase = Phase::Importing { current, total };
                    self.state.notice = format!("Média {current} sur {total} · import en cours…");
                }
                Ok(Event::ImportProgress { .. }) => {}
                Ok(Event::Verifying(context)) if self.context_is_current(&context) => {
                    self.state.phase = Phase::Verifying;
                    self.state.notice = "Vérification des fichiers enregistrés…".to_owned();
                }
                Ok(Event::Verifying(_)) => {}
                Ok(Event::ImportStarted {
                    context,
                    operation_id,
                    directory,
                }) if self.context_is_current(&context) => {
                    self.state.pending_import = Some(PendingImport {
                        project_id: context.project_id,
                        operation_id,
                        directory,
                    });
                }
                Ok(Event::ImportStarted { .. }) => {}
                Ok(Event::Imported { context, report }) => {
                    if !self.context_is_current(&context) || report.project_id != context.project_id
                    {
                        continue;
                    }
                    self.state.notice = if report.verified && report.failed_count == 0 {
                        format!(
                            "{} média(s) enregistrés et vérifiés dans « {} ». ",
                            report.saved_count, report.project_title
                        )
                    } else if report.saved_count > 0 {
                        format!(
                            "Import partiel · {} média(s) vérifié(s), {} échec(s) dans « {} ». ",
                            report
                                .artifacts
                                .iter()
                                .filter(|item| item.verification.present
                                    && item.verification.hash_matches
                                    && item.verification.size_matches
                                    && item.verification.project_reference_matches)
                                .count(),
                            report.failed_count,
                            report.project_title
                        )
                    } else {
                        format!(
                            "Aucun média n’a pu être enregistré dans « {} ». ",
                            report.project_title
                        )
                    };
                    let retryable = report
                        .failures
                        .iter()
                        .filter(|failure| failure.selection_index > 0)
                        .count();
                    self.state.phase = if report.verified && report.failed_count == 0 {
                        Phase::Succeeded
                    } else if report.saved_count > 0 {
                        Phase::Partial {
                            selected: retryable,
                        }
                    } else {
                        Phase::Failed {
                            selected: retryable,
                        }
                    };
                    self.state.import_report = Some(report);
                    self.state.pending_import = None;
                    self.state.error = None;
                }
                Ok(Event::Error { context, error }) => {
                    if context
                        .as_ref()
                        .is_some_and(|context| !self.context_is_current(context))
                    {
                        continue;
                    }
                    let selected = match self.state.phase {
                        Phase::Importing { total, .. } => total,
                        _ => self.state.phase.selected(),
                    };
                    if self
                        .state
                        .pending_import
                        .as_ref()
                        .is_some_and(|pending| !has_import_receipt(&pending.directory))
                    {
                        self.state.pending_import = None;
                    }
                    self.state.error = Some(error);
                    self.state.phase = Phase::Failed { selected };
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state.connected = false;
                    self.state.phase = Phase::Disconnected;
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
    }

    fn context_is_current(&self, context: &EventContext) -> bool {
        context.project_id == self.expected_project_id && context.page == self.state.page
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[derive(Deserialize, Serialize)]
struct Download {
    project: media_import::Project,
    name: String,
    page: String,
}

struct Worker {
    target_id: String,
    client: cdp::Client,
    events: mpsc::Sender<Event>,
    downloads_dir: PathBuf,
    downloads: HashMap<String, Download>,
    project: Option<media_import::Project>,
    session: Option<String>,
    page: String,
    selection: Vec<Media>,
    picking: bool,
}

fn run(
    profile: PathBuf,
    target_id: String,
    commands: mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
    stop: &AtomicBool,
    project: Arc<RwLock<Option<media_import::Project>>>,
) -> Result<(), String> {
    let deadline = Instant::now();
    let mut client = loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match cdp::endpoint(&profile).and_then(|endpoint| cdp::Client::connect(&endpoint)) {
            Ok(client) => break client,
            Err(error) if deadline.elapsed() >= Duration::from_secs(20) => return Err(error),
            Err(_) => std::thread::sleep(Duration::from_millis(150)),
        }
    };
    client.observe_events(move |event| {
        if event["method"] == "Browser.downloadWillBegin" {
            let context = project
                .read()
                .map_err(|_| "Cible projet du téléchargement indisponible.")?;
            event["_trackContentProject"] = serde_json::to_value(&*context)
                .map_err(|_| "Cible projet du téléchargement illisible.")?;
        }
        Ok(())
    });
    let downloads_dir = profile
        .parent()
        .ok_or("Profil navigateur invalide.")?
        .join("downloads");
    fs::create_dir_all(&downloads_dir).map_err(|error| error.to_string())?;
    let mut worker = Worker {
        target_id,
        client,
        events: events.clone(),
        downloads_dir,
        downloads: HashMap::new(),
        project: None,
        session: None,
        page: String::new(),
        selection: Vec::new(),
        picking: false,
    };
    // Keep ordinary download behavior until a project is explicitly bound by the GUI.
    worker.client.call(
        "Browser.setDownloadBehavior",
        json!({"behavior":"default","eventsEnabled":true}),
    )?;
    let _ = events.send(Event::Ready);
    let mut last_snapshot = Instant::now() - Duration::from_secs(1);
    while !stop.load(Ordering::Relaxed) {
        match commands.try_recv() {
            Ok(command) => {
                if let Err(error) = worker.command(command, stop) {
                    worker.emit_error(error);
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if last_snapshot.elapsed() >= Duration::from_millis(750) {
            last_snapshot = Instant::now();
            if let Err(error) = worker.snapshot() {
                worker.emit_error(error);
                // A detached/closed tab is recovered on the next snapshot.
                worker.session = None;
            }
        }
        match worker.client.next_event() {
            Ok(Some(event)) => {
                if let Err(error) = worker.event(event, stop) {
                    worker.emit_error(error);
                }
            }
            Ok(None) => {}
            Err(error) => {
                worker.emit_error(error);
                break;
            }
        }
    }
    // Stop page selection and restore normal downloads while Chrome remains open.
    if worker.session.is_some() {
        let _ = worker.picker("stop");
    }
    let _ = worker
        .client
        .call("Browser.setDownloadBehavior", json!({"behavior":"default"}));
    Ok(())
}

fn is_page_allowed(input: &str) -> bool {
    url::Url::parse(input).ok().is_some_and(|url| {
        matches!(url.scheme(), "http" | "https") && url.host_str() != Some("accounts.google.com")
    })
}

fn selected_target_url(info: &Value, expected: &str) -> Result<String, String> {
    if expected.is_empty() || info["targetId"].as_str() != Some(expected) || info["type"] != "page"
    {
        return Err(
            "L’onglet sélectionné par CEF n’est plus disponible; sélectionne une page ouverte."
                .into(),
        );
    }
    let url = info["url"].as_str().unwrap_or_default();
    if !is_page_allowed(url) {
        return Err("La sélection média nécessite une page HTTP/HTTPS; termine la connexion dans la page intégrée.".into());
    }
    Ok(url.to_owned())
}

#[cfg(test)]
mod target_binding_tests {
    use super::*;

    #[test]
    fn duplicate_urls_do_not_allow_another_target_or_profile() {
        let info = json!({"targetId":"selected","type":"page","url":"https://www.google.com/"});
        assert_eq!(
            selected_target_url(&info, "selected").unwrap(),
            "https://www.google.com/"
        );
        assert!(selected_target_url(&info, "other-profile").is_err());
        assert!(selected_target_url(&info, "").is_err());
    }

    #[test]
    fn closed_targets_and_authentication_pages_fail_closed() {
        assert!(selected_target_url(&Value::Null, "selected").is_err());
        for url in [
            "about:blank",
            "chrome://bookmarks/",
            "https://accounts.google.com/signin",
        ] {
            assert!(
                selected_target_url(
                    &json!({"targetId":"selected","type":"page","url":url}),
                    "selected"
                )
                .is_err()
            );
        }
        assert!(
            selected_target_url(
                &json!({"targetId":"selected","type":"worker","url":"https://example.org"}),
                "selected"
            )
            .is_err()
        );
    }
}

impl Worker {
    fn event_context(&self) -> EventContext {
        EventContext {
            project_id: self
                .project
                .as_ref()
                .map(|project| project.project_id.clone())
                .unwrap_or_default(),
            page: self.page.clone(),
        }
    }

    fn emit_error(&self, error: String) {
        let _ = self.events.send(Event::Error {
            context: Some(self.event_context()),
            error,
        });
    }

    fn call_page(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let session = self
            .session
            .as_deref()
            .ok_or("Ouvre un site dans Chrome avant cette action.")?;
        self.client.call_in_session(method, params, Some(session))
    }

    fn attach_active_page(&mut self) -> Result<(), String> {
        // CEF's admitted/selected browser is authoritative. Page Visibility can
        // disagree with the native host after cropping, overlays or restoration,
        // and identical URLs in distinct profiles must never be interchangeable.
        let info = self
            .client
            .call("Target.getTargetInfo", json!({"targetId":self.target_id}))?;
        let page = selected_target_url(&info["targetInfo"], &self.target_id)?;
        let attached = self.client.call(
            "Target.attachToTarget",
            json!({"targetId":self.target_id,"flatten":true}),
        )?;
        self.session = Some(
            attached["sessionId"]
                .as_str()
                .ok_or("Contrôle de l’onglet sélectionné indisponible.")?
                .to_owned(),
        );
        self.page = page;
        Ok(())
    }

    fn snapshot(&mut self) -> Result<(), String> {
        // Reattach the exact selected CEF target after navigation or detachment.
        if let Some(session) = self.session.take() {
            let _ = self
                .client
                .call("Target.detachFromTarget", json!({"sessionId":session}));
        }
        self.attach_active_page()?;
        let context = self.event_context();
        let _ = self.events.send(Event::Page {
            project_id: context.project_id.clone(),
            page: self.page.clone(),
        });
        let snapshot = self.picker("status")?;
        self.picking = snapshot["active"].as_bool().unwrap_or(false);
        self.selection = serde_json::from_value(snapshot["items"].clone())
            .map_err(|_| "Sélection des médias illisible.")?;
        if self.selection.len() > 100 {
            return Err("Sélection limitée à 100 médias.".to_owned());
        }
        let _ = self.events.send(Event::Selection {
            project_id: context.project_id,
            page: self.page.clone(),
            picking: self.picking,
            selected: self.selection.len(),
        });
        Ok(())
    }

    fn picker(&mut self, command: &str) -> Result<Value, String> {
        let token = self
            .project
            .as_ref()
            .map(|project| project.project_id.as_str())
            .unwrap_or("");
        let expression = format!(
            "{}({}, {})",
            include_str!("picker.js"),
            serde_json::to_string(command).map_err(|error| error.to_string())?,
            serde_json::to_string(token).map_err(|error| error.to_string())?
        );
        let result = self.call_page(
            "Runtime.evaluate",
            json!({"expression":expression,"returnByValue":true}),
        )?;
        if result.get("exceptionDetails").is_some() {
            return Err("La page a refusé la sélection des médias.".to_owned());
        }
        Ok(result["result"]["value"].clone())
    }

    fn picker_keep(&mut self, retained_selection_indexes: &[usize]) -> Result<(), String> {
        let token = self
            .project
            .as_ref()
            .map(|project| project.project_id.as_str())
            .unwrap_or("");
        let expression = format!(
            "{}({}, {}, {})",
            include_str!("picker.js"),
            serde_json::to_string("keep").map_err(|error| error.to_string())?,
            serde_json::to_string(token).map_err(|error| error.to_string())?,
            serde_json::to_string(retained_selection_indexes).map_err(|error| error.to_string())?
        );
        let result = self.call_page(
            "Runtime.evaluate",
            json!({"expression":expression,"returnByValue":true}),
        )?;
        if result.get("exceptionDetails").is_some() {
            return Err("La page n’a pas pu conserver les médias en échec.".to_owned());
        }
        Ok(())
    }

    fn command(&mut self, command: Command, stop: &AtomicBool) -> Result<(), String> {
        match command {
            Command::Project(project) => {
                if self.session.is_some() {
                    let _ = self.picker("stop");
                }
                self.project = project;
                let params = if self.project.is_some() {
                    json!({"behavior":"allowAndName","downloadPath":self.downloads_dir,"eventsEnabled":true})
                } else {
                    json!({"behavior":"default","eventsEnabled":true})
                };
                self.client.call("Browser.setDownloadBehavior", params)?;
                self.recover_downloads(stop)?;
                self.picking = false;
                self.selection.clear();
            }
            Command::Picker(enabled) => {
                if enabled && self.project.is_none() {
                    return Err("Sélectionne un projet actif avant les médias.".to_owned());
                }
                self.snapshot()?;
                self.picker(if enabled { "start" } else { "pause" })?;
                self.snapshot()?;
            }
            Command::Import(project) => {
                self.start_import(project, None, None, stop)?;
            }
            Command::RetryImport {
                project,
                operation_id,
                selection_indexes,
            } => {
                self.start_import(project, Some(operation_id), Some(selection_indexes), stop)?;
            }
            Command::Reverify {
                project,
                operation_id,
            } => {
                if self.project.as_ref().map(|bound| &bound.project_id) != Some(&project.project_id)
                {
                    return Err("Le projet a changé; la vérification est suspendue.".to_owned());
                }
                let context = self.event_context();
                let _ = self.events.send(Event::Busy {
                    context: context.clone(),
                    busy: true,
                });
                let _ = self.events.send(Event::Verifying(context.clone()));
                let result = media_import::Batch::reverify(project, &self.page, &operation_id);
                let _ = self.events.send(Event::Busy {
                    context: context.clone(),
                    busy: false,
                });
                let report = match result {
                    Ok(report) => report,
                    Err(error) => {
                        let _ = self.events.send(Event::Error {
                            context: Some(context),
                            error,
                        });
                        return Ok(());
                    }
                };
                let _ = self.events.send(Event::Imported { context, report });
            }
        }
        Ok(())
    }

    fn start_import(
        &mut self,
        project: media_import::Project,
        operation_id: Option<String>,
        selection_indexes: Option<Vec<usize>>,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        self.snapshot()?;
        if self.project.as_ref().map(|bound| &bound.project_id) != Some(&project.project_id) {
            return Err("Le projet a changé; sélectionne à nouveau les médias.".to_owned());
        }
        // Snapshot first, then pause the picker while preserving its set. This
        // makes Importer usable directly from the active selection.
        self.picker("pause")?;
        self.picking = false;
        let selected = if let Some(indexes) = selection_indexes {
            self.selection
                .iter()
                .filter(|item| indexes.contains(&item.selection_index))
                .cloned()
                .collect::<Vec<_>>()
        } else {
            self.selection.clone()
        };
        if selected.is_empty() {
            return Err("Aucun média retenu n’est disponible pour cette importation.".to_owned());
        }
        let context = self.event_context();
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: true,
        });
        let result = self.import_selection(project, selected, operation_id, stop);
        let _ = self.events.send(Event::Busy {
            context: context.clone(),
            busy: false,
        });
        if let Err(error) = result {
            let _ = self.events.send(Event::Error {
                context: Some(context),
                error,
            });
        }
        Ok(())
    }

    fn import_selection(
        &mut self,
        project: media_import::Project,
        selection: Vec<Media>,
        operation_id: Option<String>,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let mut batch = if let Some(operation_id) = operation_id {
            let indexes = selection
                .iter()
                .map(|item| item.selection_index)
                .collect::<Vec<_>>();
            media_import::Batch::retry(
                project.clone(),
                &self.page,
                "displayed_source",
                &operation_id,
                &indexes,
            )?
        } else {
            let mut batch =
                media_import::Batch::new(project.clone(), &self.page, "displayed_source")?;
            batch.set_requested_count(selection.len());
            batch
        };
        let frame =
            self.call_page("Page.getFrameTree", json!({}))?["frameTree"]["frame"]["id"].clone();
        let context = self.event_context();
        let _ = self.events.send(Event::ImportStarted {
            context: context.clone(),
            operation_id: batch.operation_id().to_owned(),
            directory: batch.directory().to_string_lossy().into_owned(),
        });
        for (index, item) in selection.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Import interrompu.".to_owned());
            }
            let _ = self.events.send(Event::ImportProgress {
                context: context.clone(),
                current: index + 1,
                total: selection.len(),
            });
            let result = self.import_one(&mut batch, item, &frame, stop);
            if let Err(error) = result {
                batch.note_failure(item.selection_index, &item.name, &error);
            }
        }
        let _ = self.events.send(Event::Verifying(context.clone()));
        let mut report = batch.commit()?;
        let failed_indexes = report
            .failures
            .iter()
            .filter(|failure| failure.selection_index > 0)
            .map(|failure| failure.selection_index)
            .collect::<Vec<_>>();
        let retained_selection_indexes = selection
            .iter()
            .filter(|item| failed_indexes.contains(&item.selection_index))
            .map(|item| item.selection_index)
            .collect::<Vec<_>>();
        if failed_indexes.is_empty() && report.verified {
            if let Err(error) = self.picker("stop") {
                report.cleanup_warnings.push(format!(
                    "Sélection du navigateur non effacée après import : {error}"
                ));
            }
            self.selection.clear();
        } else {
            if let Err(error) = self.picker_keep(&retained_selection_indexes) {
                report.cleanup_warnings.push(format!(
                    "La sélection des médias en échec n’a pas pu être conservée dans le navigateur : {error}"
                ));
            }
            self.selection = selection
                .into_iter()
                .filter(|item| failed_indexes.contains(&item.selection_index))
                .collect();
            let _ = self.events.send(Event::Selection {
                project_id: report.project_id.clone(),
                page: self.page.clone(),
                picking: false,
                selected: self.selection.len(),
            });
        }
        let _ = self.events.send(Event::Imported { context, report });
        Ok(())
    }

    fn import_one(
        &mut self,
        batch: &mut media_import::Batch,
        item: &Media,
        frame: &Value,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        let scheme = if item.source_scheme.is_empty() {
            url::Url::parse(&item.url)
                .map_err(|_| "Adresse du média invalide.".to_owned())?
                .scheme()
                .to_owned()
        } else {
            item.source_scheme.clone()
        };
        if matches!(scheme.as_str(), "blob" | "data") {
            return self.import_page_stream(batch, item, &scheme, stop);
        }
        if !matches!(scheme.as_str(), "http" | "https") {
            return Err("Le type de source du média n’est pas pris en charge.".to_owned());
        }
        let url = super::super::normalize_navigation_url(&item.url)?;
        if url.scheme() != scheme {
            return Err("La source du média a changé depuis sa sélection.".to_owned());
        }
        if !is_page_allowed(url.as_str()) {
            return Err("Cette source exige le téléchargement du site.".to_owned());
        }
        let response = self.call_page(
            "Network.loadNetworkResource",
            json!({"frameId":frame,
            "url":url.as_str(),"options":{"disableCache":false,"includeCredentials":true}}),
        )?;
        let resource = &response["resource"];
        let status = resource["httpStatusCode"].as_u64().unwrap_or(200);
        if resource["success"] != true || !(200..300).contains(&status) {
            return Err("Le site a refusé ce média.".to_owned());
        }
        let stream = resource["stream"]
            .as_str()
            .ok_or("Le site n’a pas transmis le fichier média.")?
            .to_owned();
        let session = self
            .session
            .clone()
            .ok_or("Onglet fermé pendant l’import.")?;
        let reader = ProtocolReader {
            client: &mut self.client,
            session: &session,
            stream: &stream,
            buffer: Vec::new(),
            offset: 0,
            eof: false,
        };
        let result = batch.stage_with_expected_bytes(
            reader,
            &item.name,
            stop,
            media_import::declared_body_length(resource),
        );
        let closed =
            self.client
                .call_in_session("IO.close", json!({"handle":stream}), Some(&session));
        match (result, closed) {
            (Ok(Some(_)), Ok(_)) => Ok(()),
            (Ok(None), _) => {
                Err("La source affichée n’est pas un fichier média reconnu.".to_owned())
            }
            (Err(error), _) => Err(error),
            (_, Err(error)) => Err(error),
        }
    }

    fn import_page_stream(
        &mut self,
        batch: &mut media_import::Batch,
        item: &Media,
        scheme: &str,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        if !matches!(scheme, "blob" | "data") || item.selection_index == 0 {
            return Err("La source temporaire du média n’est plus disponible.".to_owned());
        }
        let token = self
            .project
            .as_ref()
            .map(|project| project.project_id.as_str())
            .unwrap_or("");
        let expression = format!(
            "{}({}, {}, {})",
            include_str!("picker.js"),
            serde_json::to_string("open-transfer").map_err(|error| error.to_string())?,
            serde_json::to_string(token).map_err(|error| error.to_string())?,
            serde_json::to_string(&item.selection_index).map_err(|error| error.to_string())?
        );
        let session = self
            .session
            .clone()
            .ok_or("Onglet fermé pendant l’import.")?;
        let mut reader = page_stream::Reader::open(&mut self.client, &session, &expression)?;
        let content_length = reader.content_length();
        let result = batch.stage_with_expected_bytes(&mut reader, &item.name, stop, content_length);
        let closed = reader.close();
        batch.finish_page_stream_stage(result, closed)
    }
}

fn has_import_receipt(directory: &str) -> bool {
    PathBuf::from(directory)
        .join("import-receipt.json")
        .is_file()
}

fn valid_guid(guid: &str) -> bool {
    uuid::Uuid::parse_str(guid).is_ok() && guid.len() == 36
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controller_with_phase(phase: Phase) -> (Controller, mpsc::Sender<Event>) {
        let (sender, _commands) = mpsc::sync_channel(4);
        let (events, receiver) = mpsc::channel();
        (
            Controller {
                target_id: "test-target".to_owned(),
                sender,
                receiver,
                stop: Arc::new(AtomicBool::new(false)),
                project: Arc::new(RwLock::new(None)),
                expected_project_id: "project-current".to_owned(),
                state: State {
                    connected: true,
                    phase,
                    page: "https://flow.google.com/project/current".to_owned(),
                    ..State::default()
                },
            },
            events,
        )
    }

    #[test]
    fn picker_snapshot_keeps_temporary_source_scheme_and_retry_index() {
        let selected: Vec<Media> = serde_json::from_value(json!([
            {"url":"","name":"Flow frame","source_scheme":"blob","selection_index":9},
            {"url":"https://cdn.example.test/image.png","name":"Flow image","source_scheme":"https","selection_index":10}
        ])).unwrap();
        assert_eq!(selected[0].source_scheme, "blob");
        assert!(selected[0].url.is_empty());
        assert_eq!(selected[0].selection_index, 9);
        assert_eq!(selected[1].source_scheme, "https");
        assert_eq!(selected[1].selection_index, 10);
    }

    #[test]
    fn import_busy_and_transport_errors_preserve_selected_media_for_retry() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-import-receipt-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("import-receipt.json"), b"durable receipt").unwrap();
        let (mut controller, events) = controller_with_phase(Phase::Importing {
            current: 0,
            total: 3,
        });
        let context = EventContext {
            project_id: controller.expected_project_id.clone(),
            page: controller.state.page.clone(),
        };
        events
            .send(Event::Busy {
                context: context.clone(),
                busy: true,
            })
            .unwrap();
        events
            .send(Event::ImportStarted {
                context: context.clone(),
                operation_id: "browser-operation-recovery".to_owned(),
                directory: directory.to_string_lossy().into_owned(),
            })
            .unwrap();
        events
            .send(Event::Error {
                context: Some(context),
                error: "connexion interrompue".to_owned(),
            })
            .unwrap();

        controller.poll();

        assert_eq!(controller.state.phase, Phase::Failed { selected: 3 });
        assert_eq!(
            controller.state.error.as_deref(),
            Some("connexion interrompue")
        );
        assert_eq!(
            controller
                .state
                .pending_import
                .as_ref()
                .map(|pending| pending.operation_id.as_str()),
            Some("browser-operation-recovery")
        );
        assert!(controller.send(Command::Project(None)).is_err());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn import_error_without_receipt_clears_the_false_recovery_action() {
        let directory = std::env::temp_dir().join(format!(
            "track-content-import-no-receipt-test-{}",
            uuid::Uuid::new_v4()
        ));
        let (mut controller, events) = controller_with_phase(Phase::Importing {
            current: 0,
            total: 2,
        });
        let context = EventContext {
            project_id: controller.expected_project_id.clone(),
            page: controller.state.page.clone(),
        };
        events
            .send(Event::ImportStarted {
                context: context.clone(),
                operation_id: "browser-operation-incomplete".to_owned(),
                directory: directory.to_string_lossy().into_owned(),
            })
            .unwrap();
        events
            .send(Event::Error {
                context: Some(context),
                error: "trame CEF indisponible".to_owned(),
            })
            .unwrap();

        controller.poll();

        assert_eq!(controller.state.phase, Phase::Failed { selected: 2 });
        assert_eq!(controller.state.pending_import, None);
        assert_eq!(
            controller.state.error.as_deref(),
            Some("trame CEF indisponible")
        );
    }

    #[test]
    fn stale_page_or_project_selection_events_do_not_replace_current_choices() {
        let (mut controller, events) = controller_with_phase(Phase::Paused { selected: 2 });
        events
            .send(Event::Selection {
                project_id: "project-old".to_owned(),
                page: controller.state.page.clone(),
                picking: true,
                selected: 8,
            })
            .unwrap();
        events
            .send(Event::Selection {
                project_id: "project-current".to_owned(),
                page: "https://flow.google.com/project/previous".to_owned(),
                picking: false,
                selected: 1,
            })
            .unwrap();

        controller.poll();

        assert_eq!(controller.state.phase, Phase::Paused { selected: 2 });
    }

    #[test]
    fn stale_import_progress_verification_and_errors_do_not_replace_current_state() {
        let (mut controller, events) = controller_with_phase(Phase::Paused { selected: 2 });
        let stale_context = EventContext {
            project_id: controller.expected_project_id.clone(),
            page: "https://flow.google.com/project/previous".to_owned(),
        };
        events
            .send(Event::Busy {
                context: stale_context.clone(),
                busy: true,
            })
            .unwrap();
        events
            .send(Event::ImportProgress {
                context: stale_context.clone(),
                current: 1,
                total: 4,
            })
            .unwrap();
        events
            .send(Event::Verifying(stale_context.clone()))
            .unwrap();
        events
            .send(Event::Error {
                context: Some(stale_context),
                error: "ancienne erreur".to_owned(),
            })
            .unwrap();

        controller.poll();

        assert_eq!(controller.state.phase, Phase::Paused { selected: 2 });
        assert_eq!(controller.state.error, None);
    }

    #[test]
    fn page_changes_do_not_unlock_an_import_before_its_result_arrives() {
        let (mut controller, events) = controller_with_phase(Phase::Verifying);
        events
            .send(Event::Page {
                project_id: controller.expected_project_id.clone(),
                page: "https://flow.google.com/project/new-page".to_owned(),
            })
            .unwrap();

        controller.poll();

        assert_eq!(controller.state.phase, Phase::Verifying);
        assert_eq!(
            controller.state.page,
            "https://flow.google.com/project/current"
        );
    }

    #[test]
    fn selection_phase_reports_busy_and_keeps_the_one_click_import_available() {
        let selecting = Phase::Selecting { selected: 2 };
        let paused = Phase::Paused { selected: 2 };
        assert!(selecting.picking());
        assert!(!selecting.busy());
        assert_eq!(selecting.selected(), 2);
        assert!(!paused.picking());
        assert!(!paused.busy());
        assert_eq!(paused.selected(), 2);
    }
}

struct ProtocolReader<'a> {
    client: &'a mut cdp::Client,
    session: &'a str,
    stream: &'a str,
    buffer: Vec<u8>,
    offset: usize,
    eof: bool,
}

impl Read for ProtocolReader<'_> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        if self.offset >= self.buffer.len() {
            if self.eof {
                return Ok(0);
            }
            let result = self
                .client
                .call_in_session(
                    "IO.read",
                    json!({"handle":self.stream,"size":262144}),
                    Some(self.session),
                )
                .map_err(io::Error::other)?;
            let data = result["data"]
                .as_str()
                .ok_or_else(|| io::Error::other("Flux média absent."))?;
            self.buffer = if result["base64Encoded"] == true {
                base64::engine::general_purpose::STANDARD
                    .decode(data)
                    .map_err(|_| io::Error::other("Flux média illisible."))?
            } else {
                data.as_bytes().to_vec()
            };
            self.offset = 0;
            self.eof = result["eof"].as_bool().unwrap_or(false);
            if self.buffer.is_empty() && !self.eof {
                return Err(io::Error::other("Flux média vide sans fin."));
            }
        }
        let count = output.len().min(self.buffer.len() - self.offset);
        output[..count].copy_from_slice(&self.buffer[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}
