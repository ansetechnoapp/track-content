//! Native Motion sequence workspace, result handling and egui presentation.
//!
//! Draft state stays on TrackContentApp and SQLite remains the persistence authority.

use super::{Screen, TrackContentApp, copy_motion_asset, paint_motion_preview, parse_hex_color};
use crate::storage::{Database, OperationRecord};
use eframe::egui;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

const MOTION_CONFIG_MAX_BYTES: u64 = 2 * 1024 * 1024;
const MOTION_EXPORT_JSON_MAX_BYTES: u64 = 4 * 1024 * 1024;

fn read_motion_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Métadonnées de {label} indisponibles : {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{label} dépasse la limite de {} Mio.",
            max_bytes / (1024 * 1024)
        ));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Ouverture de {label} impossible : {error}"))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(max_bytes) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture de {label} impossible : {error}"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "{label} dépasse la limite de {} Mio.",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

#[derive(Clone)]
struct MotionIoContext {
    id: u64,
    project_id: String,
    project_generation: u64,
    snapshot_generation: u64,
    run_id: String,
    request_id: String,
    artifact_id: String,
}

#[derive(Clone)]
enum MotionIoJob {
    LoadWorkspace {
        expected_revision: i64,
    },
    PersistSnapshot {
        serialized: String,
        request_path: Option<PathBuf>,
        request_id: String,
        request_sha256: String,
        expected_revision: i64,
    },
    ImportConfiguration {
        path: PathBuf,
    },
    ExportConfiguration {
        request: crate::motion::MotionExportRequest,
    },
    PrepareSequenceRequest {
        request: crate::motion::MotionSequenceRenderRequest,
        snapshot_serialized: String,
    },
    ValidateSequenceRender {
        path: PathBuf,
        request_id: String,
        request_sha256: String,
        expected_revision: i64,
        snapshot: Value,
        preflight: Value,
    },
    ImportMedia {
        path: PathBuf,
        kind: String,
        snapshot: crate::motion::MotionSnapshot,
    },
    ProcessPreflightRun {
        run: Value,
    },
    ProcessRenderRun {
        run: Value,
        draft_id: Option<String>,
    },
    CopyExportJson {
        path: PathBuf,
    },
    OpenExportFolder {
        path: PathBuf,
    },
}

enum MotionIoOutput {
    WorkspaceLoaded {
        snapshot: crate::motion::MotionSnapshot,
        request_path: Option<PathBuf>,
        request_id: String,
        request_sha256: String,
        preflight: Option<Value>,
        notice: Option<String>,
        error: Option<String>,
    },
    SnapshotPersisted {
        invalidated_request: bool,
    },
    ConfigurationImported {
        snapshot: crate::motion::MotionSnapshot,
        needs_media_relink: bool,
    },
    ConfigurationExported(crate::motion::SavedOutputs),
    SequenceRequestPrepared {
        request: crate::motion::MotionSequenceRenderRequest,
        request_path: PathBuf,
        request_sha256: String,
    },
    SequenceRenderValidated {
        request: crate::motion::MotionSequenceRenderRequest,
        request_sha256: String,
    },
    MediaImported {
        kind: String,
        asset: crate::motion::MotionAssetRef,
        snapshot: crate::motion::MotionSnapshot,
    },
    PreflightRunProcessed {
        request: crate::motion::MotionSequenceRenderRequest,
        request_sha256: String,
        preflight: Value,
    },
    RenderRunProcessed {
        run_id: String,
        project_id: String,
        result: Result<crate::motion::SavedOutputs, String>,
        failure_recorded: bool,
        already_registered: bool,
    },
    ExportJsonRead(String),
    ExportFolderOpened,
}

struct MotionIoRequest {
    context: MotionIoContext,
    job: MotionIoJob,
}

struct MotionIoReply {
    context: MotionIoContext,
    result: Result<MotionIoOutput, String>,
}

#[derive(Clone)]
struct MotionIoPending {
    context: MotionIoContext,
    job: MotionIoJob,
}

struct MotionIoCompletion {
    context: MotionIoContext,
    job: MotionIoJob,
    result: Result<MotionIoOutput, String>,
}

struct MotionFileDialog {
    context: MotionIoContext,
    kind: MotionFileDialogKind,
    receiver: Receiver<Option<PathBuf>>,
}

#[derive(Clone)]
enum MotionFileDialogKind {
    ImportConfiguration,
    ImportMedia(String),
}

pub(super) struct MotionUiIoState {
    worker_tx: Option<Sender<MotionIoRequest>>,
    worker_rx: Option<Receiver<MotionIoReply>>,
    dialogs: Vec<MotionFileDialog>,
    pending: std::collections::HashMap<u64, MotionIoPending>,
    completed: Vec<MotionIoCompletion>,
    retries: std::collections::HashMap<String, MotionIoPending>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    snapshot_generation: u64,
    status: std::collections::HashMap<String, String>,
    failures: std::collections::HashMap<String, String>,
    dialog_retries: std::collections::HashMap<String, MotionFileDialogKind>,
    last_export_artifact_ids: std::collections::HashMap<String, String>,
    ui_context: Option<egui::Context>,
}

impl Default for MotionUiIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            dialogs: Vec::new(),
            pending: std::collections::HashMap::new(),
            completed: Vec::new(),
            retries: std::collections::HashMap::new(),
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            snapshot_generation: 0,
            status: std::collections::HashMap::new(),
            failures: std::collections::HashMap::new(),
            dialog_retries: std::collections::HashMap::new(),
            last_export_artifact_ids: std::collections::HashMap::new(),
            ui_context: None,
        }
    }
}

impl TrackContentApp {
    fn activate_motion_io_project(&mut self) {
        let project_id = self.shell.project_id.clone();
        if self.workspaces.motion_io.active_project_id != project_id {
            self.workspaces.motion_io.active_project_id = project_id;
            self.workspaces.motion_io.project_generation =
                self.workspaces.motion_io.project_generation.wrapping_add(1);
            self.workspaces.motion_io.snapshot_generation = 0;
        }
    }

