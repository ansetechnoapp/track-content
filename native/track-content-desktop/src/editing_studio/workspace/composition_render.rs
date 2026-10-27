use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::Duration,
};

use eframe::egui;
use serde_json::{Value, json};

use super::Workspace;
use crate::editing_studio::{Composition, Version};

pub struct CompositionRenderState {
    pub status: Option<CompositionRenderStatus>,
    receiver: Option<Receiver<RenderWorkerEvent>>,
    command_sender: Option<Sender<Value>>,
    manifest_path: Option<PathBuf>,
    raw_path: Option<PathBuf>,
    output_path: Option<PathBuf>,
    report_path: Option<PathBuf>,
    worker_report_path: Option<PathBuf>,
    composition: Option<Composition>,
    preview_spec: Option<PreviewSpec>,
    preview_edit_revision: Option<u64>,
    cancelled: Option<Arc<AtomicBool>>,
    pending_full_render: Option<QueuedCompositionSnapshot>,
}

#[derive(Clone, Debug, Default)]
pub struct CompositionRenderStatus {
    pub run_id: String,
    pub running: bool,
    pub progress: f32,
    pub message: String,
    pub error: Option<String>,
    pub completed_version: Option<Version>,
    cancel_requested: bool,
}

enum RenderWorkerEvent {
    Ready,
    Progress(String),
    Finished(Result<RenderWorkerResult, String>),
}

#[derive(Clone, Debug)]
struct PreviewSpec {
    desktop_session_id: String,
    start_us: i64,
    end_us: i64,
    frame_times_us: Vec<i64>,
}

#[derive(Clone, Debug)]
struct QueuedCompositionSnapshot {
    project_id: String,
    composition_id: String,
    revision: u64,
    edit_revision: u64,
}

impl QueuedCompositionSnapshot {
    fn matches(
        &self,
        project_id: &str,
        composition_id: &str,
        revision: u64,
        edit_revision: u64,
    ) -> bool {
        self.project_id == project_id
            && self.composition_id == composition_id
            && self.revision == revision
            && self.edit_revision == edit_revision
    }

    fn matches_workspace(&self, workspace: &Workspace) -> bool {
        workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| {
                !workspace.composition.dirty
                    && !workspace.composition.saving
                    && !workspace.composition.loading
                    && composition.project_id == workspace.project_id
                    && self.matches(
                        &workspace.project_id,
                        &composition.composition_id,
                        composition.revision,
                        workspace.composition.edit_revision(),
                    )
            })
    }
}

#[derive(Clone, Debug)]
enum RenderWorkerResult {
    Published(Version),
    Preview,
}

#[derive(Clone, Debug)]
struct PreviewHandle {
    pub run_id: String,
    pub report_path: PathBuf,
}

impl Default for CompositionRenderState {
    fn default() -> Self {
        Self {
            status: None,
            receiver: None,
            command_sender: None,
            manifest_path: None,
            raw_path: None,
            output_path: None,
            report_path: None,
            worker_report_path: None,
            composition: None,
            preview_spec: None,
            preview_edit_revision: None,
            cancelled: None,
            pending_full_render: None,
        }
    }
}

impl CompositionRenderState {
    pub fn running(&self) -> bool {
        self.pending_full_render.is_some()
            || self.status.as_ref().is_some_and(|status| status.running)
    }

    pub fn has_pending_full_render(&self) -> bool {
        self.pending_full_render.is_some()
    }

    fn queue_full_render(&mut self, snapshot: QueuedCompositionSnapshot) -> Result<(), String> {
        if self.running() {
            return Err("Un rendu est déjà en cours dans ce Studio.".into());
        }
        self.pending_full_render = Some(snapshot);
        self.status = Some(CompositionRenderStatus {
            message: "Ouverture de la surface Outils web pour le rendu…".into(),
            ..CompositionRenderStatus::default()
        });
        Ok(())
    }

    pub fn set_start_error(&mut self, error: String) {
        self.pending_full_render = None;
        self.status = Some(CompositionRenderStatus {
            message: "Le rendu n’a pas démarré.".into(),
            error: Some(error),
            ..CompositionRenderStatus::default()
        });
    }

    pub fn start(&mut self, workspace: &mut Workspace) -> Result<(), String> {
        self.start_with_preview(workspace, None).map(|_| ())
    }

    pub fn start_queued_full_render(&mut self, workspace: &mut Workspace) -> Result<bool, String> {
        let Some(snapshot) = self.pending_full_render.take() else {
            return Ok(false);
        };
        if !snapshot.matches_workspace(workspace) {
            let error = "Le projet ou le montage a changé avant le démarrage du rendu; le rendu a été annulé.";
            self.set_start_error(error.into());
            return Err(error.into());
        }
        self.status = None;
        self.start(workspace)?;
        Ok(true)
    }

    fn start_preview(
        &mut self,
        workspace: &mut Workspace,
        desktop_session_id: &str,
        start_us: i64,
        end_us: i64,
        frame_times_us: Vec<i64>,
    ) -> Result<PreviewHandle, String> {
        let preview = PreviewSpec {
            desktop_session_id: desktop_session_id.to_owned(),
            start_us,
            end_us,
            frame_times_us,
        };
        let handle = self.start_with_preview(workspace, Some(preview))?;
        handle.ok_or("Le moteur n’a pas préparé le rendu d’aperçu demandé.".into())
    }

