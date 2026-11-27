//! Artifact jobs, playback, and previews.

use super::{
    ArtifactAction, ArtifactOutput, ArtifactRecord, Command, PathBuf, Read,
    RightPanelTab, Stdio, TrackContentApp, TryRecvError, VIDEO_PREVIEW_FPS, VIDEO_PREVIEW_HEIGHT,
    VIDEO_PREVIEW_WIDTH, VideoFrameMessage, VideoPreviewPlayer, artifact_preview_duration_ms, egui,
    local_desktop_artifact_path, mpsc, read_video_rgba_frame,
};
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::thread;
use std::time::Duration;
use std::{
    ops::{Deref, DerefMut},
    process::Child,
};

const VIDEO_MAX_STDERR_BYTES: usize = 64 * 1024;
static FFMPEG_EXECUTABLE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

fn resolve_ffmpeg_executable(
    executable: Result<PathBuf, std::io::Error>,
    debug_build: bool,
) -> Result<PathBuf, String> {
    let executable = executable
        .map_err(|error| format!("Impossible de localiser Track Content Desktop : {error}"))?;
    for directory in executable.ancestors() {
        let bundled = directory.join("runtime").join("ffmpeg.exe");
        if bundled.is_file() {
            return Ok(bundled);
        }
    }
    if debug_build {
        return Ok(PathBuf::from("ffmpeg"));
    }
    Err("FFmpeg embarqué absent de runtime/ffmpeg.exe; le lecteur vidéo de l’installation est incomplet.".to_owned())
}

fn cached_ffmpeg_executable(
    cache: &OnceLock<Result<PathBuf, String>>,
    resolve: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    cache.get_or_init(resolve).clone()
}

struct VideoPlaybackChild {
    child: Child,
    reaped: bool,
}

impl VideoPlaybackChild {
    fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        let status = self.child.wait()?;
        self.reaped = true;
        Ok(status)
    }
}

impl Deref for VideoPlaybackChild {
    type Target = Child;

    fn deref(&self) -> &Self::Target {
        &self.child
    }
}

impl DerefMut for VideoPlaybackChild {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.child
    }
}