    fn ensure_motion_io_worker(&mut self, ctx: &egui::Context) -> bool {
        if self.workspaces.motion_io.worker_tx.is_some()
            && self.workspaces.motion_io.worker_rx.is_some()
        {
            return true;
        }
        let (request_tx, request_rx) = mpsc::channel::<MotionIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<MotionIoReply>();
        let worker_ctx = ctx.clone();
        let spawn_result = std::thread::Builder::new()
            .name("motion-ui-io".to_owned())
            .spawn(move || {
                let mut next_request = None;
                loop {
                    let Some(mut request) = next_request.take().or_else(|| request_rx.recv().ok())
                    else {
                        break;
                    };
                    let mut superseded = Vec::new();
                    if matches!(&request.job, MotionIoJob::PersistSnapshot { .. }) {
                        loop {
                            match request_rx.try_recv() {
                                Ok(next)
                                    if matches!(&next.job, MotionIoJob::PersistSnapshot { .. }) =>
                                {
                                    superseded.push(request.context.clone());
                                    request = next;
                                }
                                Ok(next) => {
                                    next_request = Some(next);
                                    break;
                                }
                                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                            }
                        }
                    }
                    let MotionIoRequest { context, job } = request;
                    let result = execute_motion_io_job(&context, job);
                    for superseded_context in superseded {
                        let superseded_result = match &result {
                            Ok(_) => Ok(MotionIoOutput::SnapshotPersisted {
                                invalidated_request: false,
                            }),
                            Err(error) => Err(error.clone()),
                        };
                        if reply_tx
                            .send(MotionIoReply {
                                context: superseded_context,
                                result: superseded_result,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                    let reply = MotionIoReply { result, context };
                    if reply_tx.send(reply).is_err() {
                        break;
                    }
                    worker_ctx.request_repaint();
                }
            });
        match spawn_result {
            Ok(_) => {
                self.workspaces.motion_io.worker_tx = Some(request_tx);
                self.workspaces.motion_io.worker_rx = Some(reply_rx);
                true
            }
            Err(error) => {
                let message = format!("Impossible de démarrer le worker Motion : {error}");
                self.workspaces
                    .motion_io
                    .failures
                    .insert(self.shell.project_id.clone(), message.clone());
                self.workspaces.motion_workspace.error = Some(message);
                false
            }
        }
    }

    fn enqueue_motion_io(
        &mut self,
        ctx: &egui::Context,
        project_id: String,
        run_id: String,
        request_id: String,
        job: MotionIoJob,
        status: &str,
    ) {
        let artifact_id = match &job {
            MotionIoJob::CopyExportJson { .. } | MotionIoJob::OpenExportFolder { .. } => self
                .workspaces
                .motion_io
                .last_export_artifact_ids
                .get(&project_id)
                .cloned()
                .unwrap_or_default(),
            _ => String::new(),
        };
        let (id, project_generation, snapshot_generation) = {
            let io = &mut self.workspaces.motion_io;
            io.next_id = io.next_id.wrapping_add(1).max(1);
            (
                io.next_id,
                if io.active_project_id == project_id {
                    io.project_generation
                } else {
                    0
                },
                if io.active_project_id == project_id {
                    io.snapshot_generation
                } else {
                    0
                },
            )
        };
        let context = MotionIoContext {
            id,
            project_generation,
            snapshot_generation,
            project_id: project_id.clone(),
            run_id,
            request_id,
            artifact_id,
        };
        let pending = MotionIoPending {
            context: context.clone(),
            job: job.clone(),
        };
        if !self.ensure_motion_io_worker(ctx) {
            let message = self
                .workspaces
                .motion_io
                .failures
                .get(&self.shell.project_id)
                .cloned()
                .unwrap_or_else(|| "Impossible de démarrer le worker Motion.".to_owned());
            self.workspaces
                .motion_io
                .failures
                .insert(project_id.clone(), message.clone());
            self.workspaces
                .motion_io
                .retries
                .insert(project_id.clone(), pending);
            if self.shell.project_id == project_id {
                self.workspaces.motion_workspace.error = Some(message);
            }
            return;
        }
        let io = &mut self.workspaces.motion_io;
        let request = MotionIoRequest { context, job };
        let Some(sender) = io.worker_tx.as_ref() else {
            io.retries.insert(project_id.clone(), pending);
            return;
        };
        let send_result = sender.send(request);
        match send_result {
            Ok(()) => {
                io.pending.insert(pending.context.id, pending);
                io.status.insert(project_id, status.to_owned());
            }
            Err(error) => {
                let pending = MotionIoPending {
                    context: error.0.context,
                    job: error.0.job,
                };
                io.retries.insert(project_id.clone(), pending);
                let message = "Le worker Motion est indisponible; relancez l’opération.".to_owned();
                io.failures.insert(project_id.clone(), message.clone());
                if self.shell.project_id == project_id {
                    self.workspaces.motion_workspace.error = Some(message);
                }
                io.worker_tx = None;
                io.worker_rx = None;
            }
        }
    }

    fn start_motion_file_dialog(&mut self, ctx: &egui::Context, kind: MotionFileDialogKind) {
        self.activate_motion_io_project();
        if self
            .workspaces
            .motion_io
            .dialogs
            .iter()
            .any(|dialog| dialog.context.project_id == self.shell.project_id)
        {
            self.workspaces.motion_workspace.error = Some(
                "Un sélecteur de fichiers Motion est déjà ouvert; fermez-le ou annulez-le avant d’en ouvrir un autre.".to_owned(),
            );
            return;
        }
        let io = &mut self.workspaces.motion_io;
        io.next_id = io.next_id.wrapping_add(1).max(1);
        let context = MotionIoContext {
            id: io.next_id,
            project_id: self.shell.project_id.clone(),
            project_generation: io.project_generation,
            snapshot_generation: io.snapshot_generation,
            run_id: String::new(),
            request_id: String::new(),
            artifact_id: String::new(),
        };
        let dialog_kind = kind.clone();
        let future = async move {
            let selected = match dialog_kind {
                MotionFileDialogKind::ImportConfiguration => {
                    rfd::AsyncFileDialog::new()
                        .set_title("Importer une configuration Motion")
                        .add_filter("JSON", &["json"])
                        .pick_file()
                        .await
                }
                MotionFileDialogKind::ImportMedia(media_kind) => {
                    let (title, extensions): (&str, &[&str]) = match media_kind.as_str() {
                        "image" => ("Images", &["png", "jpg", "jpeg", "webp"]),
                        "video" => ("Vidéos", &["mp4", "mov", "webm"]),
                        _ => ("Audio", &["mp3", "wav", "m4a", "flac"]),
                    };
                    rfd::AsyncFileDialog::new()
                        .set_title(format!("Ajouter un média Motion · {title}"))
                        .add_filter(title, extensions)
                        .pick_file()
                        .await
                }
            };
            selected.map(|file| file.path().to_path_buf())
        };
        let receiver =
            super::media_viewer_ui::spawn_ui_future(ctx.clone(), "motion-file-dialog", future);
        match receiver {
            Ok(receiver) => {
                io.dialog_retries.remove(&context.project_id);
                io.status.insert(
                    context.project_id.clone(),
                    "Sélecteur de fichier Motion ouvert…".to_owned(),
                );
                io.dialogs.push(MotionFileDialog {
                    context,
                    kind,
                    receiver,
                });
            }
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(error.clone());
                io.failures.insert(self.shell.project_id.clone(), error);
                io.dialog_retries
                    .insert(self.shell.project_id.clone(), kind);
            }
        }
    }

    fn poll_motion_io(&mut self, ctx: &egui::Context) {
        self.poll_motion_file_dialogs(ctx);
        let mut received = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self.workspaces.motion_io.worker_rx.as_ref() {
            loop {
                match receiver.try_recv() {
                    Ok(reply) => received.push(reply),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.workspaces.motion_io.worker_rx = None;
            self.workspaces.motion_io.worker_tx = None;
            for (_, pending) in std::mem::take(&mut self.workspaces.motion_io.pending) {
                received.push(MotionIoReply {
                    context: pending.context,
                    result: Err(
                        "Le worker Motion s’est arrêté avant de confirmer l’opération.".to_owned(),
                    ),
                });
            }
        }
        for reply in received {
            let pending = self
                .workspaces
                .motion_io
                .pending
                .remove(&reply.context.id)
                .unwrap_or(MotionIoPending {
                    context: reply.context.clone(),
                    job: MotionIoJob::LoadWorkspace {
                        expected_revision: self.workspaces.motion_workspace.expected_revision,
                    },
                });
            self.workspaces
                .motion_io
                .completed
                .push(MotionIoCompletion {
                    context: reply.context,
                    job: pending.job,
                    result: reply.result,
                });
        }
        let completions = std::mem::take(&mut self.workspaces.motion_io.completed);
        for completion in completions {
            let project_id = completion.context.project_id.clone();
            let is_project_current = self.shell.project_id == project_id
                && self.workspaces.motion_io.active_project_id == project_id;
            let is_current = is_project_current
                && self.workspaces.motion_io.project_generation
                    == completion.context.project_generation;
            match completion.result {
                Ok(output) => {
                    let load_error = match &output {
                        MotionIoOutput::WorkspaceLoaded {
                            error: Some(error), ..
                        } => Some(error.clone()),
                        _ => None,
                    };
                    if let Some(error) = load_error {
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(project_id.clone(), error);
                        self.workspaces.motion_io.retries.insert(
                            project_id.clone(),
                            MotionIoPending {
                                context: completion.context.clone(),
                                job: completion.job.clone(),
                            },
                        );
                    }
                    if !self
                        .workspaces
                        .motion_io
                        .pending
                        .values()
                        .any(|pending| pending.context.project_id == project_id)
                    {
                        self.workspaces.motion_io.status.remove(&project_id);
                    }
                    let run_result_for_current_project = is_project_current
                        && matches!(&output, MotionIoOutput::RenderRunProcessed { .. });
                    if is_current || run_result_for_current_project {
                        self.workspaces.motion_workspace.error = None;
                        self.apply_motion_io_output(ctx, completion.context, output);
                    }
                }
                Err(error) => {
                    self.workspaces
                        .motion_io
                        .failures
                        .insert(project_id.clone(), error.clone());
                    self.workspaces.motion_io.retries.insert(
                        project_id.clone(),
                        MotionIoPending {
                            context: completion.context.clone(),
                            job: completion.job,
                        },
                    );
                    if !self
                        .workspaces
                        .motion_io
                        .pending
                        .values()
                        .any(|pending| pending.context.project_id == project_id)
                    {
                        self.workspaces.motion_io.status.remove(&project_id);
                    }
                    if is_current {
                        self.workspaces.motion_workspace.error = Some(error);
                    }
                }
            }
        }
        if self
            .workspaces
            .motion_io
            .pending
            .values()
            .any(|pending| pending.context.project_id == self.shell.project_id)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn poll_motion_file_dialogs(&mut self, ctx: &egui::Context) {
        let mut completed = Vec::new();
        let mut pending = Vec::new();
        for dialog in self.workspaces.motion_io.dialogs.drain(..) {
            match dialog.receiver.try_recv() {
                Ok(path) => completed.push((dialog.context, dialog.kind, path)),
                Err(TryRecvError::Empty) => pending.push(dialog),
                Err(TryRecvError::Disconnected) => {
                    let message =
                        "Le sélecteur de fichiers Motion s’est arrêté sans réponse.".to_owned();
                    self.workspaces
                        .motion_io
                        .failures
                        .insert(dialog.context.project_id.clone(), message.clone());
                    self.workspaces
                        .motion_io
                        .dialog_retries
                        .insert(dialog.context.project_id.clone(), dialog.kind.clone());
                    if self.shell.project_id == dialog.context.project_id {
                        self.workspaces.motion_workspace.error = Some(message);
                    }
                }
            }
        }
        self.workspaces.motion_io.dialogs = pending;
        for (context, kind, path) in completed {
            if self.shell.project_id != context.project_id
                || self.workspaces.motion_io.active_project_id != context.project_id
                || self.workspaces.motion_io.project_generation != context.project_generation
            {
                let message = "Le projet a changé pendant le sélecteur; l’action n’a pas été appliquée. Relancez-la depuis le bon projet.".to_owned();
                self.workspaces
                    .motion_io
                    .failures
                    .insert(context.project_id.clone(), message.clone());
                self.workspaces
                    .motion_io
                    .dialog_retries
                    .insert(context.project_id.clone(), kind);
                if self.shell.project_id == context.project_id {
                    self.workspaces.motion_workspace.error = Some(message);
                }
                continue;
            }
            let Some(path) = path else {
                self.workspaces.motion_io.status.remove(&context.project_id);
                self.workspaces
                    .motion_io
                    .dialog_retries
                    .remove(&context.project_id);
                continue;
            };
            match kind {
                MotionFileDialogKind::ImportConfiguration => self.enqueue_motion_io(
                    ctx,
                    context.project_id,
                    String::new(),
                    String::new(),
                    MotionIoJob::ImportConfiguration { path },
                    "Lecture et validation de la configuration Motion…",
                ),
                MotionFileDialogKind::ImportMedia(media_kind) => {
                    if context.snapshot_generation != self.workspaces.motion_io.snapshot_generation
                    {
                        let message = "Le brouillon Motion a changé pendant le sélecteur; relancez l’ajout du média.".to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(context.project_id, message);
                        continue;
                    }
                    let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
                        let message =
                            "Le brouillon Motion n’est pas chargé; le média n’a pas été importé."
                                .to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(context.project_id, message);
                        continue;
                    };
                    self.enqueue_motion_io(
                        ctx,
                        context.project_id,
                        String::new(),
                        String::new(),
                        MotionIoJob::ImportMedia {
                            path,
                            kind: media_kind,
                            snapshot,
                        },
                        "Copie et enregistrement du média Motion…",
                    );
                }
            }
        }
    }

    fn retry_motion_io(&mut self, ctx: &egui::Context) {
        let project_id = self.shell.project_id.clone();
        if let Some(pending) = self.workspaces.motion_io.retries.remove(&project_id) {
            self.workspaces.motion_io.failures.remove(&project_id);
            let job = match pending.job {
                MotionIoJob::LoadWorkspace { .. } => {
                    let expected_revision = self
                        .project_catalog
                        .projects
                        .iter()
                        .find(|project| project.project_id == project_id)
                        .map(|project| project.current_revision)
                        .unwrap_or(self.workspaces.motion_workspace.expected_revision);
                    MotionIoJob::LoadWorkspace { expected_revision }
                }
                MotionIoJob::PersistSnapshot { .. } => {
                    self.persist_motion_snapshot(ctx);
                    return;
                }
                MotionIoJob::ExportConfiguration { .. } => {
                    let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
                        return;
                    };
                    MotionIoJob::ExportConfiguration {
                        request: crate::motion::MotionExportRequest {
                            schema_version: 1,
                            project_id: project_id.clone(),
                            expected_revision: self.workspaces.motion_workspace.expected_revision,
                            snapshot,
                        },
                    }
                }
                MotionIoJob::PrepareSequenceRequest { request, .. } => {
                    let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
                        return;
                    };
                    let same_snapshot = serde_json::to_value(&snapshot).ok()
                        == serde_json::to_value(&request.snapshot).ok();
                    if !same_snapshot {
                        let message = "Le brouillon a changé depuis cette demande; préparez une nouvelle demande Motion.".to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(project_id, message);
                        return;
                    }
                    let Ok(snapshot_serialized) = serde_json::to_string(&snapshot) else {
                        return;
                    };
                    MotionIoJob::PrepareSequenceRequest {
                        request,
                        snapshot_serialized,
                    }
                }
                MotionIoJob::ImportMedia {
                    path,
                    kind,
                    snapshot,
                } => {
                    let Some(current) = self.workspaces.motion_workspace.snapshot.clone() else {
                        return;
                    };
                    if current.selected_key != snapshot.selected_key {
                        let message = "La séquence active a changé depuis l’import du média; sélectionnez de nouveau le fichier.".to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(project_id, message);
                        self.workspaces.motion_io.dialog_retries.insert(
                            self.shell.project_id.clone(),
                            MotionFileDialogKind::ImportMedia(kind),
                        );
                        return;
                    }
                    MotionIoJob::ImportMedia {
                        path,
                        kind,
                        snapshot: current,
                    }
                }
                MotionIoJob::ValidateSequenceRender { .. } => {
                    let (Some(path), Some(snapshot), Some(preflight)) = (
                        self.workspaces.motion_workspace.request_path.clone(),
                        self.workspaces.motion_workspace.snapshot.as_ref(),
                        self.workspaces.motion_workspace.preflight.clone(),
                    ) else {
                        return;
                    };
                    MotionIoJob::ValidateSequenceRender {
                        path,
                        request_id: self.workspaces.motion_workspace.request_id.clone(),
                        request_sha256: self.workspaces.motion_workspace.request_sha256.clone(),
                        expected_revision: self.workspaces.motion_workspace.expected_revision,
                        snapshot: serde_json::to_value(snapshot).unwrap_or(Value::Null),
                        preflight,
                    }
                }
                MotionIoJob::CopyExportJson { path } => {
                    if self.workspaces.motion_workspace.last_export_path.as_ref() != Some(&path) {
                        let message = "Le résultat Motion a changé; relancez la copie depuis le fichier courant.".to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(project_id, message);
                        return;
                    }
                    MotionIoJob::CopyExportJson { path }
                }
                MotionIoJob::OpenExportFolder { path } => {
                    if self.workspaces.motion_workspace.last_export_path.as_ref() != Some(&path) {
                        let message = "Le résultat Motion a changé; relancez l’ouverture depuis le fichier courant.".to_owned();
                        self.workspaces.motion_workspace.error = Some(message.clone());
                        self.workspaces
                            .motion_io
                            .failures
                            .insert(project_id, message);
                        return;
                    }
                    MotionIoJob::OpenExportFolder { path }
                }
                other => other,
            };
            self.enqueue_motion_io(
                ctx,
                project_id,
                pending.context.run_id,
                pending.context.request_id,
                job,
                "Nouvelle tentative de l’opération Motion…",
            );
            return;
        }
        let Some(dialog) = self.workspaces.motion_io.dialog_retries.remove(&project_id) else {
            return;
        };
        self.workspaces.motion_io.failures.remove(&project_id);
        self.start_motion_file_dialog(ctx, dialog);
    }

    fn apply_motion_io_output(
        &mut self,
        ctx: &egui::Context,
        context: MotionIoContext,
        output: MotionIoOutput,
    ) {
        match output {
            MotionIoOutput::WorkspaceLoaded {
                snapshot,
                request_path,
                request_id,
                request_sha256,
                preflight,
                notice,
                error,
            } => {
                self.workspaces.motion_workspace.snapshot = Some(snapshot);
                self.workspaces.motion_workspace.request_path = request_path;
                self.workspaces.motion_workspace.request_id = request_id;
                self.workspaces.motion_workspace.request_sha256 = request_sha256;
                self.workspaces.motion_workspace.preflight = preflight;
                self.workspaces.motion_workspace.notice = notice;
                self.workspaces.motion_workspace.error = error;
            }
            MotionIoOutput::SnapshotPersisted {
                invalidated_request,
            } => {
                if invalidated_request {
                    self.workspaces.motion_workspace.request_path = None;
                    self.workspaces.motion_workspace.request_id.clear();
                    self.workspaces.motion_workspace.request_sha256.clear();
                    self.workspaces.motion_workspace.preflight = None;
                    self.workspaces.motion_workspace.registered_run_id.clear();
                    if matches!(
                        self.shell.module_action_id.as_str(),
                        "video.motion-sequence-preflight" | "video.motion-sequence-render"
                    ) {
                        self.scripts.plan = None;
                        self.scripts.pending_approval = None;
                    }
                    self.workspaces.motion_workspace.notice = Some(
                        "Le brouillon Motion est enregistré; l’ancien précontrôle a été invalidé. Créez une nouvelle demande avant le rendu.".to_owned(),
                    );
                }
            }
            MotionIoOutput::ConfigurationImported {
                snapshot,
                needs_media_relink,
            } => {
                self.workspaces.motion_workspace.pending_import = Some(snapshot);
                self.workspaces.motion_workspace.notice = Some(if needs_media_relink {
                    "Aperçu prêt. Les noms de médias de l’ancien export web sont conservés; resélectionnez les fichiers locaux avant le rendu.".to_owned()
                } else {
                    "Aperçu de configuration prêt; confirmez pour remplacer le brouillon Motion de ce projet.".to_owned()
                });
            }
            MotionIoOutput::ConfigurationExported(saved) => {
                let path = saved.result_dir.join(&saved.artifact.name);
                self.workspaces.motion_io.last_export_artifact_ids.insert(
                    context.project_id.clone(),
                    saved.artifact.artifact_id.clone(),
                );
                self.workspaces.motion_workspace.last_export_path = Some(path);
                self.workspaces.motion_workspace.notice = Some(format!(
                    "Configuration sauvegardée comme artefact {} · SHA-256 {}.",
                    saved.artifact.artifact_id,
                    &saved.artifact.sha256[..12]
                ));
                self.refresh_operations();
            }
            MotionIoOutput::SequenceRequestPrepared {
                request,
                request_path,
                request_sha256,
            } => {
                if context.snapshot_generation != self.workspaces.motion_io.snapshot_generation {
                    self.workspaces.motion_workspace.notice = Some(
                        "La demande a été enregistrée pour un état antérieur du brouillon; créez une nouvelle demande avec le brouillon courant.".to_owned(),
                    );
                    return;
                }
                if request.project_id != context.project_id {
                    self.workspaces.motion_workspace.error = Some(
                        "La demande Motion enregistrée appartient à un autre projet.".to_owned(),
                    );
                    return;
                }
                self.workspaces.motion_workspace.request_path = Some(request_path.clone());
                self.workspaces.motion_workspace.request_id = request.request_id.clone();
                self.workspaces.motion_workspace.request_sha256 = request_sha256;
                self.workspaces.motion_workspace.preflight = None;
                self.workspaces.motion_workspace.registered_run_id.clear();
                let script_id = "video.motion-sequence-preflight";
                let request_path_text = request_path.display().to_string();
                self.shell.module_action_id = script_id.to_owned();
                self.scripts.selected_id = script_id.to_owned();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path_text.clone());
                self.scripts.plan = None;
                self.workspaces.motion_workspace.notice = Some(
                    "Demande Motion v1 créée et conservée durablement dans agent-inputs. Vérifiez maintenant le précontrôle local.".to_owned(),
                );
                self.send_script_request(
                    "module-action.plan",
                    "plan",
                    json!({
                        "script_id": script_id,
                        "inputs": {"requestPath": request_path_text},
                    }),
                );
            }
            MotionIoOutput::SequenceRenderValidated {
                request,
                request_sha256,
            } => {
                if context.snapshot_generation != self.workspaces.motion_io.snapshot_generation
                    || request.project_id != self.shell.project_id
                    || request.request_id != self.workspaces.motion_workspace.request_id
                    || request_sha256 != self.workspaces.motion_workspace.request_sha256
                {
                    self.workspaces.motion_workspace.error = Some(
                        "Le projet ou la demande Motion a changé pendant la vérification; relancez le précontrôle.".to_owned(),
                    );
                    return;
                }
                let script_id = "video.motion-sequence-render";
                let request_path_text = self
                    .workspaces
                    .motion_workspace
                    .request_path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                self.shell.module_action_id = script_id.to_owned();
                self.scripts.selected_id = script_id.to_owned();
                self.scripts.inputs.clear();
                self.scripts
                    .inputs
                    .insert("requestPath".to_owned(), request_path_text.clone());
                self.scripts.plan = None;
                self.send_script_request(
                    "module-action.plan",
                    "plan",
                    json!({
                        "script_id": script_id,
                        "inputs": {"requestPath": request_path_text},
                    }),
                );
            }
            MotionIoOutput::MediaImported {
                kind: _,
                asset,
                snapshot,
            } => {
                if context.snapshot_generation != self.workspaces.motion_io.snapshot_generation {
                    self.workspaces.motion_workspace.notice = Some(
                        "Le média a été importé, mais le brouillon a changé pendant la copie; le résultat courant a été conservé.".to_owned(),
                    );
                    return;
                }
                self.workspaces.motion_workspace.snapshot = Some(snapshot);
                self.workspaces.motion_io.snapshot_generation = self
                    .workspaces
                    .motion_io
                    .snapshot_generation
                    .wrapping_add(1)
                    .max(1);
                self.workspaces.motion_workspace.notice = Some(format!(
                    "Média copié et brouillon enregistré dans Desktop · {} · SHA-256 {}.",
                    asset.name,
                    &asset.sha256[..12]
                ));
            }
            MotionIoOutput::PreflightRunProcessed {
                request,
                request_sha256,
                preflight,
            } => {
                if context.snapshot_generation == self.workspaces.motion_io.snapshot_generation
                    && self.shell.project_id == context.project_id
                    && self.workspaces.motion_workspace.request_id == request.request_id
                    && self.workspaces.motion_workspace.request_sha256 == request_sha256
                {
                    self.workspaces.motion_workspace.preflight = Some(preflight);
                    self.workspaces.motion_workspace.notice = Some("Précontrôle Motion réussi : demande, médias, runtime, destination et ressources vérifiés.".to_owned());
                }
            }
            MotionIoOutput::RenderRunProcessed {
                run_id,
                project_id,
                result,
                failure_recorded,
                already_registered,
            } => {
                if self.shell.project_id == project_id {
                    if already_registered {
                        self.workspaces.motion_workspace.registered_run_id = run_id;
                    } else {
                        match result {
                            Ok(saved) => {
                                self.workspaces.motion_workspace.registered_run_id =
                                    context.run_id.clone();
                                self.workspaces.motion_workspace.notice = Some(format!(
                                    "WebM vérifié et inscrit dans l’opération {} · SHA-256 {}.",
                                    saved.artifact.artifact_id,
                                    &saved.artifact.sha256[..12]
                                ));
                                self.shell.artifacts.retain(|artifact| {
                                    artifact.artifact_id != saved.artifact.artifact_id
                                });
                                self.shell.artifacts.push(saved.artifact);
                                self.refresh_operations();
                            }
                            Err(error) => {
                                if failure_recorded {
                                    self.workspaces.motion_workspace.registered_run_id = run_id;
                                }
                                self.workspaces.motion_workspace.error = Some(
                                    if failure_recorded {
                                        error
                                    } else {
                                        format!(
                                            "{error} · l’état terminal n’a pas pu être inscrit dans SQLite."
                                        )
                                    },
                                );
                                self.refresh_operations();
                            }
                        }
                    }
                }
                if matches!(
                    self.shell.module_action_id.as_str(),
                    "video.motion-sequence-preflight" | "video.motion-sequence-render"
                ) {
                    self.shell.module_action_id.clear();
                    self.scripts.inputs.clear();
                    self.scripts.plan = None;
                }
            }
            MotionIoOutput::ExportJsonRead(raw) => {
                if !context.artifact_id.is_empty()
                    && self
                        .workspaces
                        .motion_io
                        .last_export_artifact_ids
                        .get(&context.project_id)
                        != Some(&context.artifact_id)
                {
                    self.workspaces.motion_workspace.notice = Some(
                        "Le résultat Motion a changé pendant la lecture; relancez la copie depuis le résultat courant.".to_owned(),
                    );
                    return;
                }
                ctx.copy_text(raw);
                self.workspaces.motion_workspace.notice =
                    Some("JSON Motion copié dans le presse-papiers.".to_owned());
            }
            MotionIoOutput::ExportFolderOpened => {
                if !context.artifact_id.is_empty()
                    && self
                        .workspaces
                        .motion_io
                        .last_export_artifact_ids
                        .get(&context.project_id)
                        != Some(&context.artifact_id)
                {
                    return;
                }
                self.workspaces.motion_workspace.notice =
                    Some("Dossier du résultat Motion ouvert.".to_owned());
            }
        }
    }

    fn motion_io_status_ui(&mut self, ui: &mut egui::Ui) {
        let project_id = self.shell.project_id.clone();
        if let Some(status) = self.workspaces.motion_io.status.get(&project_id) {
            ui.label(status);
        }
        if let Some(error) = self.workspaces.motion_io.failures.get(&project_id).cloned() {
            if self.workspaces.motion_workspace.error.as_deref() != Some(error.as_str()) {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if (self.workspaces.motion_io.retries.contains_key(&project_id)
                || self
                    .workspaces
                    .motion_io
                    .dialog_retries
                    .contains_key(&project_id))
                && ui.button("Réessayer l’opération Motion").clicked()
            {
                self.retry_motion_io(ui.ctx());
            }
        }
    }
}

fn execute_motion_io_job(
    context: &MotionIoContext,
    job: MotionIoJob,
) -> Result<MotionIoOutput, String> {
    match job {
        MotionIoJob::LoadWorkspace { expected_revision } => {
            load_motion_workspace(&context.project_id, expected_revision)
        }
        MotionIoJob::PersistSnapshot {
            serialized,
            request_path,
            request_id,
            request_sha256,
            expected_revision,
        } => persist_motion_snapshot_worker(
            &context.project_id,
            expected_revision,
            &serialized,
            request_path.as_deref(),
            &request_id,
            &request_sha256,
        ),
        MotionIoJob::ImportConfiguration { path } => {
            let bytes =
                read_motion_file_limited(&path, MOTION_CONFIG_MAX_BYTES, "configuration Motion")?;
            let (snapshot, needs_media_relink) =
                crate::motion::import_configuration(&bytes, &context.project_id)?;
            Ok(MotionIoOutput::ConfigurationImported {
                snapshot,
                needs_media_relink,
            })
        }
        MotionIoJob::ExportConfiguration { request } => {
            crate::motion::save_outputs(&request).map(MotionIoOutput::ConfigurationExported)
        }
        MotionIoJob::PrepareSequenceRequest {
            request,
            snapshot_serialized,
        } => prepare_motion_sequence_request_worker(
            &context.project_id,
            request,
            &snapshot_serialized,
        ),
        MotionIoJob::ValidateSequenceRender {
            path,
            request_id,
            request_sha256,
            expected_revision,
            snapshot,
            preflight,
        } => {
            let (request, actual_sha256) =
                crate::motion::read_sequence_render_request(&path.display().to_string())?;
            if request.request_id != request_id
                || actual_sha256 != request_sha256
                || request.project_id != context.project_id
                || request.expected_revision != expected_revision
                || serde_json::to_value(&request.snapshot).ok().as_ref() != Some(&snapshot)
            {
                return Err("Le projet, le brouillon ou la demande a changé depuis le précontrôle; préparez une nouvelle demande.".to_owned());
            }
            crate::motion::validate_sequence_preflight(&request, &actual_sha256, &preflight)?;
            Ok(MotionIoOutput::SequenceRenderValidated {
                request,
                request_sha256: actual_sha256,
            })
        }
        MotionIoJob::ImportMedia {
            path,
            kind,
            mut snapshot,
        } => {
            if snapshot.project_id != context.project_id {
                return Err(
                    "Le brouillon Motion a changé de projet pendant le sélecteur de fichier."
                        .to_owned(),
                );
            }
            let asset = copy_motion_asset(&path, &context.project_id, &kind)?;
            let draft = snapshot
                .selected_draft_mut()
                .ok_or_else(|| "Aucune séquence Motion n’est sélectionnée.".to_owned())?;
            match kind.as_str() {
                "image" => draft.image = Some(asset.clone()),
                "video" => draft.video = Some(asset.clone()),
                _ => draft.audio = Some(asset.clone()),
            }
            snapshot.validate(&context.project_id)?;
            let serialized = serde_json::to_string(&snapshot).map_err(|error| {
                format!("Impossible de sérialiser le brouillon Motion : {error}")
            })?;
            Database::open()?.set_setting_text(
                &format!("motion-snapshot:{}", context.project_id),
                &serialized,
            )?;
            Ok(MotionIoOutput::MediaImported {
                kind,
                asset,
                snapshot,
            })
        }
        MotionIoJob::ProcessPreflightRun { run } => process_motion_preflight_run(&run),
        MotionIoJob::ProcessRenderRun { run, draft_id } => {
            process_motion_render_run(&run, draft_id.as_deref())
        }
        MotionIoJob::CopyExportJson { path } => {
            let bytes = read_motion_file_limited(
                &path,
                MOTION_EXPORT_JSON_MAX_BYTES,
                "artefact JSON Motion",
            )?;
            let raw = String::from_utf8(bytes).map_err(|error| {
                format!("L’artefact Motion n’est pas du texte UTF-8 valide : {error}")
            })?;
            Ok(MotionIoOutput::ExportJsonRead(raw))
        }
        MotionIoJob::OpenExportFolder { path } => {
            let Some(parent) = path.parent() else {
                return Err("Le résultat Motion n’a pas de dossier parent à ouvrir.".to_owned());
            };
            Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|error| format!("Impossible d’ouvrir le dossier du résultat : {error}"))?;
            Ok(MotionIoOutput::ExportFolderOpened)
        }
    }
}

fn load_motion_workspace(
    project_id: &str,
    expected_revision: i64,
) -> Result<MotionIoOutput, String> {
    let mut snapshot = crate::motion::MotionSnapshot::empty(project_id);
    let mut request_path = None;
    let mut request_id = String::new();
    let mut request_sha256 = String::new();
    let mut preflight = None;
    let mut error = None;
    let mut notice = None;
    let mut database = Database::open()?;
    let snapshot_key = format!("motion-snapshot:{project_id}");
    match database.setting_text(&snapshot_key) {
        Ok(Some(raw)) => {
            match serde_json::from_str::<crate::motion::MotionSnapshot>(&raw).and_then(|loaded| {
                loaded.validate(project_id).map_err(|validation| {
                    serde_json::Error::io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        validation,
                    ))
                })?;
                Ok(loaded)
            }) {
                Ok(loaded) => snapshot = loaded,
                Err(load_error) => {
                    error = Some(format!(
                        "Brouillon Motion enregistré illisible : {load_error}"
                    ));
                }
            }
        }
        Ok(None) => {}
        Err(load_error) => return Err(load_error),
    }

    let active_key = format!("motion-sequence-active-request:{project_id}");
    let restored = (|| -> Result<Option<(PathBuf, String, String, Option<Value>)>, String> {
        let Some(raw) = database.setting_text(&active_key)? else {
            return Ok(None);
        };
        let saved: Value = serde_json::from_str(&raw)
            .map_err(|load_error| format!("Marqueur de reprise Motion illisible : {load_error}"))?;
        let path = saved
            .get("requestPath")
            .and_then(Value::as_str)
            .ok_or_else(|| "Marqueur de reprise Motion sans chemin de demande.".to_owned())?;
        let saved_id = saved
            .get("requestId")
            .and_then(Value::as_str)
            .ok_or_else(|| "Marqueur de reprise Motion sans requestId.".to_owned())?;
        let saved_sha256 = saved
            .get("requestSha256")
            .and_then(Value::as_str)
            .ok_or_else(|| "Marqueur de reprise Motion sans empreinte SHA-256.".to_owned())?;
        let (request, actual_sha256) = crate::motion::read_sequence_render_request(path)?;
        if request.project_id != project_id
            || request.expected_revision != expected_revision
            || request.request_id != saved_id
            || actual_sha256 != saved_sha256
            || serde_json::to_value(&request.snapshot).ok() != serde_json::to_value(&snapshot).ok()
        {
            return Err("La demande Motion enregistrée ne correspond plus au projet ou au brouillon actuel; créez une nouvelle demande.".to_owned());
        }
        let preflight_key = format!(
            "motion-sequence-preflight:{}:{}",
            request.project_id, request.request_id
        );
        let preflight = database
            .setting_text(&preflight_key)?
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .filter(|saved_preflight| {
                crate::motion::validate_sequence_preflight(
                    &request,
                    &actual_sha256,
                    saved_preflight,
                )
                .is_ok()
            });
        Ok(Some((
            PathBuf::from(path),
            request.request_id,
            actual_sha256,
            preflight,
        )))
    })();
    match restored {
        Ok(Some((path, id, sha256, saved_preflight))) => {
            request_path = Some(path);
            request_id = id;
            request_sha256 = sha256;
            preflight = saved_preflight;
        }
        Ok(None) => {}
        Err(restore_error) => error = Some(restore_error),
    }
    if error.is_some() {
        notice = Some(
            "L’état du brouillon est chargé; une ancienne demande Motion doit être recréée."
                .to_owned(),
        );
    }
    Ok(MotionIoOutput::WorkspaceLoaded {
        snapshot,
        request_path,
        request_id,
        request_sha256,
        preflight,
        notice,
        error,
    })
}

