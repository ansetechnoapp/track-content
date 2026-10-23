//! Artifact jobs, playback, previews, and stickman exports.

use super::{
    ArtifactAction, ArtifactOutput, ArtifactRecord, Command, ComparisonProbeTarget, Duration,
    OpenOptions, PathBuf, Read, RightPanelTab, STICKMAN_PREVIEW_FPS, STICKMAN_PREVIEW_HEIGHT,
    STICKMAN_PREVIEW_WIDTH, Stdio, StickmanFrameMessage, StickmanPlayer, TrackContentApp,
    TryRecvError, Write, artifact_preview_duration_ms, egui, local_desktop_artifact_path, mpsc,
    read_stickman_rgba_frame,
};
use std::sync::mpsc::Receiver;

const STICKMAN_MAX_STDERR_BYTES: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct ArtifactIoState {
    pub(super) context: Option<egui::Context>,
    generation: u64,
    dialog_rx: Option<Receiver<Option<PathBuf>>>,
    dialog_context: Option<ArtifactDialogContext>,
    worker_rx: Option<Receiver<ArtifactIoReply>>,
    active_request: Option<ArtifactIoRequest>,
    retry_request: Option<ArtifactIoRequest>,
    status: Option<Result<String, String>>,
    status_project_id: String,
    active_artifact_job: Option<ArtifactJobContext>,
    retry_artifact_job: Option<ArtifactJobContext>,
    cleanup_rx: Vec<Receiver<Result<PathBuf, String>>>,
    video_generation: u64,
    video_artifact_id: Option<String>,
    audio_generation: u64,
    audio_context: Option<(String, String, String, u64)>,
    audio_prepared_rx:
        Option<Receiver<Result<(PathBuf, crate::audio_preview::PreparedAudioPreview), String>>>,
}

#[derive(Clone)]
struct ArtifactDialogContext {
    generation: u64,
    project_id: String,
    artifact: ArtifactRecord,
}

#[derive(Clone)]
struct ArtifactJobContext {
    generation: u64,
    project_id: String,
    artifact: ArtifactRecord,
    action: ArtifactAction,
}

#[derive(Clone)]
struct ArtifactIoRequest {
    generation: u64,
    project_id: String,
    task: ArtifactIoTask,
}

struct ArtifactIoReply {
    request: ArtifactIoRequest,
    result: Result<ArtifactIoOutput, String>,
}

#[derive(Clone)]
enum ArtifactIoTask {
    OpenArtifact {
        artifact: ArtifactRecord,
        reveal: bool,
    },
    OpenPath {
        path: PathBuf,
        reveal: bool,
        label: String,
    },
    ExportStickman(StickmanExportKind),
    PreparePlayback {
        target: PreviewPlayerTarget,
        source_path: Option<PathBuf>,
        built_in_preview: bool,
        video_generation: u64,
        realtime: bool,
        duration_ms: u64,
        last_seek_ms: u64,
        playhead_ms: u64,
        media_generation: u64,
        artifact_id: Option<String>,
    },
}

#[derive(Clone)]
enum StickmanExportKind {
    Video,
    Manifest,
    Pose(u8),
    Bundle,
}