    fn start_with_preview(
        &mut self,
        workspace: &mut Workspace,
        preview_spec: Option<PreviewSpec>,
    ) -> Result<Option<PreviewHandle>, String> {
        if self.running() {
            return Err("Un rendu est déjà en cours dans ce Studio.".into());
        }
        let composition = workspace
            .composition
            .active
            .clone()
            .ok_or("Crée ou sélectionne un montage avant de le rendre.")?;
        if composition.project_id != workspace.project_id || workspace.project_id.is_empty() {
            return Err("Le montage actif n’appartient pas au projet actuellement ouvert.".into());
        }
        if composition.revision == 0 || workspace.composition.dirty || workspace.composition.saving
        {
            return Err(
                "Enregistre le montage et attends la confirmation avant de lancer le rendu.".into(),
            );
        }
        if workspace.composition.loading {
            return Err("Attends la fin du chargement du montage avant de le rendre.".into());
        }
        if workspace.composition.media_import_pending() {
            return Err("Attends la fin de l’import du média avant de rendre le montage.".into());
        }
        composition.validate()?;
        validate_render_limits(&composition)?;
        if let Some(preview) = &preview_spec {
            validate_preview_range(&composition, preview)?;
        }
        if composition.video_clips.is_empty()
            && composition.image_clips.is_empty()
            && composition.text_clips.is_empty()
        {
            return Err("Ajoute une image, une vidéo ou un titre avant de lancer le rendu.".into());
        }
        let preview_edit_revision = preview_spec
            .as_ref()
            .map(|_| workspace.composition.edit_revision());

        let run_id = uuid::Uuid::new_v4().to_string();
        let desktop = crate::desktop_data::root()?;
        let render_root = desktop.join("editing-studio");
        let composition_root = render_root
            .join(safe_component(&composition.project_id)?)
            .join("compositions")
            .join(safe_component(&composition.composition_id)?);
        let output_dir = if preview_spec.is_some() {
            composition_root.join("previews").join(&run_id)
        } else {
            composition_root.join("exports")
        };
        std::fs::create_dir_all(&output_dir)
            .map_err(|error| format!("Impossible de préparer le dossier des rendus : {error}"))?;
        std::fs::create_dir_all(&composition_root)
            .map_err(|error| format!("Impossible de préparer le dossier du montage : {error}"))?;

        let stem = safe_file_stem(&composition.name);
        let suffix = &run_id[..8];
        let manifest_path = output_dir.join(format!(".{run_id}.manifest.json"));
        let raw_path = output_dir.join(format!(".{run_id}.ivf"));
        let output_path = if preview_spec.is_some() {
            output_dir.join("preview.mp4")
        } else {
            output_dir.join(format!("{stem}-{suffix}.mp4"))
        };
        let report_path = if preview_spec.is_some() {
            output_dir.join("report.json")
        } else {
            output_dir.join(format!("{stem}-{suffix}.render.json"))
        };
        let worker_report_path = if preview_spec.is_some() {
            output_dir.join(format!(".{run_id}.worker-report.json"))
        } else {
            report_path.clone()
        };
        let manifest = serde_json::to_vec(&composition)
            .map_err(|error| format!("Impossible de préparer le manifeste du rendu : {error}"))?;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&manifest_path)
            .and_then(|mut file| file.write_all(&manifest))
            .map_err(|error| {
                format!("Impossible d’enregistrer le manifeste temporaire du rendu : {error}")
            })?;

        #[cfg(not(windows))]
        {
            let _ = std::fs::remove_file(&manifest_path);
            return Err("Le rendu WebGL 2/WebCodecs dans la surface CEF Outils web est disponible dans l’application Desktop Windows.".into());
        }