fn persist_motion_snapshot_worker(
    project_id: &str,
    expected_revision: i64,
    serialized: &str,
    request_path: Option<&std::path::Path>,
    request_id: &str,
    request_sha256: &str,
) -> Result<MotionIoOutput, String> {
    let mut database = Database::open()?;
    database.set_setting_text(&format!("motion-snapshot:{project_id}"), serialized)?;
    let Some(request_path) = request_path else {
        return Ok(MotionIoOutput::SnapshotPersisted {
            invalidated_request: false,
        });
    };
    let current_snapshot: Value = serde_json::from_str(serialized)
        .map_err(|error| format!("Brouillon Motion sérialisé invalide : {error}"))?;
    let still_matches =
        crate::motion::read_sequence_render_request(&request_path.display().to_string())
            .ok()
            .and_then(|(request, actual_sha256)| {
                Some(
                    request.project_id == project_id
                        && request.request_id == request_id
                        && actual_sha256 == request_sha256
                        && request.expected_revision == expected_revision
                        && serde_json::to_value(request.snapshot).ok()? == current_snapshot,
                )
            })
            .unwrap_or(false);
    if still_matches {
        return Ok(MotionIoOutput::SnapshotPersisted {
            invalidated_request: false,
        });
    }
    database.set_setting_text(&format!("motion-sequence-active-request:{project_id}"), "")?;
    Ok(MotionIoOutput::SnapshotPersisted {
        invalidated_request: true,
    })
}