enum ArtifactIoOutput {
    Message(String),
    ExportedStickman {
        paths: Vec<PathBuf>,
        root: PathBuf,
    },
    PreparedPlayback {
        source_path: PathBuf,
        executable: PathBuf,
        realtime: bool,
        created_preview: bool,
        target: PreviewPlayerTarget,
        video_generation: u64,
        media_generation: u64,
        artifact_id: Option<String>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewPlayerTarget {
    Stickman,
    MediaViewer,
}

impl TrackContentApp {
    pub(super) fn begin_artifact_export_dialog(
        &mut self,
        artifact: &ArtifactRecord,
        ctx: &egui::Context,
    ) {
        if artifact.project_id != self.shell.project_id {
            self.artifacts.io.status =
                Some(Err("Le résultat appartient à un autre projet.".to_owned()));
            self.artifacts.io.status_project_id = self.shell.project_id.clone();
            return;
        }
        if self.artifacts.jobs.busy()
            || self.artifacts.io.dialog_rx.is_some()
            || self.artifacts.io.worker_rx.is_some()
        {
            self.artifacts.io.status =
                Some(Err("Une opération de fichier est déjà en cours.".to_owned()));
            self.artifacts.io.status_project_id = self.shell.project_id.clone();
            return;
        }

        self.artifacts.io.generation = self.artifacts.io.generation.wrapping_add(1).max(1);
        let request = ArtifactDialogContext {
            generation: self.artifacts.io.generation,
            project_id: self.shell.project_id.clone(),
            artifact: artifact.clone(),
        };
        let picker = rfd::AsyncFileDialog::new()
            .set_title("Enregistrer le résultat")
            .set_file_name(&artifact.name);
        let future = async move {
            picker
                .save_file()
                .await
                .map(|file| file.path().to_path_buf())
        };
        match super::media_viewer_ui::spawn_ui_future(
            ctx.clone(),
            "artifact-export-file-dialog",
            future,
        ) {
            Ok(receiver) => {
                self.artifacts.io.dialog_context = Some(request);
                self.artifacts.io.dialog_rx = Some(receiver);
                self.artifacts.io.status = Some(Ok("Choix de destination en cours…".to_owned()));
                self.artifacts.io.status_project_id = self.shell.project_id.clone();
            }
            Err(error) => {
                self.artifacts.io.status = Some(Err(error));
                self.artifacts.io.status_project_id = self.shell.project_id.clone();
            }
        }
    }

    pub(super) fn start_artifact_external_action(
        &mut self,
        artifact: &ArtifactRecord,
        reveal: bool,
        ctx: &egui::Context,
    ) {
        self.start_artifact_io_task(
            ArtifactIoTask::OpenArtifact {
                artifact: artifact.clone(),
                reveal,
            },
            ctx,
        );
    }

    fn start_artifact_io_task(&mut self, task: ArtifactIoTask, ctx: &egui::Context) -> bool {
        if self.artifacts.jobs.busy()
            || self.artifacts.io.worker_rx.is_some()
            || self.artifacts.io.dialog_rx.is_some()
        {
            self.artifacts.io.status = Some(Err(
                "Une autre lecture, ouverture ou export est déjà en cours.".to_owned(),
            ));
            self.artifacts.io.status_project_id = self.shell.project_id.clone();
            return false;
        }
        self.artifacts.io.generation = self.artifacts.io.generation.wrapping_add(1).max(1);
        let request = ArtifactIoRequest {
            generation: self.artifacts.io.generation,
            project_id: self.shell.project_id.clone(),
            task,
        };
        self.artifacts.io.status_project_id = request.project_id.clone();
        self.artifacts.io.status = Some(Ok("Opération en cours…".to_owned()));
        let worker_request = request.clone();
        let receiver = super::media_viewer_ui::spawn_ui_worker(
            ctx.clone(),
            "desktop-artifact-file-operation",
            move || ArtifactIoReply {
                result: execute_artifact_io(&worker_request),
                request: worker_request,
            },
        );
        match receiver {
            Ok(receiver) => {
                self.artifacts.io.active_request = Some(request);
                self.artifacts.io.worker_rx = Some(receiver);
                self.artifacts.io.retry_request = None;
                true
            }
            Err(error) => {
                self.artifacts.io.retry_request = Some(request);
                self.artifacts.io.status = Some(Err(error));
                false
            }
        }
    }

    fn retry_artifact_io_task(&mut self, ctx: &egui::Context) {
        let Some(request) = self.artifacts.io.retry_request.clone() else {
            return;
        };
        if request.project_id != self.shell.project_id {
            self.artifacts.io.status = Some(Err(
                "La reprise attend le projet qui a lancé l’opération.".to_owned(),
            ));
            return;
        }
        if self.artifacts.io.worker_rx.is_some() || self.artifacts.io.dialog_rx.is_some() {
            return;
        }
        self.artifacts.io.status = Some(Ok("Nouvelle tentative en cours…".to_owned()));
        let worker_request = request.clone();
        match super::media_viewer_ui::spawn_ui_worker(
            ctx.clone(),
            "desktop-artifact-file-retry",
            move || ArtifactIoReply {
                result: execute_artifact_io(&worker_request),
                request: worker_request,
            },
        ) {
            Ok(receiver) => {
                self.artifacts.io.active_request = Some(request);
                self.artifacts.io.worker_rx = Some(receiver);
            }
            Err(error) => self.artifacts.io.status = Some(Err(error)),
        }
    }

    fn poll_artifact_io(&mut self, ctx: &egui::Context) {
        self.artifacts.io.context = Some(ctx.clone());
        let dialog_result = self.artifacts.io.dialog_rx.as_ref().map(Receiver::try_recv);
        match dialog_result {
            Some(Ok(destination)) => {
                self.artifacts.io.dialog_rx = None;
                let Some(request) = self.artifacts.io.dialog_context.take() else {
                    return;
                };
                if request.generation != self.artifacts.io.generation
                    || request.project_id != self.shell.project_id
                    || request.artifact.project_id != self.shell.project_id
                {
                    self.artifacts.io.status = Some(Err(
                        "Le projet a changé pendant le choix du fichier; l’export a été écarté."
                            .to_owned(),
                    ));
                    return;
                }
                if let Some(destination) = destination {
                    self.start_artifact_job(&request.artifact, ArtifactAction::Export(destination));
                } else {
                    self.artifacts.io.status = None;
                }
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.artifacts.io.dialog_rx = None;
                self.artifacts.io.dialog_context = None;
                self.artifacts.io.status = Some(Err(
                    "La boîte de dialogue d’export s’est arrêtée sans résultat.".to_owned(),
                ));
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let worker_result = self.artifacts.io.worker_rx.as_ref().map(Receiver::try_recv);
        match worker_result {
            Some(Ok(reply)) => {
                self.artifacts.io.worker_rx = None;
                let active = self.artifacts.io.active_request.take();
                if active.as_ref().is_none_or(|active| {
                    active.generation != reply.request.generation
                        || active.project_id != reply.request.project_id
                }) {
                    if let Ok(ArtifactIoOutput::PreparedPlayback {
                        source_path,
                        created_preview: true,
                        ..
                    }) = reply.result
                    {
                        self.schedule_artifact_file_cleanup(source_path);
                    }
                    return;
                }
                let current_project = self.shell.project_id == reply.request.project_id;
                match reply.result {
                    Err(error) => {
                        self.artifacts.io.status = Some(Err(error));
                        self.artifacts.io.retry_request = Some(reply.request);
                    }
                    Ok(ArtifactIoOutput::Message(message)) => {
                        self.artifacts.io.status = Some(Ok(message));
                        self.artifacts.io.retry_request = None;
                    }
                    Ok(ArtifactIoOutput::ExportedStickman { paths, root }) => {
                        if current_project {
                            self.artifacts.resource_path =
                                paths.first().map(|path| path.display().to_string());
                            self.shell.notice = Some(format!(
                                "{} fichier(s) exporté(s) dans {}",
                                paths.len(),
                                root.display()
                            ));
                            self.shell.error = None;
                        }
                        self.artifacts.io.status = Some(Ok(format!(
                            "{} fichier(s) exporté(s) dans {}",
                            paths.len(),
                            root.display()
                        )));
                        self.artifacts.io.retry_request = None;
                    }
                    Ok(ArtifactIoOutput::PreparedPlayback {
                        source_path,
                        executable,
                        realtime,
                        created_preview,
                        target,
                        video_generation,
                        media_generation,
                        artifact_id,
                    }) => {
                        let is_current = current_project
                            && self.artifacts.io.generation == reply.request.generation
                            && self.playback_io_context_is_current(
                                &reply.request,
                                target,
                                video_generation,
                                media_generation,
                                artifact_id.as_deref(),
                            );
                        if !is_current {
                            if created_preview {
                                self.schedule_artifact_file_cleanup(source_path);
                            }
                            self.artifacts.io.status = Some(Err(
                                "La préparation vidéo a été écartée car la sélection a changé."
                                    .to_owned(),
                            ));
                            self.artifacts.io.retry_request = None;
                            return;
                        }
                        if matches!(target, PreviewPlayerTarget::Stickman)
                            && let ArtifactIoTask::PreparePlayback {
                                built_in_preview: true,
                                ..
                            } = &reply.request.task
                        {
                            self.stickman.stickman_player.source_path = Some(source_path.clone());
                        }
                        let (duration_ms, last_seek_ms, playhead_ms) = match &reply.request.task {
                            ArtifactIoTask::PreparePlayback {
                                duration_ms,
                                last_seek_ms,
                                playhead_ms,
                                ..
                            } => (*duration_ms, *last_seek_ms, *playhead_ms),
                            _ => (1_000, 1_000, 0),
                        };
                        match self.start_video_decoder(
                            target,
                            source_path,
                            executable,
                            realtime,
                            duration_ms,
                            last_seek_ms,
                            playhead_ms,
                        ) {
                            Ok(()) => {
                                self.artifacts.io.status = Some(Ok("Lecture préparée.".to_owned()));
                                self.artifacts.io.retry_request = None;
                            }
                            Err(error) => {
                                self.preview_player_mut(target).error = Some(error.clone());
                                self.artifacts.io.status = Some(Err(error));
                                self.artifacts.io.retry_request = Some(reply.request);
                            }
                        }
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.artifacts.io.worker_rx = None;
                if let Some(request) = self.artifacts.io.active_request.take() {
                    self.artifacts.io.status = Some(Err(
                        "Le worker de fichier s’est arrêté sans résultat.".to_owned(),
                    ));
                    self.artifacts.io.retry_request = Some(request);
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
        }

        let mut cleanup_pending = Vec::new();
        for receiver in self.artifacts.io.cleanup_rx.drain(..) {
            match receiver.try_recv() {
                Ok(Ok(_)) => {}
                Ok(Err(error)) => self.artifacts.audio_preview_error = Some(error),
                Err(TryRecvError::Empty) => cleanup_pending.push(receiver),
                Err(TryRecvError::Disconnected) => {
                    self.artifacts.audio_preview_error =
                        Some("Le nettoyage d’un fichier temporaire s’est arrêté.".to_owned());
                }
            }
        }
        self.artifacts.io.cleanup_rx = cleanup_pending;
    }

    pub(super) fn artifact_io_status_ui(&mut self, ui: &mut egui::Ui) {
        if self.artifacts.io.status_project_id == self.shell.project_id {
            if self.artifacts.io.worker_rx.is_some() || self.artifacts.io.dialog_rx.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Opération de fichier en cours…");
                });
            }
            if let Some(status) = &self.artifacts.io.status {
                match status {
                    Ok(message) => {
                        ui.colored_label(crate::ui_theme::success(ui), message);
                    }
                    Err(error) => {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                }
            }
            if self.artifacts.io.retry_request.is_some()
                && ui.button("Réessayer l’opération de fichier").clicked()
            {
                self.retry_artifact_io_task(ui.ctx());
            }
        }
        if let Some(error) = self
            .artifacts
            .job_status
            .as_ref()
            .and_then(|status| status.as_ref().err())
        {
            ui.colored_label(crate::ui_theme::error(ui), error);
            if self.artifacts.io.retry_artifact_job.is_some()
                && ui.button("Réessayer l’accès au résultat").clicked()
            {
                self.retry_artifact_job();
            }
        }
    }

    fn start_artifact_io_task_from_ui(&mut self, task: ArtifactIoTask) -> bool {
        let Some(ctx) = self.artifacts.io.context.clone() else {
            self.artifacts.io.status = Some(Err(
                "Le contexte de l’interface n’est pas encore disponible pour lancer le worker."
                    .to_owned(),
            ));
            self.artifacts.io.status_project_id = self.shell.project_id.clone();
            return false;
        };
        self.start_artifact_io_task(task, &ctx)
    }

    fn retry_artifact_job(&mut self) {
        let Some(request) = self.artifacts.io.retry_artifact_job.take() else {
            return;
        };
        if request.project_id != self.shell.project_id {
            self.artifacts.job_status = Some(Err(
                "La reprise attend le projet qui a lancé l’opération.".to_owned(),
            ));
            self.artifacts.io.retry_artifact_job = Some(request);
            return;
        }
        self.start_artifact_job(&request.artifact, request.action);
    }

    fn playback_io_context_is_current(
        &self,
        request: &ArtifactIoRequest,
        target: PreviewPlayerTarget,
        video_generation: u64,
        media_generation: u64,
        artifact_id: Option<&str>,
    ) -> bool {
        if self.artifacts.io.video_generation != video_generation {
            return false;
        }
        let ArtifactIoTask::PreparePlayback {
            source_path,
            built_in_preview,
            ..
        } = &request.task
        else {
            return false;
        };
        match target {
            PreviewPlayerTarget::Stickman => {
                if self.artifacts.io.video_artifact_id.as_deref() != artifact_id {
                    return false;
                }
                if *built_in_preview {
                    self.stickman.stickman_player.external_video_path.is_none()
                        && self.stickman.stickman_player.source_path.as_ref()
                            == source_path.as_ref()
                } else {
                    self.stickman.stickman_player.external_video_path.as_ref()
                        == source_path.as_ref()
                }
            }
            PreviewPlayerTarget::MediaViewer => {
                media_generation == self.media_viewer.io.generation
                    && self.media_viewer.path.as_ref() == source_path.as_ref()
            }
        }
    }

    fn schedule_artifact_file_cleanup(&mut self, path: PathBuf) {
        let (sender, receiver) = mpsc::channel();
        match std::thread::Builder::new()
            .name("desktop-artifact-file-cleanup".to_owned())
            .spawn(move || {
                let result = match std::fs::remove_file(&path) {
                    Ok(()) => Ok(path.clone()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path.clone()),
                    Err(error) => Err(format!(
                        "Impossible de supprimer le fichier temporaire {} : {error}",
                        path.display()
                    )),
                };
                let _ = sender.send(result);
            }) {
            Ok(_) => self.artifacts.io.cleanup_rx.push(receiver),
            Err(error) => {
                self.artifacts.audio_preview_error = Some(format!(
                    "Impossible de démarrer le nettoyage du fichier temporaire : {error}"
                ));
            }
        }
    }

    pub(super) fn start_artifact_job(
        &mut self,
        artifact: &ArtifactRecord,
        action: ArtifactAction,
    ) -> bool {
        if self.artifacts.io.worker_rx.is_some() || self.artifacts.io.dialog_rx.is_some() {
            self.artifacts.job_status =
                Some(Err("Une opération de fichier est déjà en cours.".to_owned()));
            return false;
        }
        self.artifacts.jobs.select_project(&self.shell.project_id);
        let is_video = matches!(&action, ArtifactAction::Video);
        if artifact.tool_id != "comparison-preview" {
            self.workspaces.comparison_tasks.preview_pending = None;
            self.workspaces.comparison_tasks.preview_ref = None;
        }
        match self.artifacts.jobs.start(artifact.clone(), action.clone()) {
            Ok(()) => {
                self.artifacts.io.generation = self.artifacts.io.generation.wrapping_add(1).max(1);
                let job_context = ArtifactJobContext {
                    generation: self.artifacts.io.generation,
                    project_id: self.shell.project_id.clone(),
                    artifact: artifact.clone(),
                    action,
                };
                self.artifacts.io.active_artifact_job = Some(job_context);
                self.artifacts.io.retry_artifact_job = None;
                self.artifacts.job_status = None;
                if is_video {
                    self.artifacts.io.video_generation =
                        self.artifacts.io.video_generation.wrapping_add(1).max(1);
                    self.artifacts.io.video_artifact_id = Some(artifact.artifact_id.clone());
                    self.stop_stickman_player();
                    self.stickman.stickman_player.external_video_path = None;
                    self.stickman.stickman_player.external_duration_ms = None;
                    self.stickman.stickman_player.texture = None;
                    self.artifacts.video_preview_name = Some(artifact.name.clone());
                    self.artifacts.video_preview_project_id = artifact.project_id.clone();
                    self.artifacts.video_preview_loading = true;
                    self.artifacts.video_preview_error = None;
                    self.shell.layout_preferences.panel_visible = true;
                    self.mark_layout_preferences_dirty();
                    self.workspaces
                        .panel
                        .activate(RightPanelTab::ArtifactPreview);
                    self.workspaces
                        .panel
                        .record_explicit_choice(&mut self.shell.layout_preferences);
                    self.mark_layout_preferences_dirty();
                }
                true
            }
            Err(reason) => {
                self.artifacts.job_status = Some(Err(reason));
                false
            }
        }
    }

    pub(super) fn poll_artifact_jobs(&mut self, ctx: &egui::Context) {
        self.poll_artifact_io(ctx);
        self.artifacts.jobs.select_project(&self.shell.project_id);
        if self.artifacts.job_project != self.shell.project_id {
            self.artifacts.job_project = self.shell.project_id.clone();
            self.artifacts.text = None;
            self.frame_animation.preview_pending_ref = None;
            self.workspaces.comparison_tasks.preview_pending = None;
            if self.artifacts.video_preview_project_id != self.shell.project_id {
                self.workspaces.comparison_tasks.preview_ref = None;
            }
            self.artifacts.job_status = None;
            self.artifacts.io.active_artifact_job = None;
            self.artifacts.io.retry_artifact_job = None;
            self.artifacts.io.video_generation = self.artifacts.io.video_generation.wrapping_add(1);
        }
        if let Some(done) = self.artifacts.jobs.poll() {
            let completed_project_id = done.artifact.project_id.clone();
            let completed_artifact_id = done.artifact.artifact_id.clone();
            let comparison_preview_target = if done.artifact.tool_id == "comparison-preview" {
                let pending = self.workspaces.comparison_tasks.preview_pending.take();
                let current = pending
                    .as_ref()
                    .is_some_and(|(project_id, target, storage_ref)| {
                        storage_ref == &done.artifact.storage_ref
                            && self.comparison_preview_is_current(project_id, *target, storage_ref)
                    });
                if !current {
                    self.artifacts.io.active_artifact_job = None;
                    self.artifacts.io.retry_artifact_job = None;
                    return;
                }
                pending.map(|(_, target, _)| target)
            } else {
                None
            };
            let result = match done.result {
                Err(reason) => {
                    if matches!(&done.action, ArtifactAction::Video) {
                        self.artifacts.video_preview_loading = false;
                        self.artifacts.video_preview_error = Some(reason.clone());
                    }
                    if let Some(target) = comparison_preview_target {
                        self.workspaces.comparison.error = Some(format!(
                            "Aperçu de la {} impossible : {reason}",
                            target.label()
                        ));
                        self.workspaces.comparison_tasks.preview_ref = None;
                    }
                    if done.artifact.tool_id == "frame-animation"
                        && self.frame_animation.preview_pending_ref.as_deref()
                            == Some(done.artifact.storage_ref.as_str())
                    {
                        self.frame_animation.preview_pending_ref = None;
                        self.frame_animation.error = Some(reason.clone());
                    }
                    Err(reason)
                }
                Ok(ArtifactOutput::Video(path)) => {
                    self.stop_stickman_player();
                    self.stickman.stickman_player.external_video_path = Some(path);
                    self.stickman.stickman_player.external_duration_ms =
                        Some(artifact_preview_duration_ms(&done.artifact));
                    self.stickman.stickman_player.playhead_ms = 0;
                    self.stickman.stickman_player.texture = None;
                    self.stickman.stickman_player.error = None;
                    self.artifacts.video_preview_name = Some(done.artifact.name.clone());
                    self.artifacts.video_preview_project_id = done.artifact.project_id;
                    self.artifacts.video_preview_loading = false;
                    self.artifacts.video_preview_error = None;
                    self.activate_right_panel_tab(RightPanelTab::ArtifactPreview, ctx);
                    self.start_video_player(PreviewPlayerTarget::Stickman, false, ctx);
                    if done.artifact.tool_id == "comparison-preview" {
                        self.workspaces.comparison_tasks.preview_ref =
                            Some(done.artifact.storage_ref.clone());
                        self.workspaces.comparison.notice = Some(format!(
                            "Aperçu intégré prêt pour la {}.",
                            comparison_preview_target
                                .map(ComparisonProbeTarget::label)
                                .unwrap_or("source comparative")
                        ));
                        self.workspaces.comparison.error = None;
                    } else {
                        self.workspaces.comparison_tasks.preview_ref = None;
                    }
                    Ok(format!("Aperçu prêt : {}", done.artifact.name))
                }
                Ok(ArtifactOutput::Image(image)) => {
                    if done.artifact.tool_id == "frame-animation" {
                        if self.frame_animation.preview_pending_ref.as_deref()
                            == Some(done.artifact.storage_ref.as_str())
                        {
                            let texture = ctx.load_texture(
                                format!("frame-animation-{}", done.artifact.artifact_id),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.frame_animation.preview =
                                Some((done.artifact.storage_ref, texture));
                            self.frame_animation.preview_pending_ref = None;
                            self.frame_animation.error = None;
                        }
                        return;
                    }
                    let name = done.artifact.name;
                    let texture = ctx.load_texture(
                        format!("artifact-image-{}", done.artifact.artifact_id),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.artifacts.image_preview = Some((name.clone(), texture));
                    self.artifacts.image_project = done.artifact.project_id;
                    self.artifacts.image_preview_artifact_id = done.artifact.artifact_id;
                    self.artifacts.image_preview_tool_id = done.artifact.tool_id;
                    Ok(format!("Aperçu image prêt : {name}"))
                }
                Ok(ArtifactOutput::Text(content)) => {
                    let copy = matches!(done.action, ArtifactAction::Text { copy: true });
                    if copy {
                        ctx.copy_text(content.clone());
                    }
                    self.artifacts.text =
                        Some((done.artifact.artifact_id, done.artifact.sha256, content));
                    Ok(if copy {
                        "Contenu copié."
                    } else {
                        "Contenu chargé."
                    }
                    .to_owned())
                }
                Ok(ArtifactOutput::Exported(path)) => {
                    Ok(format!("Copie enregistrée : {}", path.display()))
                }
            };
            if let Some(completed) = self.artifacts.io.active_artifact_job.take()
                && completed.project_id == completed_project_id
                && completed.artifact.artifact_id == completed_artifact_id
            {
                if result.is_err() {
                    self.artifacts.io.retry_artifact_job = Some(completed);
                } else {
                    self.artifacts.io.retry_artifact_job = None;
                }
            }
            self.artifacts.job_status = Some(result);
        }
    }

    pub(super) fn module_artifact_actions(&mut self, ui: &mut egui::Ui, artifact: &ArtifactRecord) {
        ui.push_id(&artifact.artifact_id, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&artifact.name);
                if ui.small_button("Copier la référence").clicked() {
                    ui.ctx().copy_text(artifact.storage_ref.clone());
                }
                ui.add_enabled_ui(!self.artifacts.jobs.busy(), |ui| {
                    if artifact.mime_type.starts_with("video/")
                        && ui.small_button("Aperçu intégré").clicked()
                    {
                        self.start_artifact_job(artifact, ArtifactAction::Video);
                    }
                    if ui.small_button("Enregistrer une copie…").clicked() {
                        self.begin_artifact_export_dialog(artifact, ui.ctx());
                    }
                    if (artifact.mime_type.starts_with("text/")
                        || artifact.mime_type == "application/json")
                        && ui.small_button("Copier le contenu").clicked()
                    {
                        self.start_artifact_job(artifact, ArtifactAction::Text { copy: true });
                    }
                });
            });
            ui.small(format!(
                "{} · SHA-256 {}",
                artifact.mime_type, artifact.sha256
            ));
            self.artifact_io_status_ui(ui);
            if artifact.mime_type.starts_with("text/") || artifact.mime_type == "application/json" {
                ui.collapsing("Consulter le contenu", |ui| {
                    if ui
                        .add_enabled(
                            !self.artifacts.jobs.busy(),
                            egui::Button::new("Charger / actualiser le contenu"),
                        )
                        .clicked()
                    {
                        self.start_artifact_job(artifact, ArtifactAction::Text { copy: false });
                    }
                    if let Some((id, hash, content)) = &self.artifacts.text {
                        if id == &artifact.artifact_id && hash == &artifact.sha256 {
                            egui::ScrollArea::vertical()
                                .max_height(220.0)
                                .show(ui, |ui| {
                                    ui.monospace(content);
                                });
                        }
                    }
                });
            }
        });
    }

    pub(super) fn artifact_video_preview_screen(&mut self, ui: &mut egui::Ui) {
        if self.shell.layout_preferences.panel_visible
            && self.workspaces.panel.active_tab == RightPanelTab::ArtifactPreview
        {
            return;
        }
        self.render_artifact_video_preview(ui);
    }

    pub(super) fn close_artifact_video_preview(&mut self, ctx: &egui::Context) {
        if self.artifacts.video_preview_loading {
            self.artifacts.jobs.cancel();
        }
        self.stop_stickman_player();
        self.artifacts.video_preview_name = None;
        self.artifacts.video_preview_project_id.clear();
        self.artifacts.video_preview_loading = false;
        self.artifacts.video_preview_error = None;
        self.stickman.stickman_player.external_video_path = None;
        self.stickman.stickman_player.external_duration_ms = None;
        self.stickman.stickman_player.texture = None;
        self.stickman.stickman_player.playhead_ms = 0;
        self.stickman.stickman_player.error = None;
        self.workspaces.comparison_tasks.preview_pending = None;
        self.workspaces.comparison_tasks.preview_ref = None;
        self.workspaces
            .panel
            .close_tab(RightPanelTab::ArtifactPreview);
        ctx.request_repaint();
    }

    pub(super) fn render_artifact_video_preview(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.artifacts.video_preview_name.clone() else {
            return;
        };
        if self.artifacts.video_preview_loading {
            ui.heading(format!("Aperçu vidéo · {name}"));
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Vérification du fichier et préparation du lecteur…");
            });
            ui.small("Le panneau affichera la vidéo dès que son empreinte aura été vérifiée.");
            return;
        }
        if let Some(error) = &self.artifacts.video_preview_error {
            ui.heading(format!("Aperçu vidéo · {name}"));
            ui.colored_label(crate::ui_theme::error(ui), error);
            return;
        }
        let Some(path) = self.stickman.stickman_player.external_video_path.as_ref() else {
            return;
        };
        let duration_ms = self.stickman.stickman_player.active_duration_ms();
        ui.add_space(6.0);
        self.video_preview_controls(ui, &format!("Aperçu intégré · {name}"), duration_ms);
    }

    pub(super) fn start_audio_preview_preparation<F>(
        &mut self,
        name: String,
        context_key: String,
        ctx: &egui::Context,
        prepare: F,
    ) -> Result<(), String>
    where
        F: FnOnce() -> Result<(PathBuf, crate::audio_preview::PreparedAudioPreview), String>
            + Send
            + 'static,
    {
        self.artifacts.io.audio_generation =
            self.artifacts.io.audio_generation.wrapping_add(1).max(1);
        let audio_generation = self.artifacts.io.audio_generation;
        self.artifacts.io.audio_context = Some((
            self.shell.project_id.clone(),
            context_key,
            String::new(),
            audio_generation,
        ));
        self.artifacts.audio_preview_name = Some(name);
        self.artifacts.audio_preview_error = None;
        self.artifacts.audio_preview_notice = None;
        self.artifacts.audio_preview_loading = true;
        self.artifacts.audio_preview_receiver = None;
        let (sender, receiver) = mpsc::channel();
        self.artifacts.io.audio_prepared_rx = Some(receiver);
        let repaint = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name("desktop-audio-preview-preparation".to_owned())
            .spawn(move || {
                let result = prepare();
                if let Err(std::sync::mpsc::SendError(Ok((path, _)))) = sender.send(result) {
                    let _ = std::fs::remove_file(path);
                }
                repaint.request_repaint();
            });
        if let Err(error) = spawn {
            self.artifacts.io.audio_prepared_rx = None;
            self.artifacts.io.audio_context = None;
            self.artifacts.audio_preview_loading = false;
            return Err(format!(
                "Impossible de démarrer la préparation de l’écoute intégrée : {error}"
            ));
        }
        ctx.request_repaint();
        Ok(())
    }

    pub(super) fn start_artifact_audio_preview(
        &mut self,
        name: String,
        storage_ref: String,
        expected_sha256: String,
    ) {
        if let Err(error) = self.close_audio_previews() {
            self.artifacts.audio_preview_name = Some(name);
            self.artifacts.audio_preview_error = Some(error);
            return;
        }
        self.artifacts.audio_preview_name = Some(name);
        self.artifacts.audio_preview_error = None;
        self.artifacts.audio_preview_notice = None;
        self.artifacts.audio_preview_loading = false;
        self.artifacts.io.audio_generation =
            self.artifacts.io.audio_generation.wrapping_add(1).max(1);
        let audio_generation = self.artifacts.io.audio_generation;
        let project_id = self.shell.project_id.clone();
        self.artifacts.io.audio_context = Some((
            project_id,
            storage_ref.clone(),
            expected_sha256.clone(),
            audio_generation,
        ));
        let (sender, receiver) = mpsc::channel();
        self.artifacts.audio_preview_receiver = None;
        self.artifacts.io.audio_prepared_rx = Some(receiver);
        self.artifacts.audio_preview_loading = true;
        let repaint = self.artifacts.io.context.clone();
        let spawn = std::thread::Builder::new()
            .name("desktop-artifact-audio-preview".to_owned())
            .spawn(move || {
                let result = (|| {
                    let source = local_desktop_artifact_path(&storage_ref)?;
                    let ffmpeg = TrackContentApp::ffmpeg_executable()?;
                    let path =
                        crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg)?;
                    match crate::audio_preview::prepare_audio_preview_wave(&path) {
                        Ok(prepared) => Ok((path, prepared)),
                        Err(error) => {
                            let _ = std::fs::remove_file(&path);
                            Err(error)
                        }
                    }
                })();
                if let Err(std::sync::mpsc::SendError(Ok((path, _)))) = sender.send(result) {
                    let _ = std::fs::remove_file(path);
                }
                if let Some(repaint) = repaint {
                    repaint.request_repaint();
                }
            });
        if let Err(error) = spawn {
            self.artifacts.io.audio_prepared_rx = None;
            self.artifacts.audio_preview_loading = false;
            self.artifacts.audio_preview_error = Some(format!(
                "Impossible de démarrer la préparation de l’aperçu audio : {error}"
            ));
        }
    }

    pub(super) fn close_artifact_audio_preview(&mut self) -> Result<(), String> {
        let close_result = self.artifacts.audio_player.close();
        if let Some(path) = self.artifacts.audio_preview_wav_path.take() {
            self.schedule_artifact_file_cleanup(path);
        }
        self.artifacts.io.audio_generation = self.artifacts.io.audio_generation.wrapping_add(1);
        self.artifacts.io.audio_context = None;
        self.artifacts.io.audio_prepared_rx = None;
        self.artifacts.audio_preview_receiver = None;
        self.artifacts.audio_preview_loading = false;
        self.workspaces
            .comparison_tasks
            .audio_preview_project_id
            .clear();
        self.workspaces.comparison_tasks.audio_preview_ref = None;
        self.workspaces.comparison_tasks.audio_preview_sha256 = None;
        self.artifacts.audio_preview_notice = None;
        match &close_result {
            Ok(()) => {
                self.artifacts.audio_preview_name = None;
                self.artifacts.audio_preview_error = None;
            }
            Err(error) => self.artifacts.audio_preview_error = Some(error.clone()),
        }
        close_result
    }

    fn poll_artifact_audio_preview(&mut self, ctx: &egui::Context) {
        if self.artifacts.audio_preview_loading {
            let received = self
                .artifacts
                .io
                .audio_prepared_rx
                .as_ref()
                .map(Receiver::try_recv);
            match received {
                Some(Ok(Ok((path, prepared)))) => {
                    self.artifacts.io.audio_prepared_rx = None;
                    self.artifacts.audio_preview_loading = false;
                    let current_request = self.artifacts.io.audio_context.as_ref().is_some_and(
                        |(project_id, _, _, generation)| {
                            project_id == &self.shell.project_id
                                && *generation == self.artifacts.io.audio_generation
                        },
                    );
                    if !current_request {
                        self.schedule_artifact_file_cleanup(path);
                        return;
                    }
                    if self.workspaces.comparison_tasks.audio_preview_ref.is_some()
                        && !self.comparison_audio_preview_is_current()
                    {
                        self.schedule_artifact_file_cleanup(path);
                        self.artifacts.io.audio_context = None;
                        return;
                    }
                    match self.artifacts.audio_player.open_prepared(prepared) {
                        Ok(duration_ms) => {
                            self.artifacts.audio_preview_wav_path = Some(path);
                            self.artifacts.audio_preview_error = None;
                            self.artifacts.audio_preview_notice = Some(format!(
                                "Aperçu audio prêt · durée maximale {} s.",
                                duration_ms / 1000
                            ));
                        }
                        Err(error) => {
                            self.schedule_artifact_file_cleanup(path);
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                }
                Some(Ok(Err(error))) => {
                    self.artifacts.io.audio_prepared_rx = None;
                    self.artifacts.audio_preview_loading = false;
                    self.artifacts.audio_preview_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.artifacts.io.audio_prepared_rx = None;
                    self.artifacts.audio_preview_loading = false;
                    self.artifacts.audio_preview_error = Some(
                        "La préparation de l’aperçu audio s’est arrêtée sans résultat.".to_owned(),
                    );
                }
                Some(Err(TryRecvError::Empty)) => {
                    ctx.request_repaint_after(Duration::from_millis(80))
                }
                None => {
                    self.artifacts.audio_preview_loading = false;
                    self.artifacts.audio_preview_error =
                        Some("Le canal de préparation audio est indisponible.".to_owned());
                }
            }
        }
        if self.artifacts.audio_player.is_open() {
            if let Err(error) = self.artifacts.audio_player.refresh() {
                let close_error = self.artifacts.audio_player.close().err();
                self.artifacts.audio_preview_error = Some(match close_error {
                    Some(close_error) => format!("{error} Fermeture du lecteur : {close_error}"),
                    None => error,
                });
            }
            if self.artifacts.audio_player.is_playing() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    pub(super) fn artifact_audio_preview_screen(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.artifacts.audio_preview_name.clone() else {
            if let Some(error) = &self.artifacts.audio_preview_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
                if ui.button("Masquer l’erreur audio").clicked() {
                    if let Err(error) = self.close_artifact_audio_preview() {
                        self.artifacts.audio_preview_error = Some(error);
                    }
                }
            }
            return;
        };
        self.poll_artifact_audio_preview(ui.ctx());
        let retry_context = self
            .artifacts
            .io
            .audio_context
            .as_ref()
            .filter(|(project_id, storage_ref, sha256, _)| {
                project_id == &self.shell.project_id
                    && !storage_ref.is_empty()
                    && sha256.len() == 64
                    && sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .map(|(_, storage_ref, sha256, _)| (storage_ref.clone(), sha256.clone()));
        let mut retry_audio = false;
        ui.add_space(12.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading(format!("Écoute intégrée · {name}"));
            if self.artifacts.audio_preview_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Vérification de l’empreinte et préparation de l’audio par FFmpeg…");
                });
            }
            if self.artifacts.audio_player.is_open() {
                ui.horizontal(|ui| {
                    let play_label = if self.artifacts.audio_player.is_paused() {
                        "Reprendre"
                    } else {
                        "Lire"
                    };
                    if !self.artifacts.audio_player.is_playing() && ui.button(play_label).clicked()
                    {
                        if let Err(error) = self.artifacts.audio_player.play() {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                    if self.artifacts.audio_player.is_playing() && ui.button("Pause").clicked() {
                        if let Err(error) = self.artifacts.audio_player.pause() {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                    if ui.button("Arrêter").clicked() {
                        if let Err(error) = self.artifacts.audio_player.stop() {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                    if ui.button("Fermer l’écoute").clicked() {
                        if let Err(error) = self.close_artifact_audio_preview() {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                });
                if self.artifacts.audio_player.is_open() {
                    let mut volume = self.artifacts.audio_player.volume_percent();
                    if ui
                        .add(egui::Slider::new(&mut volume, 0..=100).text("Volume"))
                        .changed()
                    {
                        if let Err(error) = self.artifacts.audio_player.set_volume_percent(volume) {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                    let duration_ms = self.artifacts.audio_player.duration_ms();
                    let mut position_ms = self.artifacts.audio_player.position_ms();
                    let response = ui.add_enabled(
                        !self.artifacts.audio_player.is_playing(),
                        egui::Slider::new(&mut position_ms, 0..=duration_ms)
                            .text("Position")
                            .custom_formatter(|value, _| format!("{:.2} s", value / 1000.0)),
                    );
                    if response.changed() {
                        if let Err(error) = self.artifacts.audio_player.seek(position_ms) {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                    ui.small(format!(
                        "{:.2} s / {:.2} s · lecture native Windows · aperçu limité à 30 minutes",
                        self.artifacts.audio_player.position_ms() as f64 / 1000.0,
                        duration_ms as f64 / 1000.0
                    ));
                }
            } else if self.artifacts.audio_preview_error.is_some()
                && ui.button("Masquer l’erreur audio").clicked()
            {
                if let Err(error) = self.close_artifact_audio_preview() {
                    self.artifacts.audio_preview_error = Some(error);
                }
            }
            if let Some(notice) = &self.artifacts.audio_preview_notice {
                ui.colored_label(crate::ui_theme::success(ui), notice);
            }
            if let Some(error) = &self.artifacts.audio_preview_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
                if !self.artifacts.audio_preview_loading
                    && retry_context.is_some()
                    && ui.button("Réessayer la préparation audio").clicked()
                {
                    retry_audio = true;
                }
            }
        });
        if retry_audio && let Some((storage_ref, sha256)) = retry_context {
            self.start_artifact_audio_preview(name, storage_ref, sha256);
        }
    }

    pub(super) fn video_preview_controls(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        duration_ms: u64,
    ) {
        self.video_preview_controls_for(ui, title, duration_ms, PreviewPlayerTarget::Stickman);
    }

    pub(super) fn media_video_preview_controls(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        duration_ms: u64,
    ) {
        self.video_preview_controls_for(ui, title, duration_ms, PreviewPlayerTarget::MediaViewer);
    }

    fn video_preview_controls_for(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        duration_ms: u64,
        target: PreviewPlayerTarget,
    ) {
        self.poll_video_player(target, ui.ctx());
        let player = self.preview_player(target);
        let last_seek_ms = player.last_seek_ms();
        let playing = player.playing;
        let playhead_ms = player.playhead_ms;
        let image_width = ui
            .available_width()
            .max(1.0)
            .min(STICKMAN_PREVIEW_WIDTH as f32);
        let image_height =
            image_width * STICKMAN_PREVIEW_HEIGHT as f32 / STICKMAN_PREVIEW_WIDTH as f32;
        let details_side_by_side = ui.available_width() >= 430.0;
        let texture = player.texture.as_ref().map(|(_, texture)| texture.clone());
        let error = player.error.clone();
        let seconds = playhead_ms as f64 / 1000.0;
        let render_frame = |ui: &mut egui::Ui| {
            if let Some(texture) = &texture {
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .fit_to_exact_size(egui::vec2(image_width, image_height)),
                );
            } else {
                ui.allocate_ui(egui::vec2(image_width, image_height), |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.label("Préparation de l’aperçu vidéo…");
                    });
                });
            }
        };
        let render_details = |ui: &mut egui::Ui| {
            ui.label(format!(
                "{seconds:.2} s / {:.2} s",
                duration_ms as f64 / 1000.0
            ));
            ui.label(format!("Aperçu à {} i/s", STICKMAN_PREVIEW_FPS));
            ui.label("Décodage local dans la fenêtre Desktop.");
            if let Some(error) = &error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        };
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading(title);
            ui.horizontal(|ui| {
                if playing {
                    if ui.button("Pause").clicked() {
                        self.stop_video_player(target);
                    }
                } else if ui.button("Lire").clicked() {
                    if self.preview_player(target).playhead_ms >= duration_ms {
                        self.preview_player_mut(target).playhead_ms = 0;
                    }
                    self.start_video_player(target, true, ui.ctx());
                }
                if ui.button("Recommencer").clicked() {
                    self.stop_video_player(target);
                    self.preview_player_mut(target).playhead_ms = 0;
                    self.start_video_player(target, true, ui.ctx());
                }
                if ui.button("Afficher la position").clicked()
                    && !self.preview_player(target).playing
                {
                    self.start_video_player(target, false, ui.ctx());
                }
            });
            ui.add_enabled_ui(!playing, |ui| {
                ui.add(
                    egui::Slider::new(
                        &mut self.preview_player_mut(target).playhead_ms,
                        0..=last_seek_ms,
                    )
                    .text("Position")
                    .custom_formatter(|value, _| format!("{:.2} s", value / 1000.0)),
                );
            });
            if details_side_by_side {
                ui.horizontal(|ui| {
                    render_frame(ui);
                    ui.vertical(|ui| render_details(ui));
                });
            } else {
                ui.vertical_centered(|ui| render_frame(ui));
                ui.horizontal_wrapped(|ui| render_details(ui));
            }
        });
        if self.preview_player(target).playing {
            ui.ctx().request_repaint_after(Duration::from_millis(25));
        }
    }

    fn preview_player(&self, target: PreviewPlayerTarget) -> &StickmanPlayer {
        match target {
            PreviewPlayerTarget::Stickman => &self.stickman.stickman_player,
            PreviewPlayerTarget::MediaViewer => &self.media_viewer.player,
        }
    }

    fn preview_player_mut(&mut self, target: PreviewPlayerTarget) -> &mut StickmanPlayer {
        match target {
            PreviewPlayerTarget::Stickman => &mut self.stickman.stickman_player,
            PreviewPlayerTarget::MediaViewer => &mut self.media_viewer.player,
        }
    }

    fn start_video_player(
        &mut self,
        target: PreviewPlayerTarget,
        realtime: bool,
        ctx: &egui::Context,
    ) {
        if self
            .artifacts
            .io
            .active_request
            .as_ref()
            .is_some_and(|request| {
                matches!(
                    &request.task,
                    ArtifactIoTask::PreparePlayback { target: active, .. } if *active == target
                )
            })
        {
            return;
        }
        self.stop_video_player(target);
        self.preview_player_mut(target).error = None;
        let (source_path, built_in_preview, media_generation, artifact_id) = match target {
            PreviewPlayerTarget::Stickman => {
                let external = self.stickman.stickman_player.external_video_path.clone();
                let source = external
                    .clone()
                    .or_else(|| self.stickman.stickman_player.source_path.clone());
                let artifact_id = if external.is_some() {
                    self.artifacts.io.video_artifact_id.clone()
                } else {
                    None
                };
                (source, external.is_none(), 0, artifact_id)
            }
            PreviewPlayerTarget::MediaViewer => (
                self.media_viewer.path.clone(),
                false,
                self.media_viewer.io.generation,
                None,
            ),
        };
        if source_path.is_none() && !built_in_preview {
            self.preview_player_mut(target).error = Some("Choisis une vidéo à lire.".to_owned());
            return;
        }
        let player = self.preview_player(target);
        let duration_ms = player.active_duration_ms();
        let last_seek_ms = player.last_seek_ms();
        let playhead_ms = player.playhead_ms;
        self.artifacts.io.video_generation =
            self.artifacts.io.video_generation.wrapping_add(1).max(1);
        let task = ArtifactIoTask::PreparePlayback {
            target,
            source_path,
            built_in_preview,
            video_generation: self.artifacts.io.video_generation,
            realtime,
            duration_ms,
            last_seek_ms,
            playhead_ms,
            media_generation,
            artifact_id,
        };
        if !self.start_artifact_io_task(task, ctx) {
            self.preview_player_mut(target).error = self
                .artifacts
                .io
                .status
                .as_ref()
                .and_then(|status| status.as_ref().err())
                .cloned();
        }
    }

    fn start_video_decoder(
        &mut self,
        target: PreviewPlayerTarget,
        source: PathBuf,
        executable: PathBuf,
        realtime: bool,
        duration_ms: u64,
        last_seek_ms: u64,
        playhead_ms: u64,
    ) -> Result<(), String> {
        let start_ms = playhead_ms.min(last_seek_ms);
        let base_frame = ((start_ms * STICKMAN_PREVIEW_FPS + 500) / 1000) as usize;
        let start_seconds = start_ms as f64 / 1000.0;
        let remaining_seconds = duration_ms.saturating_sub(start_ms) as f64 / 1000.0;
        let source_text = source.to_string_lossy().into_owned();
        let seek_text = format!("{start_seconds:.3}");
        let remaining_text = format!("{remaining_seconds:.3}");
        let video_filter = format!(
            "fps={STICKMAN_PREVIEW_FPS},scale={STICKMAN_PREVIEW_WIDTH}:{STICKMAN_PREVIEW_HEIGHT}:force_original_aspect_ratio=decrease:flags=bicubic,pad={STICKMAN_PREVIEW_WIDTH}:{STICKMAN_PREVIEW_HEIGHT}:(ow-iw)/2:(oh-ih)/2,format=rgba"
        );
        let mut command = Command::new(executable);
        command.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-ss",
            &seek_text,
        ]);
        if realtime {
            command.arg("-re");
        }
        command.args([
            "-i",
            &source_text,
            "-vf",
            &video_filter,
            "-an",
            "-sn",
            "-dn",
            "-threads",
            "1",
        ]);
        if !realtime {
            command.args(["-frames:v", "1"]);
        }
        command
            .args([
                "-t",
                &remaining_text,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("Le décodeur FFmpeg n’a pas démarré : {error}"))?;
        let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Les sorties du décodeur FFmpeg sont indisponibles.".to_owned());
        };
        let (frame_tx, frame_rx) = mpsc::sync_channel(2);
        let reader_thread = std::thread::Builder::new()
            .name("desktop-video-frame-reader".to_owned())
            .spawn(move || {
                let mut output = stdout;
                let frame_bytes = (STICKMAN_PREVIEW_WIDTH * STICKMAN_PREVIEW_HEIGHT * 4) as usize;
                let mut frame_index = 0usize;
                let decode_result = loop {
                    let mut rgba = vec![0u8; frame_bytes];
                    match read_stickman_rgba_frame(&mut output, &mut rgba) {
                        Ok(true) => {
                            if frame_tx
                                .send(StickmanFrameMessage::Frame {
                                    index: base_frame + frame_index,
                                    rgba,
                                })
                                .is_err()
                            {
                                return;
                            }
                            frame_index += 1;
                        }
                        Ok(false) => break Ok(()),
                        Err(error) => {
                            break Err(format!("Lecture de l’image décodée impossible : {error}"));
                        }
                    }
                };
                let mut stderr_bytes = Vec::with_capacity(STICKMAN_MAX_STDERR_BYTES);
                let mut stderr_buffer = [0_u8; 8192];
                let mut stderr_truncated = false;
                let mut stderr_read_error = None;
                let mut stderr = stderr;
                loop {
                    match stderr.read(&mut stderr_buffer) {
                        Ok(0) => break,
                        Ok(read) => {
                            let remaining =
                                STICKMAN_MAX_STDERR_BYTES.saturating_sub(stderr_bytes.len());
                            let kept = read.min(remaining);
                            stderr_bytes.extend_from_slice(&stderr_buffer[..kept]);
                            stderr_truncated |= kept < read;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(error) => {
                            stderr_read_error = Some(error);
                            break;
                        }
                    }
                }
                let mut stderr_text = String::from_utf8_lossy(&stderr_bytes).into_owned();
                if stderr_truncated {
                    stderr_text.push_str("\n[diagnostic FFmpeg tronqué après 64 Kio]");
                }
                let result = decode_result.map_err(|error| error.to_owned());
                let result = match (result, stderr_read_error) {
                    (Ok(()), Some(error)) => {
                        Err(format!("Lecture de stderr FFmpeg impossible : {error}"))
                    }
                    (Ok(()), None) if !stderr_text.trim().is_empty() => {
                        Err(stderr_text.trim().to_owned())
                    }
                    (result, _) => result,
                };
                let _ = frame_tx.send(StickmanFrameMessage::Finished(result));
            });
        if let Err(error) = reader_thread {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("Le lecteur vidéo ne démarre pas : {error}"));
        }
        let player = self.preview_player_mut(target);
        player.frame_rx = Some(frame_rx);
        player.child = Some(child);
        player.playing = true;
        Ok(())
    }

    pub(super) fn poll_stickman_player(&mut self, ctx: &egui::Context) {
        self.poll_video_player(PreviewPlayerTarget::Stickman, ctx);
    }

    pub(super) fn poll_media_viewer_player(&mut self, ctx: &egui::Context) {
        self.poll_video_player(PreviewPlayerTarget::MediaViewer, ctx);
    }

    fn poll_video_player(&mut self, target: PreviewPlayerTarget, ctx: &egui::Context) {
        let duration_ms = self.preview_player(target).active_duration_ms();
        let mut messages = Vec::new();
        if let Some(receiver) = &self.preview_player(target).frame_rx {
            loop {
                match receiver.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
        }
        for message in messages {
            match message {
                StickmanFrameMessage::Frame { index, rgba } => {
                    let size = [
                        STICKMAN_PREVIEW_WIDTH as usize,
                        STICKMAN_PREVIEW_HEIGHT as usize,
                    ];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                    let texture_name = match target {
                        PreviewPlayerTarget::Stickman => "stickman-video-frame",
                        PreviewPlayerTarget::MediaViewer => "media-video-frame",
                    };
                    let texture = ctx.load_texture(
                        format!("{texture_name}-{index}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    let player = self.preview_player_mut(target);
                    player.texture = Some((index, texture));
                    player.frame_index = index;
                    player.playhead_ms = ((((index + 1) * 1000) / STICKMAN_PREVIEW_FPS as usize)
                        as u64)
                        .min(duration_ms);
                }
                StickmanFrameMessage::Finished(result) => {
                    let player = self.preview_player_mut(target);
                    if let Some(mut child) = player.child.take() {
                        match child.wait() {
                            Ok(status) if !status.success() && result.is_ok() => {
                                player.error =
                                    Some(format!("FFmpeg a terminé avec le code {status}."));
                            }
                            Err(error) => {
                                player.error = Some(format!(
                                    "La lecture vidéo s’est arrêtée avec une erreur : {error}"
                                ))
                            }
                            _ => {}
                        }
                    }
                    if let Err(error) = result {
                        player.error = Some(error);
                    }
                    player.playing = false;
                    player.frame_rx = None;
                    let final_frame =
                        (duration_ms * STICKMAN_PREVIEW_FPS / 1000).saturating_sub(1) as usize;
                    if player.error.is_none() && player.frame_index >= final_frame {
                        player.playhead_ms = duration_ms;
                    }
                }
            }
        }
    }

    pub(super) fn stop_stickman_player(&mut self) {
        self.stop_video_player(PreviewPlayerTarget::Stickman);
    }

    pub(super) fn stop_media_viewer_player(&mut self) {
        self.stop_video_player(PreviewPlayerTarget::MediaViewer);
    }

    fn stop_video_player(&mut self, target: PreviewPlayerTarget) {
        self.artifacts.io.video_generation = self.artifacts.io.video_generation.wrapping_add(1);
        let player = self.preview_player_mut(target);
        if let Some(mut child) = player.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        player.frame_rx = None;
        player.playing = false;
    }

    pub(super) fn ffmpeg_executable() -> Result<PathBuf, String> {
        let executable = std::env::current_exe()
            .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
        for directory in executable.ancestors() {
            let bundled = directory.join("runtime").join("ffmpeg.exe");
            if bundled.is_file() {
                return Ok(bundled);
            }
        }
        if cfg!(debug_assertions) {
            return Ok(PathBuf::from("ffmpeg"));
        }
        Err("FFmpeg embarqué absent de runtime/ffmpeg.exe; le lecteur vidéo de l’installation est incomplet.".to_owned())
    }
    pub(super) fn load_pose_texture(
        &mut self,
        ctx: &egui::Context,
        pose_index: u8,
    ) -> Option<egui::TextureHandle> {
        if let Some((loaded_index, texture)) = &self.stickman.pose_texture {
            if *loaded_index == pose_index {
                return Some(texture.clone());
            }
        }
        let pose = crate::stickman::POSES
            .iter()
            .find(|pose| pose.index == pose_index)?;
        let decoded = match image::load_from_memory(pose.png) {
            Ok(image) => image.to_rgba8(),
            Err(error) => {
                self.shell.error = Some(format!(
                    "Impossible de lire l’image de la pose {pose_index} : {error}"
                ));
                return None;
            }
        };
        let size = [decoded.width() as usize, decoded.height() as usize];
        let color_image = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
        let texture = ctx.load_texture(
            format!("stickman-pose-{pose_index}"),
            color_image,
            egui::TextureOptions::LINEAR,
        );
        self.stickman.pose_texture = Some((pose_index, texture.clone()));
        Some(texture)
    }

    fn stickman_resource_dir() -> Result<PathBuf, String> {
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de déterminer le dossier d’export Desktop."
                    .to_owned()
            })?;
        Ok(local_app_data
            .join("TrackContent")
            .join("Desktop")
            .join("resources"))
    }

    pub(super) fn export_stickman_video(&mut self) {
        self.start_artifact_io_task_from_ui(ArtifactIoTask::ExportStickman(
            StickmanExportKind::Video,
        ));
    }

    pub(super) fn export_stickman_manifest(&mut self) {
        self.start_artifact_io_task_from_ui(ArtifactIoTask::ExportStickman(
            StickmanExportKind::Manifest,
        ));
    }

    pub(super) fn export_stickman_pose(&mut self, pose_index: u8) {
        self.start_artifact_io_task_from_ui(ArtifactIoTask::ExportStickman(
            StickmanExportKind::Pose(pose_index),
        ));
    }

    pub(super) fn export_stickman_bundle(&mut self) {
        self.start_artifact_io_task_from_ui(ArtifactIoTask::ExportStickman(
            StickmanExportKind::Bundle,
        ));
    }

    pub(super) fn show_stickman_export_location(&mut self, ui: &mut egui::Ui) {
        if let Some(path) = self.artifacts.resource_path.clone() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Fichier accessible : {path}"));
                if ui.small_button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(path.clone());
                }
                if path.to_lowercase().ends_with(".mp4") && ui.small_button("Lire le MP4").clicked()
                {
                    self.start_artifact_io_task(
                        ArtifactIoTask::OpenPath {
                            path: PathBuf::from(path.clone()),
                            reveal: false,
                            label: "Ouverture du lecteur vidéo".to_owned(),
                        },
                        ui.ctx(),
                    );
                }
                if ui.small_button("Afficher les ressources").clicked() {
                    match Self::stickman_resource_dir() {
                        Ok(root) => {
                            self.start_artifact_io_task(
                                ArtifactIoTask::OpenPath {
                                    path: root,
                                    reveal: false,
                                    label: "Ouverture du dossier des ressources".to_owned(),
                                },
                                ui.ctx(),
                            );
                        }
                        Err(error) => {
                            self.artifacts.io.status_project_id = self.shell.project_id.clone();
                            self.artifacts.io.status = Some(Err(error));
                        }
                    }
                }
            });
        }
        self.artifact_io_status_ui(ui);
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}

fn execute_artifact_io(request: &ArtifactIoRequest) -> Result<ArtifactIoOutput, String> {
    match &request.task {
        ArtifactIoTask::OpenArtifact { artifact, reveal } => {
            if artifact.project_id != request.project_id {
                return Err("Le résultat appartient à un autre projet.".to_owned());
            }
            let path = crate::artifact_access::local_path(&artifact.storage_ref)?;
            crate::artifact_access::verify_controlled(&path, &artifact.sha256, || Ok(()))?;
            let mut command = Command::new("explorer.exe");
            if *reveal {
                command.arg("/select,");
            }
            command
                .arg(&path)
                .spawn()
                .map_err(|error| format!("Impossible d’ouvrir l’artefact : {error}"))?;
            Ok(ArtifactIoOutput::Message(if *reveal {
                format!("Dossier de « {} » affiché.", artifact.name)
            } else {
                format!("Ouverture demandée : {}", artifact.name)
            }))
        }
        ArtifactIoTask::OpenPath {
            path,
            reveal,
            label,
        } => {
            let metadata = std::fs::metadata(path).map_err(|error| {
                format!(
                    "Impossible de valider le chemin {} : {error}",
                    path.display()
                )
            })?;
            if !metadata.is_file() && !metadata.is_dir() {
                return Err(format!(
                    "Le chemin n’est pas un fichier ou un dossier : {}",
                    path.display()
                ));
            }
            let mut command = Command::new("explorer.exe");
            if *reveal {
                command.arg("/select,");
            }
            command
                .arg(path)
                .spawn()
                .map_err(|error| format!("{label} impossible : {error}"))?;
            Ok(ArtifactIoOutput::Message(format!("{label} demandé.")))
        }
        ArtifactIoTask::ExportStickman(kind) => {
            let root = TrackContentApp::stickman_resource_dir()?;
            let paths = match kind {
                StickmanExportKind::Video => vec![crate::stickman::export_video(&root)?],
                StickmanExportKind::Manifest => vec![crate::stickman::export_manifest(&root)?],
                StickmanExportKind::Pose(index) => {
                    vec![crate::stickman::export_pose(&root, *index)?]
                }
                StickmanExportKind::Bundle => crate::stickman::export_bundle(&root)?,
            };
            let paths = paths.into_iter().map(PathBuf::from).collect::<Vec<_>>();
            if paths.is_empty() {
                return Err("L’export Stickman n’a produit aucun fichier.".to_owned());
            }
            Ok(ArtifactIoOutput::ExportedStickman { paths, root })
        }
        ArtifactIoTask::PreparePlayback {
            target,
            source_path,
            built_in_preview,
            video_generation,
            realtime,
            media_generation,
            artifact_id,
            ..
        } => {
            let executable = TrackContentApp::ffmpeg_executable()?;
            let (source_path, created_preview) = if *built_in_preview {
                if let Some(path) = source_path
                    && std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
                {
                    (path.clone(), false)
                } else {
                    let path = std::env::temp_dir().join(format!(
                        "track-content-stickman-preview-{}.mp4",
                        uuid::Uuid::new_v4()
                    ));
                    let mut file = OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&path)
                        .map_err(|error| {
                            format!("Impossible de créer le cache vidéo temporaire : {error}")
                        })?;
                    if let Err(error) = file
                        .write_all(crate::stickman::DEMO_MP4)
                        .and_then(|()| file.sync_all())
                    {
                        let cleanup = std::fs::remove_file(&path).err();
                        return Err(match cleanup {
                            Some(cleanup) => format!(
                                "Impossible de préparer l’aperçu vidéo : {error}. Le nettoyage a échoué : {cleanup}"
                            ),
                            None => format!("Impossible de préparer l’aperçu vidéo : {error}"),
                        });
                    }
                    (path, true)
                }
            } else {
                let path = source_path.clone().ok_or_else(|| {
                    "Aucun fichier vidéo n’est sélectionné pour la lecture.".to_owned()
                })?;
                (path, false)
            };
            let metadata = std::fs::metadata(&source_path).map_err(|error| {
                format!(
                    "Impossible de valider la vidéo {} : {error}",
                    source_path.display()
                )
            })?;
            if !metadata.is_file() {
                return Err("Le chemin vidéo choisi ne désigne pas un fichier.".to_owned());
            }
            Ok(ArtifactIoOutput::PreparedPlayback {
                source_path,
                executable,
                realtime: *realtime,
                created_preview,
                target: *target,
                video_generation: *video_generation,
                media_generation: *media_generation,
                artifact_id: artifact_id.clone(),
            })
        }
    }
}