        #[cfg(windows)]
        {
            let executable = match std::env::current_exe() {
                Ok(path) => path,
                Err(error) => {
                    let _ = std::fs::remove_file(&manifest_path);
                    return Err(format!(
                        "Impossible de localiser l’application Desktop : {error}"
                    ));
                }
            };
            let root = match crate::script_bridge::distribution_root(&executable) {
                Ok(root) => root,
                Err(error) => {
                    let _ = std::fs::remove_file(&manifest_path);
                    return Err(error);
                }
            };
            let runner = root.join("tools/studio-composition-render.mjs");
            if !runner.is_file() {
                let _ = std::fs::remove_file(&manifest_path);
                return Err(format!(
                    "Le moteur de rendu du Studio est absent : {}.",
                    runner.display()
                ));
            }
            let node = root.join("runtime/node.exe");
            let node = if node.is_file() {
                node
            } else if cfg!(debug_assertions) {
                PathBuf::from("node")
            } else {
                let _ = std::fs::remove_file(&manifest_path);
                return Err("Le runtime Node.js embarqué du Studio est absent du paquet.".into());
            };
            let (event_sender, receiver) = mpsc::channel();
            let (command_sender, command_receiver) = mpsc::channel();
            let cancelled = Arc::new(AtomicBool::new(false));
            let worker_cancelled = Arc::clone(&cancelled);
            let worker_desktop = desktop.clone();
            let worker_root = root.clone();
            let worker_runner = runner.clone();
            let worker_node = node.clone();
            let worker_manifest = manifest_path.clone();
            let worker_raw = raw_path.clone();
            let worker_output = output_path.clone();
            let worker_report = worker_report_path.clone();
            let worker_project = composition.project_id.clone();
            let worker_name = composition.name.clone();
            let worker_run_id = run_id.clone();
            let worker_preview = preview_spec.clone();
            let worker_executable = executable.clone();
            let spawn_result = thread::Builder::new()
                .name("studio-composition-render".into())
                .spawn(move || {
                    supervise_render(
                        worker_node,
                        worker_runner,
                        worker_root,
                        worker_desktop,
                        worker_executable,
                        worker_manifest,
                        worker_raw,
                        worker_output,
                        worker_report,
                        worker_run_id,
                        worker_project,
                        worker_name,
                        worker_preview,
                        worker_cancelled,
                        command_receiver,
                        event_sender,
                    );
                });
            if let Err(error) = spawn_result {
                let _ = std::fs::remove_file(&manifest_path);
                return Err(format!("Impossible de lancer le moteur de rendu : {error}"));
            }
            self.status = Some(CompositionRenderStatus {
                run_id: run_id.clone(),
                running: true,
                progress: 0.0,
                message: "Préparation du rendu et réservation des ressources…".into(),
                error: None,
                completed_version: None,
                cancel_requested: false,
            });
            self.receiver = Some(receiver);
            self.command_sender = Some(command_sender);
            self.manifest_path = Some(manifest_path);
            self.raw_path = Some(raw_path);
            self.output_path = Some(output_path);
            self.report_path = Some(report_path.clone());
            self.worker_report_path = Some(worker_report_path);
            self.composition = Some(composition);
            self.preview_spec = preview_spec.clone();
            self.preview_edit_revision = preview_edit_revision;
            self.cancelled = Some(cancelled);
            Ok(preview_spec.map(|_| PreviewHandle {
                run_id,
                report_path,
            }))
        }
    }

    pub fn cancel(&mut self) {
        if self.pending_full_render.take().is_some() {
            self.status = Some(CompositionRenderStatus {
                message: "Rendu annulé.".into(),
                ..CompositionRenderStatus::default()
            });
            return;
        }
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        if status.cancel_requested {
            return;
        }
        status.cancel_requested = true;
        status.message = "Annulation du rendu…".into();
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
    }

    fn abort_with_error(&mut self, error: String) {
        let Some(status) = self.status.as_mut().filter(|status| status.running) else {
            return;
        };
        status.error = Some(error);
        status.message = "Le rendu s’interrompt après une erreur…".into();
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
        if let Some(sender) = &self.command_sender {
            let _ = sender.send(json!({"type":"cancel"}));
        }
    }

    fn publish_preview_report(&self) -> Result<(), String> {
        let (Some(worker_path), Some(public_path)) =
            (self.worker_report_path.as_ref(), self.report_path.as_ref())
        else {
            return Err("Le reçu du preview n’a pas de destination vérifiée.".into());
        };
        let bytes = std::fs::read(worker_path)
            .map_err(|error| format!("Reçu interne du preview inaccessible : {error}"))?;
        let run_id = self
            .status
            .as_ref()
            .map(|status| status.run_id.as_str())
            .unwrap_or("preview");
        let temporary_path = public_path.with_file_name(format!(".{run_id}.publish.tmp"));
        let result = (|| {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary_path)
                .map_err(|error| format!("Impossible de préparer le reçu du preview : {error}"))?;
            file.write_all(&bytes)
                .and_then(|_| file.sync_all())
                .map_err(|error| format!("Impossible d’écrire le reçu du preview : {error}"))?;
            std::fs::rename(&temporary_path, public_path).map_err(|error| {
                format!("Impossible de publier le reçu validé du preview : {error}")
            })
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary_path);
        }
        result
    }

    fn write_preview_failure(&self, message: &str) {
        let (Some(preview), Some(composition), Some(path)) = (
            self.preview_spec.as_ref(),
            self.composition.as_ref(),
            self.report_path.as_ref(),
        ) else {
            return;
        };
        let report = json!({
            "status": if message == "Rendu annulé." { "cancelled" } else { "error" },
            "runId": self.status.as_ref().map(|status| status.run_id.as_str()),
            "projectId": composition.project_id,
            "compositionId": composition.composition_id,
            "compositionRevision": composition.revision,
            "requestedRange": {"startUs": preview.start_us, "endUs": preview.end_us},
            "error": message,
        });
        if let Ok(bytes) = serde_json::to_vec_pretty(&report) {
            let _ = std::fs::write(path, bytes);
        }
    }

    fn preview_stale_reason(&self, workspace: &Workspace) -> Option<String> {
        if self.preview_spec.is_none() {
            return None;
        }
        let (Some(started), Some(started_edit_revision)) =
            (self.composition.as_ref(), self.preview_edit_revision)
        else {
            return Some("le snapshot initial du preview est absent".into());
        };
        let Some(current) = workspace.composition.active.as_ref() else {
            return Some("la composition active a disparu".into());
        };
        let current_edit_revision = workspace.composition.edit_revision();
        if preview_snapshot_is_current(
            started,
            started_edit_revision,
            &workspace.project_id,
            Some(current),
            current_edit_revision,
            workspace.composition.dirty,
            workspace.composition.saving,
            workspace.composition.loading,
        ) {
            return None;
        }
        if workspace.composition.dirty {
            return Some("la composition est devenue modifiée localement".into());
        }
        if workspace.composition.saving {
            return Some("une sauvegarde de composition est en cours".into());
        }
        if workspace.composition.loading {
            return Some("un chargement de composition est en cours".into());
        }
        if started.project_id != workspace.project_id || started.project_id != current.project_id {
            return Some(format!(
                "le projet actif a changé ({} → {})",
                started.project_id, workspace.project_id
            ));
        }
        if started.composition_id != current.composition_id {
            return Some(format!(
                "la composition active a changé ({} → {})",
                started.composition_id, current.composition_id
            ));
        }
        if started.revision != current.revision {
            return Some(format!(
                "la révision persistée a changé ({} → {})",
                started.revision, current.revision
            ));
        }
        if started_edit_revision != current_edit_revision {
            return Some(format!(
                "la génération d’édition a changé ({started_edit_revision} → {current_edit_revision})"
            ));
        }
        Some("l’état actif ne correspond pas au snapshot initial".into())
    }

    pub fn poll(&mut self, workspace: &mut Workspace, ctx: &egui::Context) {
        if self.running()
            && let Some(reason) = self.preview_stale_reason(workspace)
        {
            self.abort_with_error(format!(
                "La composition a changé pendant le preview; son résultat est invalidé : {reason}."
            ));
        }
        if self.receiver.is_none() {
            return;
        }
        loop {
            let next = self.receiver.as_ref().map(Receiver::try_recv);
            match next {
                Some(Ok(RenderWorkerEvent::Ready)) => {
                    if let Some(status) = self.status.as_mut() {
                        status.message = "Rendu PixiJS dans la surface CEF Outils web…".into();
                    }
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Progress(message))) => {
                    if let Some(status) = self.status.as_mut() {
                        status.message = message;
                        status.progress = status.progress.max(0.97);
                    }
                    ctx.request_repaint();
                }
                Some(Ok(RenderWorkerEvent::Finished(mut result))) => {
                    if matches!(&result, Ok(RenderWorkerResult::Preview)) {
                        if let Some(reason) = self.preview_stale_reason(workspace) {
                            result = Err(format!(
                                "La composition a changé pendant le preview; son résultat est invalidé : {reason}."
                            ));
                        } else if let Err(error) = self.publish_preview_report() {
                            result = Err(error);
                        }
                    }
                    let is_preview = self.preview_spec.is_some();
                    self.receiver = None;
                    self.command_sender = None;
                    self.cancelled = None;
                    if let Some(path) = self.manifest_path.take() {
                        let _ = std::fs::remove_file(path);
                    }
                    if let Err(error) = &result {
                        if let Some(path) = self.raw_path.take() {
                            let _ = std::fs::remove_file(path);
                        }
                        if let Some(path) = self.output_path.as_ref() {
                            let _ = std::fs::remove_file(path);
                        }
                        if self.preview_spec.is_none()
                            && let Some(path) = self.report_path.as_ref()
                        {
                            let _ = std::fs::remove_file(path);
                        }
                        let reported_error = self
                            .status
                            .as_ref()
                            .and_then(|status| status.error.as_deref())
                            .unwrap_or(error);
                        self.write_preview_failure(reported_error);
                        if let Some(status) = self.status.as_mut() {
                            status.running = false;
                            if status.cancel_requested {
                                status.message = "Rendu annulé.".into();
                                status.error = None;
                            } else {
                                status.message = "Le rendu a échoué.".into();
                                status.error.get_or_insert_with(|| error.clone());
                            }
                        }
                    } else if let Ok(result) = result {
                        if let Some(status) = self.status.as_mut() {
                            status.running = false;
                            status.progress = 1.0;
                            status.error = None;
                            match result {
                                RenderWorkerResult::Published(version) => {
                                    status.message =
                                        "Rendu vérifié et ajouté à la bibliothèque Rendus.".into();
                                    status.completed_version = Some(version);
                                    workspace.notice = Some(
                                        "Le rendu a été vérifié et ajouté à la bibliothèque Rendus.".into(),
                                    );
                                    workspace.refresh(true);
                                }
                                RenderWorkerResult::Preview => {
                                    status.message =
                                        "Aperçu ciblé vérifié et prêt dans le dossier du projet."
                                            .into();
                                    workspace.notice = Some(status.message.clone());
                                }
                            }
                        }
                    }
                    if is_preview && let Some(path) = self.worker_report_path.as_ref() {
                        let _ = std::fs::remove_file(path);
                    }
                    self.output_path = None;
                    self.report_path = None;
                    self.worker_report_path = None;
                    self.raw_path = None;
                    self.composition = None;
                    self.preview_spec = None;
                    self.preview_edit_revision = None;
                    ctx.request_repaint();
                    return;
                }
                Some(Err(TryRecvError::Disconnected)) | None => {
                    self.receiver = None;
                    self.write_preview_failure("Le superviseur du rendu s’est interrompu.");
                    if let Some(path) = self.worker_report_path.take() {
                        if self.preview_spec.is_some() {
                            let _ = std::fs::remove_file(path);
                        }
                    }
                    self.preview_spec = None;
                    self.composition = None;
                    self.preview_edit_revision = None;
                    if let Some(status) = self.status.as_mut().filter(|status| status.running) {
                        status.running = false;
                        status.message = "Le superviseur du rendu s’est interrompu.".into();
                        status.error = Some("Le superviseur du rendu s’est interrompu.".into());
                    }
                    ctx.request_repaint();
                    return;
                }
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
            }
        }
    }
}