fn prepare_motion_sequence_request_worker(
    project_id: &str,
    request: crate::motion::MotionSequenceRenderRequest,
    snapshot_serialized: &str,
) -> Result<MotionIoOutput, String> {
    crate::motion::validate_sequence_render_request(&request)?;
    if request.project_id != project_id {
        return Err("La demande Motion appartient à un autre projet.".to_owned());
    }
    let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
        return Err("Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de préparer le rendu Motion.".to_owned());
    };
    let request_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("agent-inputs");
    std::fs::create_dir_all(&request_dir)
        .map_err(|error| format!("Impossible de créer agent-inputs : {error}"))?;
    let metadata = std::fs::symlink_metadata(&request_dir)
        .map_err(|error| format!("Impossible de contrôler agent-inputs : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("agent-inputs doit être un dossier local ordinaire.".to_owned());
    }
    let request_path = request_dir.join(format!("motion-sequence-{}.json", request.request_id));
    let serialized = serde_json::to_vec_pretty(&request)
        .map_err(|error| format!("Impossible de sérialiser la demande Motion : {error}"))?;
    if serialized.len() > 4 * 1024 * 1024 {
        return Err("La demande Motion dépasse 4 Mio.".to_owned());
    }
    Database::open()?.set_setting_text(
        &format!("motion-snapshot:{project_id}"),
        snapshot_serialized,
    )?;
    let expected_snapshot = serde_json::to_value(&request).ok();
    let mut request_sha256 = format!("{:x}", Sha256::digest(&serialized));
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&request_path)
    {
        Ok(file) => Some(file),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let (existing, existing_sha256) =
                crate::motion::read_sequence_render_request(&request_path.display().to_string())?;
            if serde_json::to_value(existing).ok() != expected_snapshot {
                return Err(
                    "Un fichier de demande Motion différent existe déjà à l’emplacement calculé."
                        .to_owned(),
                );
            }
            request_sha256 = existing_sha256;
            None
        }
        Err(error) => {
            return Err(format!(
                "Impossible de créer le fichier de demande Motion : {error}"
            ));
        }
    };
    if let Some(mut file) = file.take() {
        if let Err(error) = file.write_all(&serialized).and_then(|_| file.sync_all()) {
            drop(file);
            let cleanup = std::fs::remove_file(&request_path).err();
            return Err(match cleanup {
                Some(cleanup) => format!(
                    "Écriture de la demande Motion incomplète : {error}; le fichier partiel n’a pas pu être supprimé : {cleanup}"
                ),
                None => format!("Écriture de la demande Motion incomplète : {error}"),
            });
        }
    }
    let active_request = json!({
        "requestPath": request_path.display().to_string(),
        "requestId": request.request_id,
        "requestSha256": request_sha256,
    });
    let saved = serde_json::to_string(&active_request)
        .map_err(|error| error.to_string())
        .and_then(|active| {
            Database::open()?.set_setting_text(
                &format!("motion-sequence-active-request:{project_id}"),
                &active,
            )
        });
    if let Err(error) = saved {
        let cleanup = std::fs::remove_file(&request_path).err();
        return Err(match cleanup {
            Some(cleanup) => format!(
                "La demande Motion n’a pas pu être reprise : {error}; fichier conservé à {} ({cleanup})",
                request_path.display()
            ),
            None => format!("La demande Motion n’a pas pu être reprise : {error}"),
        });
    }
    Ok(MotionIoOutput::SequenceRequestPrepared {
        request,
        request_path,
        request_sha256,
    })
}

