//! Artifact jobs, playback, previews, and stickman exports.

use super::{
    ArtifactAction, ArtifactOutput, ArtifactRecord, Command, ComparisonProbeTarget, Duration,
    OpenOptions, PathBuf, Read, RightPanelTab, STICKMAN_PREVIEW_FPS, STICKMAN_PREVIEW_HEIGHT,
    STICKMAN_PREVIEW_WIDTH, Stdio, StickmanFrameMessage, StickmanPlayer, TrackContentApp,
    TryRecvError, Write, artifact_preview_duration_ms, egui, local_desktop_artifact_path, mpsc,
    read_stickman_rgba_frame,
};

#[derive(Clone, Copy)]
enum PreviewPlayerTarget {
    Stickman,
    MediaViewer,
}

impl TrackContentApp {
    pub(super) fn start_artifact_job(
        &mut self,
        artifact: &ArtifactRecord,
        action: ArtifactAction,
    ) -> bool {
        self.artifacts.jobs.select_project(&self.shell.project_id);
        let is_video = matches!(&action, ArtifactAction::Video);
        if artifact.tool_id != "comparison-preview" {
            self.workspaces.comparison_tasks.preview_pending = None;
            self.workspaces.comparison_tasks.preview_ref = None;
        }
        match self.artifacts.jobs.start(artifact.clone(), action) {
            Ok(()) => {
                self.artifacts.job_status = None;
                if is_video {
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
        }
        if let Some(done) = self.artifacts.jobs.poll() {
            let comparison_preview_target = if done.artifact.tool_id == "comparison-preview" {
                let pending = self.workspaces.comparison_tasks.preview_pending.take();
                let current = pending
                    .as_ref()
                    .is_some_and(|(project_id, target, storage_ref)| {
                        storage_ref == &done.artifact.storage_ref
                            && self.comparison_preview_is_current(project_id, *target, storage_ref)
                    });
                if !current {
                    return;
                }
                pending.map(|(_, target, _)| target)
            } else {
                None
            };
            self.artifacts.job_status = Some(match done.result {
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
                    self.start_video_player(PreviewPlayerTarget::Stickman, false);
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
            });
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
                        if let Some(destination) = rfd::FileDialog::new()
                            .set_title("Enregistrer le résultat")
                            .set_file_name(&artifact.name)
                            .save_file()
                        {
                            self.start_artifact_job(artifact, ArtifactAction::Export(destination));
                        }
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
            if artifact.mime_type.starts_with("text/") || artifact.mime_type == "application/json" {
                ui.collapsing("Consulter le contenu", |ui| {
                    if ui
                        .add_enabled(
                            !self.artifacts.jobs.busy(),
                            egui::Button::new("Charger / actualiser le contenu"),
                        )
                        .clicked()
                    {
                        self.artifacts.text = None;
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
        if !path.is_file() {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Le fichier vidéo sélectionné n’existe plus dans le stockage Desktop.",
            );
            return;
        }
        let duration_ms = self.stickman.stickman_player.active_duration_ms();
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
        let source = match local_desktop_artifact_path(&storage_ref) {
            Ok(path) => path,
            Err(error) => {
                self.artifacts.audio_preview_error = Some(error);
                return;
            }
        };
        let ffmpeg = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => {
                self.artifacts.audio_preview_error = Some(error);
                return;
            }
        };
        let (sender, receiver) = mpsc::channel();
        self.artifacts.audio_preview_receiver = Some(receiver);
        self.artifacts.audio_preview_loading = true;
        std::thread::spawn(move || {
            let result = crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg);
            if let Err(std::sync::mpsc::SendError(Ok(path))) = sender.send(result) {
                let _ = std::fs::remove_file(path);
            }
        });
    }

    pub(super) fn close_artifact_audio_preview(&mut self) -> Result<(), String> {
        let close_result = self.artifacts.audio_player.close();
        if let Some(path) = self.artifacts.audio_preview_wav_path.take() {
            let _ = std::fs::remove_file(path);
        }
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
                .audio_preview_receiver
                .as_ref()
                .map(|receiver| receiver.try_recv());
            match received {
                Some(Ok(Ok(path))) => {
                    self.artifacts.audio_preview_receiver = None;
                    self.artifacts.audio_preview_loading = false;
                    if self.workspaces.comparison_tasks.audio_preview_ref.is_some()
                        && !self.comparison_audio_preview_is_current()
                    {
                        let _ = std::fs::remove_file(path);
                        if let Err(error) = self.close_artifact_audio_preview() {
                            self.artifacts.audio_preview_error = Some(error);
                        }
                        return;
                    }
                    match self.artifacts.audio_player.open(&path) {
                        Ok(duration_ms) => {
                            self.artifacts.audio_preview_wav_path = Some(path);
                            self.artifacts.audio_preview_error = None;
                            self.artifacts.audio_preview_notice = Some(format!(
                                "Aperçu audio prêt · durée maximale {} s.",
                                duration_ms / 1000
                            ));
                        }
                        Err(error) => {
                            let _ = std::fs::remove_file(path);
                            self.artifacts.audio_preview_error = Some(error);
                        }
                    }
                }
                Some(Ok(Err(error))) => {
                    self.artifacts.audio_preview_receiver = None;
                    self.artifacts.audio_preview_loading = false;
                    self.artifacts.audio_preview_error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.artifacts.audio_preview_receiver = None;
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
                        "{:.2} s / {:.2} s · lecture native Windows · aperçu limité à 5 minutes",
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
            }
        });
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
                    self.start_video_player(target, true);
                }
                if ui.button("Recommencer").clicked() {
                    self.stop_video_player(target);
                    self.preview_player_mut(target).playhead_ms = 0;
                    self.start_video_player(target, true);
                }
                if ui.button("Afficher la position").clicked()
                    && !self.preview_player(target).playing
                {
                    self.start_video_player(target, false);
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

    fn start_video_player(&mut self, target: PreviewPlayerTarget, realtime: bool) {
        self.stop_video_player(target);
        self.preview_player_mut(target).error = None;
        let source = match target {
            PreviewPlayerTarget::Stickman => {
                if let Some(path) = self.stickman.stickman_player.external_video_path.clone() {
                    Ok(path)
                } else {
                    self.stickman_preview_file()
                }
            }
            PreviewPlayerTarget::MediaViewer => self
                .media_viewer
                .path
                .clone()
                .ok_or_else(|| "Choisis une vidéo à lire.".to_owned()),
        };
        let source = match source {
            Ok(path) => path,
            Err(error) => {
                self.preview_player_mut(target).error = Some(error);
                return;
            }
        };
        let executable = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => {
                self.preview_player_mut(target).error = Some(error);
                return;
            }
        };
        let player = self.preview_player(target);
        let duration_ms = player.active_duration_ms();
        let last_seek_ms = player.last_seek_ms();
        let start_ms = player.playhead_ms.min(last_seek_ms);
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
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                self.preview_player_mut(target).error =
                    Some(format!("Le décodeur FFmpeg n’a pas démarré : {error}"));
                return;
            }
        };
        let (Some(stdout), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            self.preview_player_mut(target).error =
                Some("Les sorties du décodeur FFmpeg sont indisponibles.".to_owned());
            return;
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
                let mut stderr_text = String::new();
                let _ = stderr.read_to_string(&mut stderr_text);
                let result = decode_result.map_err(|error| error.to_owned());
                let result = if result.is_ok() && !stderr_text.trim().is_empty() {
                    Err(stderr_text.trim().to_owned())
                } else {
                    result
                };
                let _ = frame_tx.send(StickmanFrameMessage::Finished(result));
            });
        if let Err(error) = reader_thread {
            let _ = child.kill();
            let _ = child.wait();
            self.preview_player_mut(target).error =
                Some(format!("Le lecteur vidéo ne démarre pas : {error}"));
            return;
        }
        let player = self.preview_player_mut(target);
        player.frame_rx = Some(frame_rx);
        player.child = Some(child);
        player.playing = true;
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
        let player = self.preview_player_mut(target);
        if let Some(mut child) = player.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        player.frame_rx = None;
        player.playing = false;
    }