impl Workspace {
    pub fn start_composition_render(&mut self) -> Result<(), String> {
        let snapshot =
            self.composition
                .active
                .as_ref()
                .map(|composition| QueuedCompositionSnapshot {
                    project_id: self.project_id.clone(),
                    composition_id: composition.composition_id.clone(),
                    revision: composition.revision,
                    edit_revision: self.composition.edit_revision(),
                });
        let mut state = std::mem::take(&mut self.composition_render);
        let result = snapshot
            .ok_or_else(|| "Crée ou sélectionne un montage avant de le rendre.".to_owned())
            .and_then(|snapshot| state.queue_full_render(snapshot));
        if let Err(error) = &result {
            state.set_start_error(error.clone());
        }
        self.composition_render = state;
        result
    }

    pub fn start_queued_composition_render(&mut self) -> Result<bool, String> {
        let mut state = std::mem::take(&mut self.composition_render);
        let result = state.start_queued_full_render(self);
        if let Err(error) = &result {
            state.set_start_error(error.clone());
        }
        self.composition_render = state;
        result
    }

    pub fn start_composition_preview(
        &mut self,
        desktop_session_id: &str,
        start_us: i64,
        end_us: i64,
        frame_times_us: Vec<i64>,
    ) -> Result<(String, PathBuf), String> {
        let mut state = std::mem::take(&mut self.composition_render);
        let result = state
            .start_preview(self, desktop_session_id, start_us, end_us, frame_times_us)
            .map(|handle| (handle.run_id, handle.report_path));
        if let Err(error) = &result {
            state.set_start_error(error.clone());
        }
        self.composition_render = state;
        result
    }