fn process_motion_preflight_run(run: &Value) -> Result<MotionIoOutput, String> {
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status != "completed" {
        return Err(run
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Le précontrôle Motion a échoué.")
            .to_owned());
    }
    let run_project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let request_path = run
        .pointer("/inputs/requestPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let preflight = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            entry
                .get("message")
                .and_then(Value::as_str)
                .and_then(|line| serde_json::from_str::<Value>(line).ok())
        })
        .ok_or_else(|| "Le précontrôle Motion s’est terminé sans reçu JSON.".to_owned())?;
    let (request, request_sha256) = crate::motion::read_sequence_render_request(request_path)?;
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    if run_project_id.is_empty() || request.project_id != run_project_id || run_id.is_empty() {
        return Err("Le précontrôle Motion appartient à un autre projet ou run.".to_owned());
    }
    crate::motion::validate_sequence_preflight(&request, &request_sha256, &preflight)?;
    let serialized = serde_json::to_string(&preflight)
        .map_err(|error| format!("Impossible d’enregistrer le précontrôle Motion : {error}"))?;
    let key = format!(
        "motion-sequence-preflight:{}:{}",
        request.project_id, request.request_id
    );
    Database::open()?
        .set_setting_text(&key, &serialized)
        .map_err(|error| {
            format!("Le précontrôle Motion a réussi mais n’a pas pu être conservé : {error}")
        })?;
    Ok(MotionIoOutput::PreflightRunProcessed {
        request,
        request_sha256,
        preflight,
    })
}