impl Drop for VideoPlaybackChild {
    fn drop(&mut self) {
        if !self.reaped {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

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
    video_shutdown_requested: bool,
    video_artifact_id: Option<String>,
    audio_generation: u64,
    audio_context: Option<(String, String, String, u64)>,
    audio_prepared_rx:
        Option<Receiver<Result<(PathBuf, crate::audio_preview::PreparedAudioPreview), String>>>,
    audio_preview_cancel: Option<Arc<AtomicBool>>,
}

impl ArtifactIoState {
    pub(super) fn audio_project_mismatch(&self, project_id: &str) -> bool {
        self.audio_context
            .as_ref()
            .is_some_and(|(context_project_id, _, _, _)| context_project_id != project_id)
    }
}

#[cfg(test)]
mod artifact_audio_preview_isolation_tests {
    use super::ArtifactIoState;

    #[test]
    fn audio_preview_reports_only_an_active_cross_project_mismatch() {
        let mut state = ArtifactIoState::default();
        assert!(!state.audio_project_mismatch("project-b"));
        state.audio_context = Some((
            "project-a".to_owned(),
            "storage-ref".to_owned(),
            "hash".to_owned(),
            1,
        ));
        assert!(state.audio_project_mismatch("project-b"));
        assert!(!state.audio_project_mismatch("project-a"));
    }
}

#[derive(Clone)]
struct ArtifactDialogContext {
    generation: u64,
    project_id: String,
    artifact: ArtifactRecord,
}

#[derive(Clone)]
struct ArtifactJobContext {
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
    PreparePlayback {
        target: PreviewPlayerTarget,
        source_path: Option<PathBuf>,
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
enum ArtifactIoOutput {
    Message(String),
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
    ArtifactPreview,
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
        let ArtifactIoTask::PreparePlayback { source_path, .. } = &request.task else {
            return false;
        };
        match target {
            PreviewPlayerTarget::ArtifactPreview => {
                if self.artifacts.io.video_artifact_id.as_deref() != artifact_id {
                    return false;
                }
                self.artifacts.player.external_video_path.as_ref() == source_path.as_ref()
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
        match self.artifacts.jobs.start(artifact.clone(), action.clone()) {
            Ok(()) => {
                self.artifacts.io.generation = self.artifacts.io.generation.wrapping_add(1).max(1);
                let job_context = ArtifactJobContext {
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
                    self.stop_artifact_video_player();
                    self.artifacts.player.external_video_path = None;
                    self.artifacts.player.external_duration_ms = None;
                    self.artifacts.player.texture = None;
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
            self.artifacts.job_status = None;
            self.artifacts.io.active_artifact_job = None;
            self.artifacts.io.retry_artifact_job = None;
            self.artifacts.io.video_generation = self.artifacts.io.video_generation.wrapping_add(1);
        }
        if let Some(done) = self.artifacts.jobs.poll() {
            let completed_project_id = done.artifact.project_id.clone();
            let completed_artifact_id = done.artifact.artifact_id.clone();
            let result = match done.result {
                Err(reason) => {
                    if matches!(&done.action, ArtifactAction::Video) {
                        self.artifacts.video_preview_loading = false;
                        self.artifacts.video_preview_error = Some(reason.clone());
                    }
                    Err(reason)
                }
                Ok(ArtifactOutput::Video(path)) => {
                    self.stop_artifact_video_player();
                    self.artifacts.player.external_video_path = Some(path);
                    self.artifacts.player.external_duration_ms =
                        Some(artifact_preview_duration_ms(&done.artifact));
                    self.artifacts.player.playhead_ms = 0;
                    self.artifacts.player.texture = None;
                    self.artifacts.player.error = None;
                    self.artifacts.video_preview_name = Some(done.artifact.name.clone());
                    self.artifacts.video_preview_project_id = done.artifact.project_id;
                    self.artifacts.video_preview_loading = false;
                    self.artifacts.video_preview_error = None;
                    self.activate_right_panel_tab(RightPanelTab::ArtifactPreview, ctx);
                    self.start_video_player(PreviewPlayerTarget::ArtifactPreview, false, ctx);
                    Ok(format!("Aperçu prêt : {}", done.artifact.name))
                }
                Ok(ArtifactOutput::Image(image)) => {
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
        self.stop_artifact_video_player();
        self.artifacts.video_preview_name = None;
        self.artifacts.video_preview_project_id.clear();
        self.artifacts.video_preview_loading = false;
        self.artifacts.video_preview_error = None;
        self.artifacts.player.external_video_path = None;
        self.artifacts.player.external_duration_ms = None;
        self.artifacts.player.texture = None;
        self.artifacts.player.playhead_ms = 0;
        self.artifacts.player.error = None;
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
        let Some(_path) = self.artifacts.player.external_video_path.as_ref() else {
            return;
        };
        let duration_ms = self.artifacts.player.active_duration_ms();
        ui.add_space(6.0);
        self.video_preview_controls(ui, &format!("Aperçu intégré · {name}"), duration_ms);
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
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        self.artifacts.io.audio_preview_cancel = Some(cancelled);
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
                    let path = crate::audio_preview::prepare_preview_cancellable(
                        &source,
                        &expected_sha256,
                        &ffmpeg,
                        Some(&worker_cancelled),
                    )?;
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
            self.artifacts.io.audio_preview_cancel = None;
            self.artifacts.audio_preview_loading = false;
            self.artifacts.audio_preview_error = Some(format!(
                "Impossible de démarrer la préparation de l’aperçu audio : {error}"
            ));
        }
    }

    pub(super) fn close_audio_previews(&mut self) -> Result<(), String> {
        self.close_artifact_audio_preview()
    }

    pub(super) fn close_artifact_audio_preview(&mut self) -> Result<(), String> {
        if let Some(cancelled) = self.artifacts.io.audio_preview_cancel.take() {
            cancelled.store(true, std::sync::atomic::Ordering::Release);
        }
        let close_result = self.artifacts.audio_player.close();
        if let Some(path) = self.artifacts.audio_preview_wav_path.take() {
            self.schedule_artifact_file_cleanup(path);
        }
        self.artifacts.io.audio_generation = self.artifacts.io.audio_generation.wrapping_add(1);
        self.artifacts.io.audio_context = None;
        self.artifacts.io.audio_prepared_rx = None;
        self.artifacts.audio_preview_receiver = None;
        self.artifacts.audio_preview_loading = false;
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
                    self.artifacts.io.audio_preview_cancel = None;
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
                    self.artifacts.io.audio_preview_cancel = None;
                    self.artifacts.audio_preview_loading = false;
                    self.artifacts.audio_preview_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.artifacts.io.audio_prepared_rx = None;
                    self.artifacts.io.audio_preview_cancel = None;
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

    pub(super) fn artifact_preview_state(&self) -> serde_json::Value {
        use serde_json::json;

        fn optional(value: &str) -> Option<&str> {
            (!value.is_empty()).then_some(value)
        }
        let action_key = |action: &ArtifactAction| match action {
            ArtifactAction::Video => "video",
            ArtifactAction::Image => "image",
            ArtifactAction::Text { copy: true } => "text_copy",
            ArtifactAction::Text { copy: false } => "text",
            ArtifactAction::Export(_) => "export",
        };
        let active_job = self.artifacts.io.active_artifact_job.as_ref().map(|job| {
            json!({
                "project_id": job.project_id,
                "artifact_id": job.artifact.artifact_id,
                "action": action_key(&job.action),
            })
        });
        let audio_project_id = self
            .artifacts
            .io
            .audio_context
            .as_ref()
            .map(|(project_id, _, _, _)| project_id.as_str());
        let text = self
            .artifacts
            .text
            .as_ref()
            .filter(|_| self.artifacts.job_project == self.shell.project_id)
            .map(|(artifact_id, sha256, _)| {
                json!({
                    "project_id": self.artifacts.job_project,
                    "artifact_id": artifact_id,
                    "sha256": sha256,
                    "loaded": true,
                })
            });
        json!({
            "project_id": optional(&self.artifacts.video_preview_project_id),
            "video_preview_name": self.artifacts.video_preview_name,
            "audio_preview_name": self.artifacts.audio_preview_name,
            "image_preview_artifact_id": optional(&self.artifacts.image_preview_artifact_id),
            "video": {
                "project_id": optional(&self.artifacts.video_preview_project_id),
                "artifact_id": self.artifacts.io.video_artifact_id,
                "name": self.artifacts.video_preview_name,
                "loading": self.artifacts.video_preview_loading,
                "ready": self.artifacts.player.external_video_path.is_some(),
                "error": self.artifacts.video_preview_error,
            },
            "image": {
                "project_id": optional(&self.artifacts.image_project),
                "artifact_id": optional(&self.artifacts.image_preview_artifact_id),
                "tool_id": optional(&self.artifacts.image_preview_tool_id),
                "name": self.artifacts.image_preview.as_ref().map(|(name, _)| name.as_str()),
                "ready": self.artifacts.image_preview.is_some(),
            },
            "audio": {
                "project_id": audio_project_id,
                "name": self.artifacts.audio_preview_name,
                "loading": self.artifacts.audio_preview_loading,
                "ready": self.artifacts.audio_player.is_open(),
                "error": self.artifacts.audio_preview_error,
            },
            "text": text,
            "active_job": active_job,
            "job_busy": self.artifacts.jobs.busy(),
        })
    }

    pub(super) fn artifact_text_preview_screen(&self, ui: &mut egui::Ui) {
        if self.artifacts.job_project != self.shell.project_id {
            return;
        }
        let Some((artifact_id, sha256, content)) = &self.artifacts.text else {
            return;
        };
        let name = self
            .shell
            .artifacts
            .iter()
            .find(|artifact| {
                artifact.artifact_id == *artifact_id && artifact.sha256 == *sha256
            })
            .map(|artifact| artifact.name.as_str())
            .unwrap_or(artifact_id.as_str());
        ui.add_space(12.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.heading(format!("Aperçu texte · {name}"));
            ui.small("Contenu chargé en lecture seule depuis l’artefact du projet actif.");
            egui::ScrollArea::vertical()
                .id_salt("artifact-text-preview")
                .max_height(320.0)
                .show(ui, |ui| {
                    ui.monospace(content);
                });
        });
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
        self.video_preview_controls_for(
            ui,
            title,
            duration_ms,
            PreviewPlayerTarget::ArtifactPreview,
        );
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
            .min(VIDEO_PREVIEW_WIDTH as f32);
        let image_height = image_width * VIDEO_PREVIEW_HEIGHT as f32 / VIDEO_PREVIEW_WIDTH as f32;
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
            ui.label(format!("Aperçu à {} i/s", VIDEO_PREVIEW_FPS));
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

    fn preview_player(&self, target: PreviewPlayerTarget) -> &VideoPreviewPlayer {
        match target {
            PreviewPlayerTarget::ArtifactPreview => &self.artifacts.player,
            PreviewPlayerTarget::MediaViewer => &self.media_viewer.player,
        }
    }

    fn preview_player_mut(&mut self, target: PreviewPlayerTarget) -> &mut VideoPreviewPlayer {
        match target {
            PreviewPlayerTarget::ArtifactPreview => &mut self.artifacts.player,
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
        let (source_path, media_generation, artifact_id) = match target {
            PreviewPlayerTarget::ArtifactPreview => {
                let external = self.artifacts.player.external_video_path.clone();
                let source = external
                    .clone()
                    .or_else(|| self.artifacts.player.source_path.clone());
                let artifact_id = if external.is_some() {
                    self.artifacts.io.video_artifact_id.clone()
                } else {
                    None
                };
                (source, 0, artifact_id)
            }
            PreviewPlayerTarget::MediaViewer => (
                self.media_viewer.path.clone(),
                self.media_viewer.io.generation,
                None,
            ),
        };
        if source_path.is_none() {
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
        let base_frame = ((start_ms * VIDEO_PREVIEW_FPS + 500) / 1000) as usize;
        let start_seconds = start_ms as f64 / 1000.0;
        let remaining_seconds = duration_ms.saturating_sub(start_ms) as f64 / 1000.0;
        let source_text = source.to_string_lossy().into_owned();
        let seek_text = format!("{start_seconds:.3}");
        let remaining_text = format!("{remaining_seconds:.3}");
        let video_filter = format!(
            "fps={VIDEO_PREVIEW_FPS},scale={VIDEO_PREVIEW_WIDTH}:{VIDEO_PREVIEW_HEIGHT}:force_original_aspect_ratio=decrease:flags=bicubic,pad={VIDEO_PREVIEW_WIDTH}:{VIDEO_PREVIEW_HEIGHT}:(ow-iw)/2:(oh-ih)/2,format=rgba"
        );
        let mut command = crate::system_command::background_command(executable);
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
        let player = self.preview_player_mut(target);
        player.generation = player.generation.wrapping_add(1).max(1);
        let generation = player.generation;
        let worker = spawn_video_playback_worker(command, generation, base_frame)?;
        let player = self.preview_player_mut(target);
        player.worker = Some(worker);
        player.playing = true;
        Ok(())
    }

    pub(super) fn poll_artifact_video_player(&mut self, ctx: &egui::Context) {
        self.poll_video_player(PreviewPlayerTarget::ArtifactPreview, ctx);
    }

    pub(super) fn poll_media_viewer_player(&mut self, ctx: &egui::Context) {
        self.poll_video_player(PreviewPlayerTarget::MediaViewer, ctx);
    }

    fn poll_video_player(&mut self, target: PreviewPlayerTarget, ctx: &egui::Context) {
        let duration_ms = self.preview_player(target).active_duration_ms();
        let current_generation = self.preview_player(target).generation;
        let mut messages = Vec::new();
        let mut completion = None;
        if let Some(worker) = &self.preview_player(target).worker {
            loop {
                match worker.frame_rx.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
            match worker.completion_rx.try_recv() {
                Ok(result) => completion = Some(result),
                Err(TryRecvError::Disconnected) => {
                    completion = Some(super::VideoPlaybackCompletion {
                        generation: current_generation,
                        result: Err("Le worker du lecteur vidéo s’est arrêté sans résultat.".into()),
                    });
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        for message in messages {
            match message {
                VideoFrameMessage::Frame {
                    generation,
                    index,
                    rgba,
                } if is_current_video_generation(current_generation, generation) => {
                    let size = [VIDEO_PREVIEW_WIDTH as usize, VIDEO_PREVIEW_HEIGHT as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
                    let texture_name = match target {
                        PreviewPlayerTarget::ArtifactPreview => "artifact-video-frame",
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
                    player.playhead_ms = ((((index + 1) * 1000) / VIDEO_PREVIEW_FPS as usize)
                        as u64)
                        .min(duration_ms);
                }
                VideoFrameMessage::Frame { .. } => {}
            }
        }
        if let Some(completion) = completion {
            let player = self.preview_player_mut(target);
            if completion.generation == player.generation {
                if let Err(error) = completion.result {
                    player.error = Some(error);
                }
                player.playing = false;
                let final_frame =
                    (duration_ms * VIDEO_PREVIEW_FPS / 1000).saturating_sub(1) as usize;
                if player.error.is_none() && player.frame_index >= final_frame {
                    player.playhead_ms = duration_ms;
                }
            }
            if let Some(worker) = player.worker.take() {
                player
                    .reapers
                    .push(super::VideoPlaybackReaper { join: worker.join });
            }
        }
        self.reap_video_player(target);
        if self.video_player_has_workers(target) {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }

    fn reap_video_player(&mut self, target: PreviewPlayerTarget) {
        let player = self.preview_player_mut(target);
        let mut remaining = Vec::with_capacity(player.reapers.len());
        for reaper in std::mem::take(&mut player.reapers) {
            if reaper.join.is_finished() {
                let _ = reaper.join.join();
            } else {
                remaining.push(reaper);
            }
        }
        player.reapers = remaining;
    }

    fn video_player_has_workers(&self, target: PreviewPlayerTarget) -> bool {
        let player = self.preview_player(target);
        player.worker.is_some() || !player.reapers.is_empty()
    }

    pub(super) fn begin_video_shutdown(&mut self) {
        self.artifacts.io.video_shutdown_requested = true;
        self.stop_video_player(PreviewPlayerTarget::ArtifactPreview);
        self.stop_video_player(PreviewPlayerTarget::MediaViewer);
    }

    pub(super) fn video_shutdown_complete(&self) -> bool {
        !self.video_player_has_workers(PreviewPlayerTarget::ArtifactPreview)
            && !self.video_player_has_workers(PreviewPlayerTarget::MediaViewer)
    }

    pub(super) fn poll_pending_video_shutdown(&mut self, ctx: &egui::Context) {
        if !self.artifacts.io.video_shutdown_requested {
            return;
        }
        self.reap_video_player(PreviewPlayerTarget::ArtifactPreview);
        self.reap_video_player(PreviewPlayerTarget::MediaViewer);
        if self.video_shutdown_complete() {
            self.artifacts.io.video_shutdown_requested = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
    }

    fn stop_video_player(&mut self, target: PreviewPlayerTarget) {
        self.artifacts.io.video_generation = self.artifacts.io.video_generation.wrapping_add(1);
        let player = self.preview_player_mut(target);
        player.generation = player.generation.wrapping_add(1).max(1);
        if let Some(worker) = player.worker.take() {
            let _ = worker.stop_tx.send(());
            player
                .reapers
                .push(super::VideoPlaybackReaper { join: worker.join });
        }
        player.playing = false;
    }

    pub(super) fn stop_artifact_video_player(&mut self) {
        self.stop_video_player(PreviewPlayerTarget::ArtifactPreview);
    }

    pub(super) fn stop_media_viewer_player(&mut self) {
        self.stop_video_player(PreviewPlayerTarget::MediaViewer);
    }

    pub(super) fn ffmpeg_executable() -> Result<PathBuf, String> {
        cached_ffmpeg_executable(&FFMPEG_EXECUTABLE, || {
            resolve_ffmpeg_executable(std::env::current_exe(), cfg!(debug_assertions))
        })
    }
}

fn spawn_video_playback_worker(
    mut command: Command,
    generation: u64,
    base_frame: usize,
) -> Result<super::VideoPlaybackWorker, String> {
    let (frame_tx, frame_rx) = mpsc::sync_channel(2);
    let (completion_tx, completion_rx) = mpsc::channel();
    let (stop_tx, stop_rx) = mpsc::channel();
    let join = thread::Builder::new()
        .name("desktop-video-playback".to_owned())
        .spawn(move || {
            let result =
                run_video_playback(&mut command, generation, base_frame, frame_tx, stop_rx);
            let _ = completion_tx.send(super::VideoPlaybackCompletion { generation, result });
        })
        .map_err(|error| format!("Le lecteur vidéo ne démarre pas : {error}"))?;
    Ok(super::VideoPlaybackWorker {
        stop_tx,
        frame_rx,
        completion_rx,
        join,
    })
}

fn run_video_playback(
    command: &mut Command,
    generation: u64,
    base_frame: usize,
    frame_tx: SyncSender<VideoFrameMessage>,
    stop_rx: Receiver<()>,
) -> Result<(), String> {
    if stop_rx.try_recv().is_ok() {
        return Ok(());
    }
    let mut child = VideoPlaybackChild {
        child: command
            .spawn()
            .map_err(|error| format!("Le décodeur FFmpeg n’a pas démarré : {error}"))?,
        reaped: false,
    };
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("Les sorties du décodeur FFmpeg sont indisponibles.".to_owned());
    };
    let frame_reader = thread::Builder::new()
        .name("desktop-video-frame-reader".to_owned())
        .spawn(move || {
            let mut output = stdout;
            let frame_bytes = (VIDEO_PREVIEW_WIDTH * VIDEO_PREVIEW_HEIGHT * 4) as usize;
            let mut frame_index = 0usize;
            loop {
                let mut rgba = vec![0u8; frame_bytes];
                match read_video_rgba_frame(&mut output, &mut rgba) {
                    Ok(true) => {
                        match frame_tx.try_send(VideoFrameMessage::Frame {
                            generation,
                            index: base_frame + frame_index,
                            rgba,
                        }) {
                            Ok(()) | Err(TrySendError::Full(_)) => frame_index += 1,
                            Err(TrySendError::Disconnected(_)) => return Ok(()),
                        }
                    }
                    Ok(false) => return Ok(()),
                    Err(error) => {
                        return Err(format!("Lecture de l’image décodée impossible : {error}"));
                    }
                }
            }
        })
        .map_err(|error| {
            let _ = child.kill();
            let _ = child.wait();
            format!("Le lecteur vidéo ne démarre pas : {error}")
        })?;
    let stderr_reader = match thread::Builder::new()
        .name("desktop-video-stderr-reader".to_owned())
        .spawn(move || read_video_stderr(stderr))
    {
        Ok(reader) => reader,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = frame_reader.join();
            return Err(format!("Le lecteur vidéo ne démarre pas : {error}"));
        }
    };

    let mut stop_requested = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(_status)) => {
                break child.wait().map_err(|error| {
                    format!("Attente de la fermeture de FFmpeg impossible : {error}")
                });
            }
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                break child.wait().map_err(|wait_error| {
                    format!("Attente de la fermeture de FFmpeg impossible : {error}; {wait_error}")
                });
            }
        }
        match stop_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                stop_requested = true;
                let _ = child.kill();
                break child.wait().map_err(|error| {
                    format!("Attente de la fermeture de FFmpeg impossible : {error}")
                });
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    };
    let frame_result = frame_reader.join().unwrap_or_else(|_| {
        Err("Le lecteur d’images FFmpeg s’est arrêté anormalement.".to_owned())
    });
    let stderr_result = stderr_reader
        .join()
        .unwrap_or_else(|_| Err("Le lecteur stderr FFmpeg s’est arrêté anormalement.".to_owned()));
    if stop_requested {
        return Ok(());
    }
    let status = status
        .map_err(|error| format!("Attente de la fermeture de FFmpeg impossible : {error}"))?;
    if !status.success() {
        return Err(format!("FFmpeg a terminé avec le code {status}."));
    }
    frame_result?;
    let stderr_text =
        stderr_result.map_err(|error| format!("Lecture de stderr FFmpeg impossible : {error}"))?;
    if !stderr_text.trim().is_empty() {
        return Err(stderr_text.trim().to_owned());
    }
    Ok(())
}

fn read_video_stderr(mut stderr: impl Read) -> Result<String, String> {
    let mut stderr_bytes = Vec::with_capacity(VIDEO_MAX_STDERR_BYTES);
    let mut stderr_buffer = [0_u8; 8192];
    let mut truncated = false;
    loop {
        match stderr.read(&mut stderr_buffer) {
            Ok(0) => break,
            Ok(read) => {
                let remaining = VIDEO_MAX_STDERR_BYTES.saturating_sub(stderr_bytes.len());
                let kept = read.min(remaining);
                stderr_bytes.extend_from_slice(&stderr_buffer[..kept]);
                truncated |= kept < read;
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    let mut text = String::from_utf8_lossy(&stderr_bytes).into_owned();
    if truncated {
        text.push_str("\n[diagnostic FFmpeg tronqué après 64 Kio]");
    }
    Ok(text)
}

fn is_current_video_generation(current: u64, message: u64) -> bool {
    current == message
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
        ArtifactIoTask::PreparePlayback {
            target,
            source_path,
            video_generation,
            realtime,
            media_generation,
            artifact_id,
            ..
        } => {
            let executable = TrackContentApp::ffmpeg_executable()?;
            let path = source_path.clone().ok_or_else(|| {
                "Aucun fichier vidéo n’est sélectionné pour la lecture.".to_owned()
            })?;
            let metadata = std::fs::metadata(&path).map_err(|error| {
                format!(
                    "Impossible de valider la vidéo {} : {error}",
                    path.display()
                )
            })?;
            if !metadata.is_file() {
                return Err("Le chemin vidéo choisi ne désigne pas un fichier.".to_owned());
            }
            Ok(ArtifactIoOutput::PreparedPlayback {
                source_path: path,
                executable,
                realtime: *realtime,
                created_preview: false,
                target: *target,
                video_generation: *video_generation,
                media_generation: *media_generation,
                artifact_id: artifact_id.clone(),
            })
        }
    }
}

#[cfg(test)]
mod video_playback_lifecycle_tests {
    use super::{
        cached_ffmpeg_executable, is_current_video_generation, resolve_ffmpeg_executable,
        spawn_video_playback_worker,
    };
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn fake_decoder_command(delay_ms: u64, marker: &std::path::Path) -> Command {
        let mut command = crate::system_command::background_command(
            std::env::current_exe().expect("test executable"),
        );
        command
            .arg("fake_decoder_child_entry")
            .arg("--nocapture")
            .env("TRACK_CONTENT_FAKE_DECODER_DELAY_MS", delay_ms.to_string())
            .env("TRACK_CONTENT_FAKE_DECODER_MARKER", marker)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        command
    }

    fn wait_for_marker(marker: &std::path::Path, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if marker.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("fake decoder did not start within {timeout:?}");
    }

    fn wait_for_completion(
        worker: &super::super::VideoPlaybackWorker,
        timeout: Duration,
    ) -> super::super::VideoPlaybackCompletion {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Ok(completion) = worker.completion_rx.try_recv() {
                return completion;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("video playback worker did not complete within {timeout:?}");
    }

    fn wait_for_worker_finish(worker: &super::super::VideoPlaybackWorker, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while !worker.join.is_finished() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(
            worker.join.is_finished(),
            "worker did not finish within {timeout:?}"
        );
    }

    fn unique_marker() -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!("track-content-fake-decoder-{nonce}.marker"))
    }

    #[test]
    fn ffmpeg_resolution_prefers_runtime_bundle_and_preserves_build_fallback() {
        let marker = unique_marker();
        let root = marker.with_extension("bundle");
        let executable = root.join("bin").join("track-content.exe");
        let bundled = root.join("runtime").join("ffmpeg.exe");
        std::fs::create_dir_all(executable.parent().expect("executable parent"))
            .expect("create executable directory");
        std::fs::create_dir_all(bundled.parent().expect("bundle parent"))
            .expect("create runtime directory");
        std::fs::write(&bundled, b"test").expect("create bundled decoder");

        assert_eq!(
            resolve_ffmpeg_executable(Ok(executable), false).expect("bundled decoder"),
            bundled
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn ffmpeg_resolution_uses_debug_fallback_and_reports_missing_packaged_runtime() {
        let marker = unique_marker();
        let executable = marker.with_extension("missing").join("track-content.exe");
        assert_eq!(
            resolve_ffmpeg_executable(Ok(executable.clone()), true).expect("debug PATH fallback"),
            PathBuf::from("ffmpeg")
        );
        let error = resolve_ffmpeg_executable(Ok(executable), false).expect_err("missing runtime");
        assert!(error.contains("runtime/ffmpeg.exe"));
    }

    #[test]
    fn ffmpeg_resolution_cache_runs_discovery_once_and_caches_errors() {
        let cache = OnceLock::new();
        let resolutions = AtomicUsize::new(0);
        for _ in 0..3 {
            let result = cached_ffmpeg_executable(&cache, || {
                resolutions.fetch_add(1, Ordering::SeqCst);
                Ok(PathBuf::from("ffmpeg"))
            });
            assert_eq!(result.expect("cached path"), PathBuf::from("ffmpeg"));
        }
        assert_eq!(resolutions.load(Ordering::SeqCst), 1);

        let error_cache = OnceLock::new();
        let failures = AtomicUsize::new(0);
        for _ in 0..2 {
            assert_eq!(
                cached_ffmpeg_executable(&error_cache, || {
                    failures.fetch_add(1, Ordering::SeqCst);
                    Err("missing runtime".to_owned())
                }),
                Err("missing runtime".to_owned())
            );
        }
        assert_eq!(failures.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn fake_decoder_child_entry() {
        let (Some(delay), Some(marker)) = (
            std::env::var_os("TRACK_CONTENT_FAKE_DECODER_DELAY_MS"),
            std::env::var_os("TRACK_CONTENT_FAKE_DECODER_MARKER"),
        ) else {
            return;
        };
        std::fs::write(marker, std::process::id().to_string()).expect("write startup marker");
        thread::sleep(Duration::from_millis(
            delay.to_string_lossy().parse().expect("delay milliseconds"),
        ));
    }

    #[test]
    fn stopping_slow_decoder_finishes_worker_and_reaps_child() {
        let marker = unique_marker();
        let worker = spawn_video_playback_worker(fake_decoder_command(5_000, &marker), 7, 0)
            .expect("playback worker");
        wait_for_marker(&marker, Duration::from_secs(5));
        let stop_started = Instant::now();
        worker.stop_tx.send(()).expect("signal stop");
        assert!(
            stop_started.elapsed() < Duration::from_millis(50),
            "stop request blocked instead of handing shutdown to the worker",
        );
        let completion = wait_for_completion(&worker, Duration::from_secs(5));
        assert_eq!(completion.generation, 7);
        wait_for_worker_finish(&worker, Duration::from_secs(2));
        worker.join.join().expect("join completed worker");
        let _ = std::fs::remove_file(marker);
    }

    #[test]
    fn naturally_completed_decoder_reports_completion_and_is_joinable() {
        let marker = unique_marker();
        let worker = spawn_video_playback_worker(fake_decoder_command(10, &marker), 11, 0)
            .expect("playback worker");
        wait_for_marker(&marker, Duration::from_secs(10));
        let completion = wait_for_completion(&worker, Duration::from_secs(5));
        assert_eq!(completion.generation, 11);
        wait_for_worker_finish(&worker, Duration::from_secs(2));
        worker.join.join().expect("join completed worker");
        let _ = std::fs::remove_file(marker);
    }

    #[test]
    fn stale_playback_frames_are_rejected_by_generation() {
        assert!(is_current_video_generation(12, 12));
        assert!(!is_current_video_generation(13, 12));
    }
}