    pub fn cancel_composition_render(&mut self) {
        self.composition_render.cancel();
    }

    pub fn poll_composition_render(&mut self, ctx: &egui::Context) {
        let mut state = std::mem::take(&mut self.composition_render);
        state.poll(self, ctx);
        self.composition_render = state;
    }
}

fn preview_snapshot_is_current(
    started: &Composition,
    started_edit_revision: u64,
    current_project_id: &str,
    current: Option<&Composition>,
    current_edit_revision: u64,
    dirty: bool,
    saving: bool,
    loading: bool,
) -> bool {
    let Some(current) = current else {
        return false;
    };
    !dirty
        && !saving
        && !loading
        && started.project_id == current_project_id
        && started.project_id == current.project_id
        && started.composition_id == current.composition_id
        && started.revision == current.revision
        && started_edit_revision == current_edit_revision
}

struct WorkerPaths {
    manifest: PathBuf,
    raw: PathBuf,
    output: PathBuf,
    report: PathBuf,
}

#[allow(clippy::too_many_arguments)]
fn supervise_render(
    node: PathBuf,
    runner: PathBuf,
    root: PathBuf,
    desktop: PathBuf,
    executable: PathBuf,
    manifest: PathBuf,
    raw: PathBuf,
    output: PathBuf,
    report: PathBuf,
    run_id: String,
    project_id: String,
    name: String,
    preview_spec: Option<PreviewSpec>,
    cancelled: Arc<AtomicBool>,
    commands: Receiver<Value>,
    events: Sender<RenderWorkerEvent>,
) {
    let paths = WorkerPaths {
        manifest,
        raw,
        output,
        report,
    };
    let result = supervise_render_process(
        &node,
        &runner,
        &root,
        &desktop,
        &executable,
        &paths,
        &run_id,
        &project_id,
        &name,
        preview_spec.as_ref(),
        &cancelled,
        commands,
        &events,
    );
    if let Err(error) = &result {
        let _ = std::fs::remove_file(&paths.raw);
        let _ = std::fs::remove_file(&paths.output);
        let _ = std::fs::remove_file(&paths.report);
        let _ = std::fs::remove_file(&paths.manifest);
        let _ = error;
    }
    let _ = events.send(RenderWorkerEvent::Finished(result));
}