fn process_motion_render_run(
    run: &Value,
    draft_id: Option<&str>,
) -> Result<MotionIoOutput, String> {
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if project_id.is_empty()
        || project_id == "desktop-global"
        || run_id.is_empty()
        || run_id.len() > 150
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err(
            "Identité de run Motion invalide; son résultat ne peut pas être inscrit.".to_owned(),
        );
    }
    let operation_id = format!("motion-sequence-render-{run_id}");
    if Database::open()?.has_operation(&operation_id, &project_id, "motion")? {
        return Ok(MotionIoOutput::RenderRunProcessed {
            run_id,
            project_id,
            result: Err("Ce run Motion est déjà inscrit dans SQLite.".to_owned()),
            failure_recorded: true,
            already_registered: true,
        });
    }

    let request_path = run
        .pointer("/inputs/requestPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let request_result = crate::motion::read_sequence_render_request(request_path);
    let request_for_failure = request_result
        .as_ref()
        .ok()
        .map(|(request, _)| request.clone());
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let result = if status == "completed" {
        request_result
            .clone()
            .and_then(|(request, request_sha256)| {
                if request.project_id != project_id {
                    return Err(
                        "Le reçu Motion appartient à un autre projet que l’exécution Desktop."
                            .to_owned(),
                    );
                }
                let preflight_key = format!(
                    "motion-sequence-preflight:{}:{}",
                    request.project_id, request.request_id
                );
                let preflight = Database::open()
                    .and_then(|database| database.setting_text(&preflight_key))?
                    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
                    .ok_or_else(|| {
                        "Le précontrôle approuvé Motion est absent; relancez le précontrôle."
                            .to_owned()
                    })?;
                let receipt = run
                    .get("logs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .rev()
                    .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                    .find_map(|entry| {
                        entry
                            .get("message")
                            .and_then(Value::as_str)
                            .and_then(|line| serde_json::from_str::<Value>(line).ok())
                    })
                    .ok_or_else(|| {
                        "Le renderer Motion s’est terminé sans reçu WebM JSON.".to_owned()
                    })?;
                let expected_resources = run.get("resources").ok_or_else(|| {
                    "Le plan de ressources enregistré pour ce rendu Motion est absent.".to_owned()
                })?;
                crate::motion::save_sequence_render_receipt(
                    &request,
                    &request_sha256,
                    &preflight,
                    &receipt,
                    expected_resources,
                    &run_id,
                    run.get("startedAt").and_then(super::parse_run_timestamp_ms),
                    run.get("completedAt")
                        .and_then(super::parse_run_timestamp_ms),
                )
            })
    } else {
        Err(run
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Le rendu Motion a échoué ou a été annulé.")
            .to_owned())
    };

    let mut failure_recorded = false;
    if let Err(reason) = &result {
        let created_at = run
            .get("createdAt")
            .and_then(super::parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at = run.get("startedAt").and_then(super::parse_run_timestamp_ms);
        let completed_at = run
            .get("completedAt")
            .and_then(super::parse_run_timestamp_ms);
        let operation = OperationRecord {
            operation_id,
            project_id: project_id.clone(),
            draft_id: draft_id.map(str::to_owned),
            tool_id: "motion".to_owned(),
            status: if status == "cancelled" {
                "cancelled"
            } else {
                "failed"
            }
            .to_owned(),
            settings: json!({
                "action": "render-sequences-webm",
                "format": request_for_failure.as_ref().map(|request| request.snapshot.format.as_str()),
                "sceneKeys": request_for_failure.as_ref().map(|request| if request.snapshot.active_view == "montage" { request.snapshot.montage.clone() } else { vec![request.snapshot.selected_key.clone()] }),
            }),
            inputs: json!({
                "requestId": request_for_failure.as_ref().map(|request| request.request_id.as_str()),
                "expectedRevision": request_for_failure.as_ref().map(|request| request.expected_revision),
                "requestPath": run.pointer("/inputs/requestPath"),
            }),
            outputs: json!({}),
            error: Some(reason.clone()),
            created_at_ms: created_at,
            started_at_ms: started_at,
            completed_at_ms: completed_at,
            duration_ms: started_at
                .zip(completed_at)
                .map(|(start, end)| end.saturating_sub(start).max(0)),
        };
        if let Err(error) =
            Database::open().and_then(|mut database| database.save_operation_record(&operation))
        {
            return Err(format!("{reason} · l’échec SQLite : {error}"));
        }
        failure_recorded = true;
    }
    Ok(MotionIoOutput::RenderRunProcessed {
        run_id,
        project_id,
        result,
        failure_recorded,
        already_registered: false,
    })
}

impl TrackContentApp {
    fn render_motion_mode_controls(
        ui: &mut egui::Ui,
        snapshot: &mut crate::motion::MotionSnapshot,
        persist: &mut bool,
    ) {
        if ui.button("Preset pro · Maison 5 s").clicked() {
            let _ = snapshot.select("house-5s-pro");
            snapshot.format = "9:16".to_owned();
            snapshot.montage = vec!["house-5s-pro".to_owned()];
            snapshot.active_view = "editor".to_owned();
            *persist = true;
        }
        if ui
            .selectable_label(snapshot.active_view == "editor", "Éditeur de séquence")
            .clicked()
        {
            snapshot.active_view = "editor".to_owned();
            *persist = true;
        }
        if ui
            .selectable_label(
                snapshot.active_view == "montage",
                format!("Montage · {}", snapshot.montage.len()),
            )
            .clicked()
        {
            snapshot.active_view = "montage".to_owned();
            *persist = true;
        }
    }

    fn render_motion_format_and_config_controls(
        ui: &mut egui::Ui,
        snapshot: &mut crate::motion::MotionSnapshot,
        persist: &mut bool,
        do_import: &mut bool,
        do_export: &mut bool,
    ) {
        egui::ComboBox::from_id_salt("motion-format")
            .selected_text(&snapshot.format)
            .show_ui(ui, |ui| {
                for format in &crate::motion::catalog().formats {
                    if ui
                        .selectable_value(&mut snapshot.format, format.clone(), format)
                        .changed()
                    {
                        *persist = true;
                    }
                }
            });
        if ui.button("Importer une configuration").clicked() {
            *do_import = true;
        }
        if ui.button("Exporter la configuration").clicked() {
            *do_export = true;
        }
    }

    fn render_motion_webm_control(
        ui: &mut egui::Ui,
        snapshot: &crate::motion::MotionSnapshot,
        project_id: &str,
        do_prepare_sequence_request: &mut bool,
    ) {
        if ui
            .add_enabled(
                snapshot.validate(project_id).is_ok(),
                egui::Button::new("Préparer un rendu WebM…"),
            )
            .clicked()
        {
            *do_prepare_sequence_request = true;
        }
    }

    fn render_motion_library_panel(
        ui: &mut egui::Ui,
        search: &mut String,
        snapshot: &mut crate::motion::MotionSnapshot,
        list_max_height: f32,
    ) -> bool {
        let catalog = crate::motion::catalog();
        let mut persist = false;
        ui.heading(format!("Bibliothèque · {}", catalog.sequences.len()));
        persist |= ui
            .add_sized(
                [ui.available_width(), 30.0],
                egui::TextEdit::singleline(search).hint_text("Rechercher une animation"),
            )
            .changed();

        let query = search.trim().to_lowercase();
        let families: Vec<String> = catalog
            .sequences
            .iter()
            .map(|item| item.family.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut visible_count = 0;
        egui::ScrollArea::vertical()
            .id_salt("motion-sequence-library")
            .max_height(list_max_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for family in &families {
                    let matches: Vec<_> = catalog
                        .sequences
                        .iter()
                        .filter(|sequence| sequence.family == *family)
                        .filter(|sequence| {
                            query.is_empty()
                                || format!(
                                    "{} {} {}",
                                    sequence.title, sequence.family, sequence.description
                                )
                                .to_lowercase()
                                .contains(&query)
                        })
                        .collect();
                    if matches.is_empty() {
                        continue;
                    }
                    ui.add_space(3.0);
                    ui.strong(family);
                    for sequence in matches {
                        visible_count += 1;
                        if ui
                            .selectable_label(
                                snapshot.selected_key == sequence.key,
                                &sequence.title,
                            )
                            .clicked()
                        {
                            let _ = snapshot.select(&sequence.key);
                            persist = true;
                        }
                    }
                }
                if visible_count == 0 {
                    ui.label("Aucune animation trouvée.");
                }
            });
        ui.small(format!("{visible_count} séquence(s) affichée(s)"));
        persist
    }

    fn render_motion_empty_preview(ui: &mut egui::Ui, format: &str) {
        ui.heading("Aperçu");
        ui.small(format!("Format {format}"));

        let available_width = ui.available_width().max(1.0);
        let stage_height = (available_width * 0.34).clamp(260.0, 300.0);
        let (stage_rect, _) = ui.allocate_exact_size(
            egui::vec2(available_width, stage_height),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(stage_rect);
        painter.rect_filled(stage_rect, 8.0, ui.visuals().faint_bg_color);

        let ratio = match format {
            "16:9" => 16.0 / 9.0,
            "1:1" => 1.0,
            _ => 9.0 / 16.0,
        };
        let bounds = stage_rect.shrink(10.0);
        let frame_height = bounds.height().min(bounds.width() / ratio);
        let frame_width = frame_height * ratio;
        let frame = egui::Rect::from_center_size(
            stage_rect.center(),
            egui::vec2(frame_width, frame_height),
        );
        painter.rect_filled(frame, 6.0, ui.visuals().window_fill());
        painter.rect_stroke(
            frame,
            egui::CornerRadius::same(6),
            ui.visuals().widgets.noninteractive.bg_stroke,
            egui::StrokeKind::Inside,
        );

        let badge = egui::Rect::from_center_size(
            frame.center() - egui::vec2(0.0, 42.0),
            egui::vec2(32.0, 32.0),
        );
        painter.rect_stroke(
            badge,
            egui::CornerRadius::same(6),
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            "+",
            egui::FontId::proportional(22.0),
            ui.visuals().weak_text_color(),
        );
        painter.text(
            frame.center() + egui::vec2(0.0, 3.0),
            egui::Align2::CENTER_CENTER,
            "Aucune séquence active",
            egui::FontId::proportional(13.0),
            ui.visuals().text_color(),
        );
        painter.text(
            frame.center() + egui::vec2(0.0, 30.0),
            egui::Align2::CENTER_CENTER,
            "Recherchez dans la bibliothèque\npuis choisissez l’une des 53 animations.",
            egui::FontId::proportional(10.0),
            ui.visuals().weak_text_color(),
        );
    }

    fn render_motion_montage(
        ui: &mut egui::Ui,
        snapshot: &mut crate::motion::MotionSnapshot,
        persist: &mut bool,
    ) {
        ui.heading("Montage de séquences");
        let montage_items = snapshot.montage.clone();
        ui.horizontal_wrapped(|ui| {
            for (index, key) in montage_items.iter().enumerate() {
                if let Some(sequence) = crate::motion::sequence(key) {
                    let title = sequence.title.clone();
                    let duration = snapshot
                        .drafts
                        .get(key)
                        .map(|draft| draft.duration)
                        .unwrap_or(sequence.duration);
                    let item_label = format!("{:02} · {} · {:.1} s", index + 1, title, duration);
                    let item_key = key.clone();
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        if ui.button(item_label).clicked() {
                            let _ = snapshot.select(&item_key);
                            snapshot.active_view = "editor".to_owned();
                            *persist = true;
                        }
                        ui.horizontal(|ui| {
                            if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() {
                                snapshot.montage.swap(index, index - 1);
                                *persist = true;
                            }
                            if ui
                                .add_enabled(
                                    index + 1 < snapshot.montage.len(),
                                    egui::Button::new("↓"),
                                )
                                .clicked()
                            {
                                snapshot.montage.swap(index, index + 1);
                                *persist = true;
                            }
                            if ui
                                .add_enabled(
                                    snapshot.montage.len() > 1,
                                    egui::Button::new("Retirer"),
                                )
                                .clicked()
                            {
                                snapshot.montage.remove(index);
                                *persist = true;
                            }
                        });
                    });
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Ajouter la séquence sélectionnée au montage")
                .clicked()
                && !snapshot.selected_key.is_empty()
                && snapshot.montage.len() < 100
            {
                snapshot.montage.push(snapshot.selected_key.clone());
                *persist = true;
            }
            ui.label(format!(
                "Durée totale : {:.1} s",
                snapshot
                    .montage
                    .iter()
                    .map(|key| snapshot
                        .drafts
                        .get(key)
                        .map(|draft| draft.duration)
                        .or_else(|| crate::motion::sequence(key).map(|item| item.duration))
                        .unwrap_or_default())
                    .sum::<f32>()
            ));
        });
    }

    fn render_motion_editor_preview(
        ui: &mut egui::Ui,
        playing_since: &mut Option<Instant>,
        preview_progress: &mut f32,
        snapshot: &mut crate::motion::MotionSnapshot,
        persist: &mut bool,
    ) {
        let Some(sequence) = snapshot.selected_sequence().cloned() else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                Self::render_motion_empty_preview(ui, &snapshot.format);
            });
            return;
        };

        let selected_key = snapshot.selected_key.clone();
        let snapshot_format = snapshot.format.clone();
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Ajouter au montage").clicked() && snapshot.montage.len() < 100 {
                snapshot.montage.push(selected_key.clone());
                *persist = true;
            }
            if ui.button("Lire / rejouer").clicked() {
                *preview_progress = 0.0;
                *playing_since = Some(Instant::now());
            }
            if playing_since.is_some() {
                if ui.button("Pause").clicked() {
                    *playing_since = None;
                }
            } else if *preview_progress < 1.0
                && *preview_progress > 0.0
                && ui.button("Reprendre").clicked()
            {
                let duration = snapshot
                    .selected_draft()
                    .map(|draft| draft.duration as f64)
                    .unwrap_or(3.0)
                    .max(0.1);
                *playing_since = Instant::now()
                    .checked_sub(Duration::from_secs_f64(duration * *preview_progress as f64));
            }
            ui.label(format!(
                "Scène : {} · {:.1} s",
                sequence.title,
                snapshot
                    .selected_draft()
                    .map(|draft| draft.duration)
                    .unwrap_or(sequence.duration)
            ));
        });

        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Aperçu");
                ui.small(format!("Format {snapshot_format}"));
            });
            if let Some(draft) = snapshot.selected_draft() {
                paint_motion_preview(ui, &sequence, draft, &snapshot_format, *preview_progress);
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "Style {}/6 · mouvement {} · intensité {}%",
                        draft.style_variant, draft.animation_mode, draft.intensity
                    ));
                    ui.label("Aperçu egui des textes, couleurs, format et timing; la composition spécialisée de chaque WebM reste à porter.");
                });
            }
        });
    }

    fn render_motion_content_settings(
        ui: &mut egui::Ui,
        sequence: &crate::motion::MotionSequence,
        draft: &mut crate::motion::MotionSceneDraft,
        persist: &mut bool,
        pick_media: &mut Option<&'static str>,
    ) {
        ui.heading("Contenu et médias");
        for (key, label, multiline) in crate::motion::sequence_fields(&sequence.key) {
            let value = draft.values.entry(key.to_owned()).or_default();
            ui.label(label);
            if multiline {
                *persist |= ui
                    .add_sized(
                        [ui.available_width(), 64.0],
                        egui::TextEdit::multiline(value),
                    )
                    .changed();
            } else {
                *persist |= ui.text_edit_singleline(value).changed();
            }
        }
        if sequence.key == "house-5s-pro"
            && ui
                .button(format!(
                    "{} vidéo réelle (5 s)",
                    draft
                        .video
                        .as_ref()
                        .map(|asset| asset.name.as_str())
                        .unwrap_or("Choisir vidéo")
                ))
                .clicked()
        {
            *pick_media = Some("video");
        }
        if matches!(
            sequence.key.as_str(),
            "house-5s-pro"
                | "image-markers"
                | "before-after"
                | "split-image-text"
                | "card-neon"
                | "card-soft"
        ) && ui
            .button(format!(
                "{}",
                draft
                    .image
                    .as_ref()
                    .map(|asset| format!("Image · {}", asset.name))
                    .unwrap_or_else(|| "Ajouter une image".to_owned())
            ))
            .clicked()
        {
            *pick_media = Some("image");
        }
        if ui
            .button(format!(
                "{}",
                draft
                    .audio
                    .as_ref()
                    .map(|asset| format!("Audio · {}", asset.name))
                    .unwrap_or_else(|| "Ajouter une piste audio".to_owned())
            ))
            .clicked()
        {
            *pick_media = Some("audio");
        }
    }

    fn render_motion_style_settings(
        ui: &mut egui::Ui,
        sequence: &crate::motion::MotionSequence,
        draft: &mut crate::motion::MotionSceneDraft,
        persist: &mut bool,
    ) {
        ui.heading("Style et timing");
        ui.horizontal_wrapped(|ui| {
            ui.label("Variante");
            for variant in 1..=6 {
                if ui
                    .selectable_value(&mut draft.style_variant, variant, variant.to_string())
                    .changed()
                {
                    *persist = true;
                }
            }
        });
        egui::ComboBox::from_id_salt("motion-palette")
            .selected_text(&crate::motion::catalog().palettes[draft.palette_index].name)
            .show_ui(ui, |ui| {
                for (index, palette) in crate::motion::catalog().palettes.iter().enumerate() {
                    if ui
                        .selectable_value(&mut draft.palette_index, index, &palette.name)
                        .changed()
                    {
                        draft.background_color = palette.background.clone();
                        draft.accent_color = palette.colors[0].clone();
                        draft.secondary_color = palette.colors[3].clone();
                        *persist = true;
                    }
                }
            });
        egui::ComboBox::from_id_salt("motion-font")
            .selected_text(&draft.font)
            .show_ui(ui, |ui| {
                for font in &crate::motion::catalog().fonts {
                    if ui
                        .selectable_value(&mut draft.font, font.clone(), font)
                        .changed()
                    {
                        *persist = true;
                    }
                }
            });
        egui::ComboBox::from_id_salt("motion-background-mode")
            .selected_text(&draft.background_mode)
            .show_ui(ui, |ui| {
                for mode in &crate::motion::catalog().background_modes {
                    if ui
                        .selectable_value(&mut draft.background_mode, mode.clone(), mode)
                        .changed()
                    {
                        draft.transparent = mode == "transparent";
                        *persist = true;
                    }
                }
            });
        egui::ComboBox::from_id_salt("motion-animation-mode")
            .selected_text(&draft.animation_mode)
            .show_ui(ui, |ui| {
                for mode in &crate::motion::catalog().animation_modes {
                    if ui
                        .selectable_value(&mut draft.animation_mode, mode.clone(), mode)
                        .changed()
                    {
                        *persist = true;
                    }
                }
            });
        ui.horizontal(|ui| {
            ui.label("Fond");
            let mut color =
                parse_hex_color(&draft.background_color).unwrap_or(egui::Color32::BLACK);
            if ui.color_edit_button_srgba(&mut color).changed() {
                draft.background_color =
                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                *persist = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Accent");
            let mut color = parse_hex_color(&draft.accent_color).unwrap_or(egui::Color32::WHITE);
            if ui.color_edit_button_srgba(&mut color).changed() {
                draft.accent_color =
                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                *persist = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Secondaire");
            let mut color = parse_hex_color(&draft.secondary_color).unwrap_or(egui::Color32::WHITE);
            if ui.color_edit_button_srgba(&mut color).changed() {
                draft.secondary_color =
                    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                *persist = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Durée");
            *persist |= ui
                .add(egui::Slider::new(&mut draft.duration, 1.0..=8.0).suffix(" s"))
                .changed();
        });
        ui.horizontal(|ui| {
            ui.label("Intensité");
            *persist |= ui
                .add(egui::Slider::new(&mut draft.intensity, 10..=100).suffix("%"))
                .changed();
        });
        *persist |= ui
            .checkbox(&mut draft.transparent, "Exporter avec fond transparent")
            .changed();
        if draft.transparent {
            draft.background_mode = "transparent".to_owned();
        }
        if ui
            .button("Réinitialiser les réglages de cette scène")
            .clicked()
        {
            *draft = crate::motion::MotionSceneDraft::for_sequence(sequence);
            *persist = true;
        }
    }

    fn render_motion_settings_panel(
        ui: &mut egui::Ui,
        sequence: &crate::motion::MotionSequence,
        snapshot: &mut crate::motion::MotionSnapshot,
        persist: &mut bool,
        pick_media: &mut Option<&'static str>,
    ) {
        let Some(draft) = snapshot.selected_draft_mut() else {
            return;
        };
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading("Réglages de la séquence");
            if ui.available_width() >= 720.0 {
                ui.columns(2, |columns| {
                    columns[0].group(|ui| {
                        Self::render_motion_content_settings(
                            ui, sequence, draft, persist, pick_media,
                        );
                    });
                    columns[1].group(|ui| {
                        Self::render_motion_style_settings(ui, sequence, draft, persist);
                    });
                });
            } else {
                Self::render_motion_content_settings(ui, sequence, draft, persist, pick_media);
                ui.separator();
                Self::render_motion_style_settings(ui, sequence, draft, persist);
            }
        });
    }

    fn ensure_motion_workspace_loaded(&mut self, ctx: &egui::Context) {
        self.activate_motion_io_project();
        if self.workspaces.motion_workspace.loaded_project_id == self.shell.project_id {
            return;
        }
        self.workspaces.motion_workspace.loaded_project_id = self.shell.project_id.clone();
        self.workspaces.motion_workspace.pending_import = None;
        self.workspaces.motion_workspace.error = None;
        self.workspaces.motion_workspace.notice = None;
        self.workspaces.motion_workspace.last_export_path = None;
        self.workspaces.motion_workspace.request_path = None;
        self.workspaces.motion_workspace.request_id.clear();
        self.workspaces.motion_workspace.request_sha256.clear();
        self.workspaces.motion_workspace.preflight = None;
        self.workspaces.motion_workspace.registered_run_id.clear();
        self.workspaces.motion_workspace.playing_since = None;
        self.workspaces.motion_workspace.preview_progress = 0.0;
        if self.shell.project_id.is_empty() {
            self.workspaces.motion_workspace.expected_revision = 0;
            self.workspaces.motion_workspace.snapshot =
                Some(crate::motion::MotionSnapshot::empty(""));
            return;
        }
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.workspaces.motion_workspace.expected_revision = 0;
            self.workspaces.motion_workspace.snapshot =
                Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id));
            self.workspaces.motion_workspace.error = Some(
                "Le projet natif actif n’est pas chargé dans la bibliothèque Desktop.".to_owned(),
            );
            return;
        };
        let expected_revision = project.current_revision;
        self.workspaces.motion_workspace.expected_revision = expected_revision;
        self.workspaces.motion_workspace.snapshot =
            Some(crate::motion::MotionSnapshot::empty(&self.shell.project_id));
        self.enqueue_motion_io(
            ctx,
            self.shell.project_id.clone(),
            String::new(),
            String::new(),
            MotionIoJob::LoadWorkspace { expected_revision },
            "Chargement du brouillon Motion depuis SQLite…",
        );
    }

    fn persist_motion_snapshot(&mut self, ctx: &egui::Context) {
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.as_ref() else {
            return;
        };
        if let Err(error) = snapshot.validate(&self.shell.project_id) {
            self.workspaces.motion_workspace.error = Some(error);
            return;
        }
        let serialized = match serde_json::to_string(snapshot) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(format!(
                    "Impossible de sérialiser le brouillon Motion : {error}"
                ));
                return;
            }
        };
        {
            let io = &mut self.workspaces.motion_io;
            io.snapshot_generation = io.snapshot_generation.wrapping_add(1).max(1);
        }
        self.enqueue_motion_io(
            ctx,
            self.shell.project_id.clone(),
            String::new(),
            self.workspaces.motion_workspace.request_id.clone(),
            MotionIoJob::PersistSnapshot {
                serialized,
                request_path: self.workspaces.motion_workspace.request_path.clone(),
                request_id: self.workspaces.motion_workspace.request_id.clone(),
                request_sha256: self.workspaces.motion_workspace.request_sha256.clone(),
                expected_revision: self.workspaces.motion_workspace.expected_revision,
            },
            "Enregistrement durable du brouillon Motion…",
        );
    }

    fn import_motion_configuration(&mut self, ctx: &egui::Context) {
        self.start_motion_file_dialog(ctx, MotionFileDialogKind::ImportConfiguration);
    }

    fn export_motion_configuration(&mut self, ctx: &egui::Context) {
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
            return;
        };
        let request = crate::motion::MotionExportRequest {
            schema_version: 1,
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_workspace.expected_revision,
            snapshot,
        };
        self.enqueue_motion_io(
            ctx,
            self.shell.project_id.clone(),
            String::new(),
            String::new(),
            MotionIoJob::ExportConfiguration { request },
            "Export et enregistrement de la configuration Motion…",
        );
    }

    fn prepare_motion_sequence_request(&mut self, ctx: &egui::Context) {
        self.workspaces.motion_workspace.error = None;
        let Some(snapshot) = self.workspaces.motion_workspace.snapshot.clone() else {
            self.workspaces.motion_workspace.error =
                Some("Le brouillon Motion n’est pas chargé.".to_owned());
            return;
        };
        if self.shell.project_id.trim().is_empty() {
            self.workspaces.motion_workspace.error =
                Some("Sélectionnez un projet natif avant de préparer un rendu Motion.".to_owned());
            return;
        }
        let request = crate::motion::MotionSequenceRenderRequest {
            format: "track-content-motion-sequence-render-v1".to_owned(),
            schema_version: 1,
            request_id: uuid::Uuid::new_v4().to_string(),
            project_id: self.shell.project_id.clone(),
            expected_revision: self.workspaces.motion_workspace.expected_revision,
            snapshot,
        };
        let snapshot_serialized = match serde_json::to_string(&request.snapshot) {
            Ok(serialized) => serialized,
            Err(error) => {
                self.workspaces.motion_workspace.error = Some(format!(
                    "Impossible de sérialiser le brouillon Motion : {error}"
                ));
                return;
            }
        };
        self.workspaces.motion_io.snapshot_generation = self
            .workspaces
            .motion_io
            .snapshot_generation
            .wrapping_add(1)
            .max(1);
        self.enqueue_motion_io(
            ctx,
            self.shell.project_id.clone(),
            String::new(),
            request.request_id.clone(),
            MotionIoJob::PrepareSequenceRequest {
                request,
                snapshot_serialized,
            },
            "Enregistrement du brouillon et préparation durable de la demande Motion…",
        );
    }

    fn prepare_motion_sequence_render_action(&mut self, ctx: &egui::Context) {
        let Some(request_path) = self.workspaces.motion_workspace.request_path.clone() else {
            self.workspaces.motion_workspace.error = Some(
                "Créez une nouvelle demande Motion et terminez son précontrôle avant le rendu."
                    .to_owned(),
            );
            return;
        };
        let current_snapshot = self
            .workspaces
            .motion_workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| serde_json::to_value(snapshot).ok());
        if self.workspaces.motion_workspace.preflight.is_none() {
            self.workspaces.motion_workspace.error =
                Some("Le précontrôle Motion doit réussir avant de préparer le rendu.".to_owned());
            return;
        }
        let Some(current_snapshot) = current_snapshot else {
            self.workspaces.motion_workspace.error =
                Some("Le brouillon Motion n’est pas chargé.".to_owned());
            return;
        };
        let request_id = self.workspaces.motion_workspace.request_id.clone();
        let request_sha256 = self.workspaces.motion_workspace.request_sha256.clone();
        let expected_revision = self.workspaces.motion_workspace.expected_revision;
        let Some(preflight) = self.workspaces.motion_workspace.preflight.clone() else {
            return;
        };
        self.enqueue_motion_io(
            ctx,
            self.shell.project_id.clone(),
            String::new(),
            request_id.clone(),
            MotionIoJob::ValidateSequenceRender {
                path: request_path,
                request_id,
                request_sha256,
                expected_revision,
                snapshot: current_snapshot,
                preflight,
            },
            "Vérification du reçu Motion avant d’envoyer le rendu…",
        );
    }

    pub(super) fn process_motion_sequence_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "video.motion-sequence-preflight" | "video.motion-sequence-render"
        ) {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let duplicate_pending = self
            .workspaces
            .motion_io
            .pending
            .values()
            .any(|pending| pending.context.run_id == run_id && !run_id.is_empty())
            || self
                .workspaces
                .motion_io
                .retries
                .get(&run_project_id)
                .is_some_and(|pending| pending.context.run_id == run_id);
        if duplicate_pending {
            return;
        }
        let context = self
            .workspaces
            .motion_io
            .ui_context
            .clone()
            .unwrap_or_default();
        if script_id == "video.motion-sequence-preflight" {
            if status != "completed" {
                if self.shell.project_id == run_project_id {
                    self.workspaces.motion_workspace.preflight = None;
                    self.workspaces.motion_workspace.error = Some(
                        run.get("error")
                            .and_then(Value::as_str)
                            .unwrap_or("Le précontrôle Motion a échoué.")
                            .to_owned(),
                    );
                }
                return;
            }
            let request_id = if self.shell.project_id == run_project_id {
                self.workspaces.motion_workspace.request_id.clone()
            } else {
                String::new()
            };
            self.enqueue_motion_io(
                &context,
                run_project_id,
                run_id,
                request_id,
                MotionIoJob::ProcessPreflightRun { run: run.clone() },
                "Validation et conservation du précontrôle Motion…",
            );
            return;
        }
        if run_id.is_empty() || self.workspaces.motion_workspace.registered_run_id == run_id {
            return;
        }
        let draft_id = self.draft_id_if_project(&run_project_id).map(str::to_owned);
        self.enqueue_motion_io(
            &context,
            run_project_id,
            run_id,
            String::new(),
            MotionIoJob::ProcessRenderRun {
                run: run.clone(),
                draft_id,
            },
            "Vérification et inscription du résultat Motion…",
        );
        if matches!(
            self.shell.module_action_id.as_str(),
            "video.motion-sequence-preflight" | "video.motion-sequence-render"
        ) {
            self.shell.module_action_id.clear();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
        }
    }
    fn import_motion_media(&mut self, ctx: &egui::Context, kind: &str) {
        self.start_motion_file_dialog(ctx, MotionFileDialogKind::ImportMedia(kind.to_owned()));
    }
    pub(super) fn tick_motion_preview(&mut self, ctx: &egui::Context) {
        let Some(started) = self.workspaces.motion_workspace.playing_since else {
            return;
        };
        let duration = self
            .workspaces
            .motion_workspace
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.selected_draft())
            .map(|draft| draft.duration as f64)
            .unwrap_or(1.0)
            .max(0.1);
        let elapsed = started.elapsed().as_secs_f64();
        self.workspaces.motion_workspace.preview_progress =
            (elapsed / duration).clamp(0.0, 1.0) as f32;
        if elapsed >= duration {
            self.workspaces.motion_workspace.playing_since = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn motion_workspace_mode_switcher(&mut self, ui: &mut egui::Ui) {
        static TEMPLATE_COUNT: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        let sequence_count = crate::motion::catalog().sequences.len();
        let template_count = TEMPLATE_COUNT.get_or_init(|| {
            crate::motion_templates::templates()
                .ok()
                .map(|templates| templates.len())
        });
        let template_label = template_count
            .map(|count| format!("Templates vidéo · {count}"))
            .unwrap_or_else(|| "Templates vidéo · indisponibles".to_owned());
        let mut templates_active = self.workspaces.motion_template_workspace.active;
        ui.horizontal_wrapped(|ui| {
            ui.heading("Motion");
            ui.selectable_value(
                &mut templates_active,
                false,
                format!("Séquences · {sequence_count}"),
            );
            ui.selectable_value(&mut templates_active, true, template_label);
        });
        self.workspaces.motion_template_workspace.active = templates_active;
    }

    pub(super) fn motion_module_screen(&mut self, ui: &mut egui::Ui) {
        self.motion_workspace_mode_switcher(ui);
        if self.workspaces.motion_template_workspace.active {
            self.motion_templates_screen(ui);
            return;
        }
        let ui_context = ui.ctx().clone();
        self.workspaces.motion_io.ui_context = Some(ui_context.clone());
        self.ensure_motion_workspace_loaded(&ui_context);
        self.poll_motion_io(&ui_context);
        let project_id = self.shell.project_id.clone();
        let draft_id = self.shell.draft_id.clone();
        let mut persist = false;
        let mut do_export = false;
        let mut do_import = false;
        let mut do_prepare_sequence_request = false;
        let mut do_prepare_sequence_render = false;
        let mut confirm_import = false;
        let mut cancel_import = false;
        let mut pick_media: Option<&'static str> = None;
        let mut copy_export: Option<PathBuf> = None;
        let mut open_export_folder: Option<PathBuf> = None;
        ui.label("Éditeur natif · brouillon isolé par projectId · 53 séquences · médias conservés dans Desktop");
        let has_active_project = self
            .project_catalog
            .projects
            .iter()
            .any(|project| project.project_id == project_id);
        if !has_active_project {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new("CONTEXTE REQUIS")
                        .small()
                        .color(crate::ui_theme::warning(ui)),
                );
                ui.heading("Aucun projet Motion actif");
                ui.label(
                    "Les séquences et le brouillon Motion sont enregistrés séparément pour chaque projet. Aucun projet n’est sélectionné.",
                );
                if ui.button("Choisir un projet natif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            return;
        }
        ui.small(format!(
            "projectId : {} · draftId CapCut : {}",
            project_id,
            if draft_id.is_empty() {
                "aucun"
            } else {
                draft_id.as_str()
            }
        ));
        let workspace_load_pending = self.workspaces.motion_io.pending.values().any(|pending| {
            pending.context.project_id == project_id
                && matches!(&pending.job, MotionIoJob::LoadWorkspace { .. })
        });
        let workspace_load_failed = self
            .workspaces
            .motion_io
            .retries
            .get(&project_id)
            .is_some_and(|pending| matches!(&pending.job, MotionIoJob::LoadWorkspace { .. }));
        if workspace_load_pending || workspace_load_failed {
            ui.label(
                "Le brouillon Motion reste en lecture seule jusqu’à la fin du chargement SQLite.",
            );
            self.motion_io_status_ui(ui);
            return;
        }
        self.motion_io_status_ui(ui);
        let workspace = &mut self.workspaces.motion_workspace;
        if let Some(error) = &workspace.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &workspace.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(path) = workspace.last_export_path.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!("Dernier résultat : {}", path.display()));
                if ui.button("Copier le JSON").clicked() {
                    copy_export = Some(path.clone());
                }
                if ui.button("Ouvrir le dossier du résultat").clicked() {
                    open_export_folder = Some(path.clone());
                }
            });
        }
        let Some(snapshot) = workspace.snapshot.as_mut() else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le brouillon Motion n’a pas pu être chargé.",
            );
            return;
        };
        let compact_layout = ui.available_width() < 760.0;
        if compact_layout {
            ui.horizontal_wrapped(|ui| {
                Self::render_motion_mode_controls(ui, snapshot, &mut persist);
            });
            ui.horizontal_wrapped(|ui| {
                Self::render_motion_format_and_config_controls(
                    ui,
                    snapshot,
                    &mut persist,
                    &mut do_import,
                    &mut do_export,
                );
            });
            ui.horizontal_wrapped(|ui| {
                Self::render_motion_webm_control(
                    ui,
                    snapshot,
                    &project_id,
                    &mut do_prepare_sequence_request,
                );
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                Self::render_motion_mode_controls(ui, snapshot, &mut persist);
                Self::render_motion_format_and_config_controls(
                    ui,
                    snapshot,
                    &mut persist,
                    &mut do_import,
                    &mut do_export,
                );
                Self::render_motion_webm_control(
                    ui,
                    snapshot,
                    &project_id,
                    &mut do_prepare_sequence_request,
                );
            });
        }
        if let Some(preflight) = workspace.preflight.as_ref() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Précontrôle du rendu WebM");
                let scenes = preflight
                    .get("scene_keys")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" · ")
                    })
                    .unwrap_or_else(|| "Séquences inconnues".to_owned());
                ui.label(format!(
                    "{} · {} × {} · {} fps · {:.2} s",
                    scenes,
                    preflight.get("width").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("height").and_then(Value::as_u64).unwrap_or(0),
                    preflight.get("fps").and_then(Value::as_u64).unwrap_or(0),
                    preflight
                        .get("duration_seconds")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                ));
                if let Some(disk) = preflight.get("disk") {
                    ui.small(format!(
                        "Disque : {} Mio libres · estimation {} Mio",
                        disk.get("available_mib")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        disk.get("required_free_mib")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                    ));
                }
                if ui.button("Préparer le plan de rendu WebM…").clicked() {
                    do_prepare_sequence_render = true;
                }
            });
        }
        if compact_layout {
            let sequence_count = crate::motion::catalog().sequences.len();
            egui::CollapsingHeader::new(format!("Bibliothèque · {sequence_count}"))
                .id_salt("motion-library-compact")
                .default_open(false)
                .show(ui, |ui| {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        persist |= Self::render_motion_library_panel(
                            ui,
                            &mut workspace.search,
                            snapshot,
                            235.0,
                        );
                    });
                });
        }

        if compact_layout {
            if snapshot.active_view == "montage" {
                Self::render_motion_montage(ui, snapshot, &mut persist);
            } else {
                Self::render_motion_editor_preview(
                    ui,
                    &mut workspace.playing_since,
                    &mut workspace.preview_progress,
                    snapshot,
                    &mut persist,
                );
            }
        } else {
            let total_width = ui.available_width();
            let sidebar_width = (total_width * 0.25).clamp(244.0, 270.0);
            let item_spacing = ui.spacing().item_spacing.x;
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(sidebar_width, 360.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |library_ui| {
                        crate::ui_theme::workspace_panel(library_ui, |panel| {
                            panel.set_min_height(335.0);
                            persist |= Self::render_motion_library_panel(
                                panel,
                                &mut workspace.search,
                                snapshot,
                                235.0,
                            );
                        });
                    },
                );
                let main_width = (total_width - sidebar_width - item_spacing).max(250.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(main_width, 360.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |main_ui| {
                        if snapshot.active_view == "montage" {
                            Self::render_motion_montage(main_ui, snapshot, &mut persist);
                        } else {
                            Self::render_motion_editor_preview(
                                main_ui,
                                &mut workspace.playing_since,
                                &mut workspace.preview_progress,
                                snapshot,
                                &mut persist,
                            );
                        }
                    },
                );
            });
        }

        if snapshot.active_view == "editor" {
            if let Some(sequence) = snapshot.selected_sequence().cloned() {
                Self::render_motion_settings_panel(
                    ui,
                    &sequence,
                    snapshot,
                    &mut persist,
                    &mut pick_media,
                );
            } else {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.heading("Réglages de la séquence");
                        ui.separator();
                        ui.small("Sélectionnez une animation pour afficher ses réglages.");
                        ui.small("Aucune séquence sélectionnée");
                    });
                });
            }
        }
        let pending_import_preview = workspace.pending_import.clone();
        if let Some(snapshot) = pending_import_preview.as_ref() {
            ui.separator();
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu de l’import");
                ui.label(format!(
                    "Projet {} · séquence {} · format {} · {} entrée(s) de montage",
                    snapshot.project_id,
                    snapshot
                        .selected_sequence()
                        .map(|item| item.title.as_str())
                        .unwrap_or("aucune"),
                    snapshot.format,
                    snapshot.montage.len()
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button("Confirmer et remplacer le brouillon courant")
                        .clicked()
                    {
                        confirm_import = true;
                    }
                    if ui.button("Annuler").clicked() {
                        cancel_import = true;
                    }
                });
            });
        }
        if cancel_import {
            workspace.pending_import = None;
        }
        let imported_snapshot = if confirm_import {
            workspace.pending_import.take()
        } else {
            None
        };
        let _ = workspace;
        if let Some(path) = copy_export {
            self.enqueue_motion_io(
                &ui_context,
                project_id.clone(),
                String::new(),
                String::new(),
                MotionIoJob::CopyExportJson { path },
                "Lecture du JSON Motion pour le presse-papiers…",
            );
        }
        if let Some(path) = open_export_folder {
            self.enqueue_motion_io(
                &ui_context,
                project_id.clone(),
                String::new(),
                String::new(),
                MotionIoJob::OpenExportFolder { path },
                "Ouverture du dossier de résultat Motion…",
            );
        }
        if persist {
            self.persist_motion_snapshot(&ui_context);
        }
        if do_import {
            self.import_motion_configuration(&ui_context);
        }
        if do_export {
            self.export_motion_configuration(&ui_context);
        }
        if do_prepare_sequence_request {
            self.prepare_motion_sequence_request(&ui_context);
        }
        if do_prepare_sequence_render {
            self.prepare_motion_sequence_render_action(&ui_context);
        }
        if let Some(imported) = imported_snapshot {
            self.workspaces.motion_workspace.snapshot = Some(imported);
            self.persist_motion_snapshot(&ui_context);
            self.workspaces.motion_workspace.notice = Some(
                "Configuration importée; enregistrement durable en cours pour ce projet."
                    .to_owned(),
            );
        }
        if let Some(kind) = pick_media {
            self.import_motion_media(&ui_context, kind);
        }
        ui.separator();
        ui.small("Les 53 séquences Motion disposent d’un précontrôle et d’un rendu WebM HyperFrames approuvé, avec validation du reçu et historique SQLite. Les 123 templates HyperFrames sont disponibles dans leur écran dédié; les commandes d’overlay restent accessibles ci-dessous.");
        self.render_module_action_shortcuts(ui, "motion");
    }
}
