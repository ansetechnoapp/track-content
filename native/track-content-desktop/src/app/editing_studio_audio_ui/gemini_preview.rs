use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

use super::super::egui;
use crate::audio_preview::{AudioPlayer, PreparedAudioPreview, prepare_audio_preview_wave};

#[derive(Default)]
pub(super) struct GeminiPreview {
    player: AudioPlayer,
    receiver: Option<Receiver<(PathBuf, Result<PreparedAudioPreview, String>)>>,
    source: Option<PathBuf>,
    loading: bool,
    started: bool,
    pub(super) listened: bool,
    pub(super) error: Option<String>,
}

impl GeminiPreview {
    pub(super) fn clear(&mut self) {
        let _ = self.player.close();
        self.receiver = None;
        self.source = None;
        self.loading = false;
        self.started = false;
        self.listened = false;
        self.error = None;
    }

    pub(super) fn load(&mut self, path: PathBuf, ctx: &egui::Context) {
        self.clear();
        self.source = Some(path.clone());
        self.loading = true;
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        let repaint = ctx.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("gemini-audio-preview".into())
            .spawn(move || {
                let result = prepare_audio_preview_wave(&path);
                let _ = tx.send((path, result));
                repaint.request_repaint();
            })
        {
            self.receiver = None;
            self.loading = false;
            self.error = Some(format!("Impossible de préparer l’écoute : {error}"));
        }
    }

    pub(super) fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = self.receiver.as_ref() {
            match rx.try_recv() {
                Ok((path, result)) => {
                    self.receiver = None;
                    self.loading = false;
                    if self.source.as_ref() == Some(&path) {
                        self.error = match result {
                            Ok(prepared) => self.player.open_prepared(prepared).err(),
                            Err(error) => Some(error),
                        };
                    }
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(100)),
                Err(TryRecvError::Disconnected) => {
                    self.receiver = None;
                    self.loading = false;
                    self.error = Some("La préparation audio s’est arrêtée sans résultat.".into());
                }
            }
        }
        if self.player.is_open() {
            if let Err(error) = self.player.refresh() {
                self.error = Some(error);
            }
            let duration = self.player.duration_ms();
            if self.started
                && duration > 0
                && !self.player.is_playing()
                && self.player.position_ms().saturating_add(1) >= duration
            {
                self.listened = true;
            }
            if self.player.is_playing() {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        if self.loading {
            ui.spinner();
            ui.label("Préparation de l’écoute…");
            return;
        }
        if let Some(error) = &self.error {
            ui.colored_label(super::super::editing_studio_theme::ERROR(), error);
        }
        if self.player.is_open() {
            let playing = self.player.is_playing();
            ui.horizontal(|ui| {
                if ui
                    .button(if playing { "Pause" } else { "Écouter" })
                    .clicked()
                {
                    let result = if playing {
                        self.player.pause()
                    } else {
                        self.player.play()
                    };
                    match result {
                        Ok(()) if !playing => self.started = true,
                        Err(e) => self.error = Some(e),
                        _ => {}
                    }
                }
                ui.label(format!(
                    "{:.1} / {:.1} s",
                    self.player.position_ms() as f32 / 1000.0,
                    self.player.duration_ms() as f32 / 1000.0
                ));
            });
        }
    }
}