fn add_preview_session_env(command: &mut Command, preview_spec: Option<&PreviewSpec>) {
    if let Some(preview) = preview_spec {
        command.env(
            "TRACK_CONTENT_DESKTOP_SESSION_ID",
            &preview.desktop_session_id,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn supervise_render_process(
    node: &Path,
    runner: &Path,
    root: &Path,
    desktop: &Path,
    executable: &Path,
    paths: &WorkerPaths,
    run_id: &str,
    project_id: &str,
    name: &str,
    preview_spec: Option<&PreviewSpec>,
    cancelled: &AtomicBool,
    commands: Receiver<Value>,
    events: &Sender<RenderWorkerEvent>,
) -> Result<RenderWorkerResult, String> {
    let mut command = Command::new(node);
    command
        .arg(runner)
        .args([
            "--manifest",
            paths
                .manifest
                .to_str()
                .ok_or("Le chemin du manifeste n’est pas encodable.")?,
        ])
        .args([
            "--raw",
            paths
                .raw
                .to_str()
                .ok_or("Le chemin du flux temporaire n’est pas encodable.")?,
        ])
        .args([
            "--output",
            paths
                .output
                .to_str()
                .ok_or("Le chemin du MP4 n’est pas encodable.")?,
        ])
        .args([
            "--report",
            paths
                .report
                .to_str()
                .ok_or("Le chemin du reçu n’est pas encodable.")?,
        ])
        .args(["--run-id", run_id])
        .current_dir(root)
        .env("TRACK_CONTENT_DESKTOP_DATA_DIR", desktop)
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", root.join("runtime"))
        .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    add_preview_session_env(&mut command, preview_spec);
    if let Some(preview) = preview_spec {
        let frame_times = serde_json::to_string(&preview.frame_times_us)
            .map_err(|error| format!("Instants de preview illisibles : {error}"))?;
        let start_us = preview.start_us.to_string();
        let end_us = preview.end_us.to_string();
        command.args([
            "--preview-start-us",
            &start_us,
            "--preview-end-us",
            &end_us,
            "--preview-frame-times-us",
            &frame_times,
        ]);
    }
    if root.join("runtime/node.exe").is_file() {
        let path = crate::script_bridge::runtime_search_path(root, std::env::var_os("PATH"))?;
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|error| {
        format!("Impossible de démarrer le superviseur Node.js du rendu : {error}")
    })?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or("L’entrée du superviseur du rendu est inaccessible.")?;
    let stdout = child
        .stdout
        .take()
        .ok_or("La sortie du superviseur du rendu est inaccessible.")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Les diagnostics du superviseur du rendu sont inaccessibles.")?;
    let (line_sender, line_receiver) = mpsc::channel::<String>();
    let stdout_thread = match thread::Builder::new()
        .name("studio-render-supervisor-output".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if line_sender.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "Impossible de lire les événements du rendu : {error}"
            ));
        }
    };
    let stderr_thread = match thread::Builder::new()
        .name("studio-render-supervisor-diagnostics".into())
        .spawn(move || {
            let mut reader = BufReader::new(stderr);
            let mut buffer = [0u8; 4096];
            let mut tail = Vec::with_capacity(64 * 1024);
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        tail.extend_from_slice(&buffer[..read]);
                        if tail.len() > 64 * 1024 {
                            let excess = tail.len() - 64 * 1024;
                            tail.drain(..excess);
                        }
                    }
                }
            }
            String::from_utf8_lossy(&tail).trim().to_owned()
        }) {
        Ok(thread) => thread,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_thread.join();
            return Err(format!(
                "Impossible de lire les diagnostics du rendu : {error}"
            ));
        }
    };

    let mut ready_seen = false;
    let mut complete_seen = false;
    let mut runner_error = None;
    let mut command_disconnected = false;
    let mut cancel_sent = false;
    let child_status = loop {
        if cancelled.load(Ordering::Acquire) && !cancel_sent {
            let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
            let _ = stdin.flush();
            cancel_sent = true;
        } else if !command_disconnected {
            loop {
                match commands.try_recv() {
                    Ok(value) => {
                        if value.get("type").and_then(Value::as_str) == Some("cancel") {
                            cancelled.store(true, Ordering::Release);
                            cancel_sent = true;
                        }
                        if serde_json::to_writer(&mut stdin, &value).is_err()
                            || stdin.write_all(b"\n").is_err()
                        {
                            runner_error.get_or_insert_with(|| {
                                "Le superviseur du rendu a fermé son entrée.".to_owned()
                            });
                            break;
                        }
                        let _ = stdin.flush();
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        command_disconnected = true;
                        let _ = writeln!(stdin, "{{\"type\":\"cancel\"}}");
                        let _ = stdin.flush();
                        break;
                    }
                }
            }
        }
        while let Ok(line) = line_receiver.try_recv() {
            match serde_json::from_str::<Value>(&line) {
                Ok(message) => {
                    let kind = message
                        .get("type")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let message_run_id = message.get("runId").and_then(Value::as_str);
                    if message_run_id.is_some_and(|value| value != run_id) {
                        runner_error =
                            Some("Le superviseur a renvoyé un autre identifiant de rendu.".into());
                        continue;
                    }
                    match kind {
                        "ready" => {
                            ready_seen = true;
                            let _ = events.send(RenderWorkerEvent::Ready);
                        }
                        "progress" | "resource" | "waiting" => {
                            if let Some(message) = message
                                .get("progress")
                                .or_else(|| message.get("message"))
                                .and_then(Value::as_str)
                            {
                                let _ =
                                    events.send(RenderWorkerEvent::Progress(message.to_owned()));
                            }
                        }
                        "complete" => {
                            complete_seen = message
                                .get("output")
                                .and_then(Value::as_str)
                                .is_some_and(|path| PathBuf::from(path) == paths.output);
                            if !complete_seen {
                                runner_error = Some(
                                    "Le superviseur a confirmé un chemin MP4 inattendu.".into(),
                                );
                            }
                        }
                        "error" => {
                            runner_error = Some(
                                message
                                    .get("message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Le rendu a échoué.")
                                    .to_owned(),
                            );
                        }
                        _ => {}
                    }
                }
                Err(_) => {
                    runner_error =
                        Some("Le superviseur du rendu a envoyé un événement illisible.".into())
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                break status;
            }
            Ok(None) => thread::sleep(Duration::from_millis(60)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "Impossible de suivre le superviseur du rendu : {error}"
                ));
            }
        }
    };
    drop(stdin);
    let _ = stdout_thread.join();
    let stderr_tail = stderr_thread.join().unwrap_or_default();
    while let Ok(line) = line_receiver.try_recv() {
        if let Ok(message) = serde_json::from_str::<Value>(&line) {
            if message.get("type").and_then(Value::as_str) == Some("complete")
                && message
                    .get("output")
                    .and_then(Value::as_str)
                    .is_some_and(|path| PathBuf::from(path) == paths.output)
            {
                complete_seen = true;
            }
            if message.get("type").and_then(Value::as_str) == Some("error") {
                runner_error = message
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or(runner_error);
            }
        }
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    if !child_status.success() {
        return Err(runner_error.unwrap_or_else(|| {
            if stderr_tail.is_empty() {
                "Le superviseur du rendu s’est terminé en erreur.".into()
            } else {
                format!(
                    "Le superviseur du rendu : {}",
                    stderr_tail
                        .chars()
                        .rev()
                        .take(1200)
                        .collect::<String>()
                        .chars()
                        .rev()
                        .collect::<String>()
                )
            }
        }));
    }
    if !ready_seen || !complete_seen {
        return Err(runner_error
            .unwrap_or_else(|| "Le superviseur n’a pas terminé la vérification du MP4.".into()));
    }
    if cancelled.load(Ordering::Acquire) {
        return Err("Rendu annulé.".into());
    }
    if let Some(preview) = preview_spec {
        let report: Value = serde_json::from_slice(
            &std::fs::read(&paths.report)
                .map_err(|error| format!("Reçu du preview inaccessible : {error}"))?,
        )
        .map_err(|error| format!("Reçu du preview illisible : {error}"))?;
        let rendered_composition: Composition = serde_json::from_slice(
            &std::fs::read(&paths.manifest).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        if report["status"] != "completed"
            || report["runId"] != run_id
            || report["projectId"] != project_id
            || report["compositionId"] != rendered_composition.composition_id
            || report["compositionRevision"].as_u64() != Some(rendered_composition.revision)
            || report["requestedRange"]["startUs"].as_i64() != Some(preview.start_us)
            || report["requestedRange"]["endUs"].as_i64() != Some(preview.end_us)
        {
            return Err(
                "Le reçu du preview ne correspond pas à la révision ou à la plage demandée.".into(),
            );
        }
        return Ok(RenderWorkerResult::Preview);
    }
    let version = super::super::import_request(
        project_id.to_owned(),
        None,
        Some(name.to_owned()),
        None,
        paths.output.clone(),
    )?;
    Ok(RenderWorkerResult::Published(version))
}

fn safe_component(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "L’identifiant du projet ou du montage ne peut pas former un chemin sûr.".into(),
        );
    }
    Ok(value.to_owned())
}