    fn stickman_preview_file(&mut self) -> Result<PathBuf, String> {
        if let Some(path) = self.stickman.stickman_player.source_path.as_ref() {
            if path.is_file() {
                return Ok(path.clone());
            }
        }
        let path = std::env::temp_dir().join(format!(
            "track-content-stickman-preview-{}.mp4",
            uuid::Uuid::new_v4()
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| format!("Impossible de créer le cache vidéo temporaire : {error}"))?;
        if let Err(error) = file.write_all(crate::stickman::DEMO_MP4) {
            let _ = std::fs::remove_file(&path);
            return Err(format!("Impossible de préparer l’aperçu vidéo : {error}"));
        }
        self.stickman.stickman_player.source_path = Some(path.clone());
        Ok(path)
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
        self.artifacts.resource_path = None;
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_video(&root)) {
            Ok(path) => {
                self.artifacts.resource_path = Some(path.clone());
                self.shell.notice = Some(format!("MP4 exporté : {path}"));
                self.shell.error = None;
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn export_stickman_manifest(&mut self) {
        self.artifacts.resource_path = None;
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_manifest(&root))
        {
            Ok(path) => {
                self.artifacts.resource_path = Some(path.clone());
                self.shell.notice = Some(format!("Manifeste exporté : {path}"));
                self.shell.error = None;
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn export_stickman_pose(&mut self, pose_index: u8) {
        match Self::stickman_resource_dir()
            .and_then(|root| crate::stickman::export_pose(&root, pose_index))
        {
            Ok(path) => {
                self.artifacts.resource_path = Some(path.clone());
                self.shell.notice = Some(format!("Image exportée : {path}"));
                self.shell.error = None;
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn export_stickman_bundle(&mut self) {
        match Self::stickman_resource_dir().and_then(|root| crate::stickman::export_bundle(&root)) {
            Ok(paths) => {
                self.artifacts.resource_path = paths.first().cloned();
                self.shell.notice = Some(format!(
                    "{} fichiers stickman exportés dans {}",
                    paths.len(),
                    Self::stickman_resource_dir()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default()
                ));
                self.shell.error = None;
            }
            Err(error) => self.shell.error = Some(error),
        }
    }

    pub(super) fn show_stickman_export_location(&self, ui: &mut egui::Ui) {
        if let Some(path) = &self.artifacts.resource_path {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Fichier accessible : {path}"));
                if ui.small_button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(path.clone());
                }
                if path.to_lowercase().ends_with(".mp4") && ui.small_button("Lire le MP4").clicked()
                {
                    if let Err(error) = Command::new("explorer.exe").arg(path).spawn() {
                        ui.colored_label(
                            crate::ui_theme::error(ui),
                            format!("Impossible d’ouvrir le lecteur vidéo : {error}"),
                        );
                    }
                }
                if ui.small_button("Afficher les ressources").clicked() {
                    if let Ok(root) = Self::stickman_resource_dir() {
                        if let Err(error) = Command::new("explorer.exe").arg(root).spawn() {
                            ui.colored_label(
                                crate::ui_theme::error(ui),
                                format!("Impossible d’ouvrir le dossier des ressources : {error}"),
                            );
                        }
                    }
                }
            });
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}