fn validate_render_limits(composition: &Composition) -> Result<(), String> {
    let width = composition.width;
    let height = composition.height;
    if width < 360
        || height < 360
        || width > 3840
        || height > 3840
        || width % 2 != 0
        || height % 2 != 0
    {
        return Err(
            "La résolution du rendu doit être paire et comprise entre 360 et 3840 px.".into(),
        );
    }

    let fps_num = composition.fps_num;
    let fps_den = composition.fps_den;
    let fps = f64::from(fps_num) / f64::from(fps_den);
    if fps_num == 0 || fps_den == 0 || !fps.is_finite() || fps < 1.0 || fps > 60.0 {
        return Err(
            "La cadence du rendu doit être comprise entre 1 et 60 images par seconde.".into(),
        );
    }

    let duration_us = composition.duration_us().max(0) as u128;
    let denominator = 1_000_000_u128 * u128::from(fps_den);
    let numerator = duration_us * u128::from(fps_num);
    let frame_count = numerator.div_ceil(denominator);
    let duration_seconds = frame_count as f64 * f64::from(fps_den) / f64::from(fps_num);
    if frame_count == 0 || frame_count > 36_000 || duration_seconds > 600.0 {
        return Err("La durée du rendu doit être comprise entre une image et 10 minutes.".into());
    }

    let estimated_video_bytes =
        f64::from(width) * f64::from(height) * fps * 0.24 * duration_seconds / 8.0 * 1.25;
    if !estimated_video_bytes.is_finite() || estimated_video_bytes > 0.8 * 1024_f64.powi(3) {
        return Err("Le flux VP8 temporaire estimé dépasserait la limite de 1 Gio. Réduis la résolution ou la durée du montage.".into());
    }

    let mut video_clips = composition.video_clips.iter().collect::<Vec<_>>();
    video_clips.sort_by(|left, right| {
        left.track_id
            .cmp(&right.track_id)
            .then_with(|| left.start_us.cmp(&right.start_us))
            .then_with(|| left.duration_us.cmp(&right.duration_us))
    });
    for pair in video_clips.windows(2) {
        if pair[0].track_id == pair[1].track_id
            && pair[1].start_us < pair[0].start_us.saturating_add(pair[0].duration_us)
        {
            return Err(
                "La composition contient des clips vidéo qui se chevauchent; déplace-les avant le rendu."
                    .into(),
            );
        }
    }
    Ok(())
}

fn validate_preview_range(composition: &Composition, preview: &PreviewSpec) -> Result<(), String> {
    if preview.start_us < 0
        || preview.end_us <= preview.start_us
        || preview.end_us.saturating_sub(preview.start_us) > 30_000_000
        || preview.end_us > composition.duration_us()
    {
        return Err(
            "Le preview doit rester dans la composition et couvrir de 1 à 30 secondes.".into(),
        );
    }
    if preview.frame_times_us.len() > 120
        || preview
            .frame_times_us
            .iter()
            .any(|time| *time < preview.start_us || *time >= preview.end_us)
    {
        return Err(
            "Les images ciblées doivent rester dans la plage et ne pas dépasser 120 instants."
                .into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod preview_freshness_tests {
    use super::{Composition, PreviewSpec, add_preview_session_env, preview_snapshot_is_current};
    use std::{ffi::OsStr, process::Command};

    #[test]
    fn queued_full_render_blocks_duplicates_and_can_be_cancelled_before_start() {
        let snapshot = super::QueuedCompositionSnapshot {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            revision: 7,
            edit_revision: 3,
        };
        let mut render = super::CompositionRenderState::default();
        render.queue_full_render(snapshot.clone()).unwrap();

        assert!(render.running());
        assert!(render.has_pending_full_render());
        assert!(render.queue_full_render(snapshot).is_err());

        render.cancel();

        assert!(!render.running());
        assert!(!render.has_pending_full_render());
        assert_eq!(
            render.status.as_ref().map(|status| status.message.as_str()),
            Some("Rendu annulé.")
        );
    }

    #[test]
    fn queued_render_snapshot_rejects_project_composition_and_revision_changes() {
        let snapshot = super::QueuedCompositionSnapshot {
            project_id: "project-a".into(),
            composition_id: "composition-a".into(),
            revision: 7,
            edit_revision: 3,
        };

        assert!(snapshot.matches("project-a", "composition-a", 7, 3));
        assert!(!snapshot.matches("project-b", "composition-a", 7, 3));
        assert!(!snapshot.matches("project-a", "composition-b", 7, 3));
        assert!(!snapshot.matches("project-a", "composition-a", 8, 3));
        assert!(!snapshot.matches("project-a", "composition-a", 7, 4));
    }

    #[test]
    fn targeted_preview_passes_its_desktop_session_to_the_renderer() {
        let preview = PreviewSpec {
            desktop_session_id: "desktop-session-exact".into(),
            start_us: 0,
            end_us: 1_000_000,
            frame_times_us: Vec::new(),
        };
        let mut command = Command::new("node");
        add_preview_session_env(&mut command, Some(&preview));

        assert!(command.get_envs().any(|(key, value)| {
            key == OsStr::new("TRACK_CONTENT_DESKTOP_SESSION_ID")
                && value == Some(OsStr::new("desktop-session-exact"))
        }));
    }

    #[test]
    fn targeted_preview_requires_the_same_clean_composition_and_edit_generation() {
        let started = Composition::blank("project", "Timeline");
        assert!(preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            false,
            false,
        ));

        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            8,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            true,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            true,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&started),
            7,
            false,
            false,
            true,
        ));

        let mut newer = started.clone();
        newer.revision += 1;
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&newer),
            7,
            false,
            false,
            false,
        ));
        let mut different = started.clone();
        different.composition_id.push_str("-other");
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "project",
            Some(&different),
            7,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started,
            7,
            "another-project",
            Some(&started),
            7,
            false,
            false,
            false,
        ));
        assert!(!preview_snapshot_is_current(
            &started, 7, "project", None, 7, false, false, false,
        ));
    }
}

fn safe_file_stem(value: &str) -> String {
    let stem = value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(64)
        .collect::<String>();
    if stem.is_empty() {
        "montage".into()
    } else {
        stem
    }
}
