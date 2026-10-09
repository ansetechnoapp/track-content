//! Audacity run-output A/B comparison state, playback lifecycle, and UI.

use super::{TrackContentApp, local_desktop_artifact_path};
use eframe::egui;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

type AudacityComparisonPreview = (String, String, PathBuf);

struct AudacityComparisonPlayer {
    storage_ref: String,
    label: String,
    wav_path: PathBuf,
    player: crate::audio_preview::AudioPlayer,
}

#[derive(Default)]
pub(super) struct AudacityComparisonState {
    run_id: String,
    selection: BTreeSet<String>,
    players: Vec<AudacityComparisonPlayer>,
    receiver: Option<Receiver<Result<Vec<AudacityComparisonPreview>, String>>>,
    loading: bool,
    error: Option<String>,
}

impl AudacityComparisonState {
    pub(super) fn is_active(&self) -> bool {
        self.loading || !self.players.is_empty()
    }
}

impl TrackContentApp {
    pub(super) fn audacity_comparison_error(&self) -> Option<String> {
        self.audacity.comparison.error.clone()
    }

    pub(super) fn audacity_comparison_screen(
        &mut self,
        ui: &mut egui::Ui,
        run_id: &str,
        candidates: &[(String, String, String)],
    ) {
        if self.audacity.comparison.run_id != run_id {
            self.close_audacity_comparison();
            self.audacity.comparison.selection.clear();
            self.audacity.comparison.run_id = run_id.to_owned();
        }
        let available_refs: BTreeSet<String> = candidates
            .iter()
            .map(|(_, storage_ref, _)| storage_ref.clone())
            .collect();
        self.audacity
            .comparison
            .selection
            .retain(|storage_ref| available_refs.contains(storage_ref));
        let mut start_requested = false;
        let mut play_requested = false;
        let mut stop_requested = false;
        let mut close_requested = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Comparer les sorties audio du run").strong());
            ui.small("Choisis de deux à quatre fichiers audio déjà produits par ce run. Desktop vérifie leurs empreintes et prépare une lecture commune; aucun nouveau traitement n’est lancé.");
            if candidates.is_empty() {
                ui.label("Ce run ne contient pas deux sorties audio admissibles (32 Mio maximum par fichier).");
            }
            for (name, storage_ref, _) in candidates {
                let mut selected = self.audacity.comparison.selection.contains(storage_ref);
                if ui.checkbox(&mut selected, name).changed() {
                    if selected {
                        if self.audacity.comparison.selection.len() < 4 {
                            self.audacity
                                .comparison
                                .selection
                                .insert(storage_ref.clone());
                        } else {
                            self.audacity.comparison.error = Some(
                                "La comparaison accepte au maximum quatre sorties audio."
                                    .to_owned(),
                            );
                        }
                    } else {
                        self.audacity.comparison.selection.remove(storage_ref);
                    }
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} sortie(s) sélectionnée(s)",
                    self.audacity.comparison.selection.len()
                ));
                if ui
                    .add_enabled(
                        (2..=4).contains(&self.audacity.comparison.selection.len())
                            && !self.audacity.comparison.loading,
                        egui::Button::new("Préparer A/B"),
                    )
                    .clicked()
                {
                    start_requested = true;
                }
                if self.audacity.comparison.loading {
                    ui.spinner();
                    ui.label("Vérification SHA-256 et préparation séquentielle des lecteurs…");
                }
                if ui
                    .add_enabled(
                        self.audacity.comparison.players.len() >= 2,
                        egui::Button::new("Tout lire ensemble"),
                    )
                    .clicked()
                {
                    play_requested = true;
                }
                if ui
                    .add_enabled(
                        !self.audacity.comparison.players.is_empty(),
                        egui::Button::new("Arrêter tout"),
                    )
                    .clicked()
                {
                    stop_requested = true;
                }
                if ui
                    .add_enabled(
                        !self.audacity.comparison.players.is_empty(),
                        egui::Button::new("Fermer la comparaison"),
                    )
                    .clicked()
                {
                    close_requested = true;
                }
            });
            let mut volume_errors = Vec::new();
            for candidate in &mut self.audacity.comparison.players {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&candidate.label);
                    if ui.small_button("Copier la référence").clicked() {
                        ui.ctx().copy_text(candidate.storage_ref.clone());
                    }
                    let mut volume = candidate.player.volume_percent();
                    if ui
                        .add(egui::Slider::new(&mut volume, 0..=100).text("Volume"))
                        .changed()
                    {
                        if let Err(error) = candidate.player.set_volume_percent(volume) {
                            volume_errors.push(error);
                        }
                    }
                    let duration = candidate.player.duration_ms();
                    if duration > 0 {
                        ui.add(
                            egui::ProgressBar::new(
                                candidate.player.position_ms() as f32 / duration as f32,
                            )
                            .text(format!(
                                "{} / {} s",
                                candidate.player.position_ms() / 1_000,
                                duration / 1_000
                            )),
                        );
                    }
                });
            }
            if !volume_errors.is_empty() {
                self.audacity.comparison.error = Some(volume_errors.join(" · "));
            }
            if let Some(error) = &self.audacity.comparison.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        });
        if start_requested {
            let selected = candidates
                .iter()
                .filter(|(_, storage_ref, _)| {
                    self.audacity.comparison.selection.contains(storage_ref)
                })
                .cloned()
                .collect();
            self.start_audacity_comparison(selected);
        }
        if play_requested {
            self.play_audacity_comparison();
        }
        if stop_requested {
            self.stop_audacity_comparison();
        }
        if close_requested {
            self.close_audacity_comparison();
        }
    }

    fn start_audacity_comparison(&mut self, selected: Vec<(String, String, String)>) {
        if let Err(error) = self.close_audio_previews() {
            self.audacity.comparison.error = Some(error);
            return;
        }
        self.audacity.comparison.error = None;
        if !(2..=4).contains(&selected.len()) {
            self.audacity.comparison.error = Some(
                "Sélectionne de deux à quatre sorties audio admissibles dans le run courant."
                    .to_owned(),
            );
            return;
        }
        let ffmpeg = match Self::ffmpeg_executable() {
            Ok(path) => path,
            Err(error) => {
                self.audacity.comparison.error = Some(error);
                return;
            }
        };
        let mut inputs = Vec::new();
        for (name, storage_ref, expected_sha256) in selected {
            let source = match local_desktop_artifact_path(&storage_ref) {
                Ok(path) => path,
                Err(error) => {
                    self.audacity.comparison.error = Some(error);
                    return;
                }
            };
            match std::fs::metadata(&source) {
                Ok(metadata)
                    if metadata.is_file()
                        && metadata.len() > 0
                        && metadata.len() <= 32 * 1024 * 1024 => {}
                Ok(_) => {
                    self.audacity.comparison.error = Some(format!(
                        "Le fichier {name} doit être non vide et faire 32 Mio maximum."
                    ));
                    return;
                }
                Err(error) => {
                    self.audacity.comparison.error =
                        Some(format!("Impossible de lire {name} dans Desktop : {error}"));
                    return;
                }
            }
            inputs.push((name, storage_ref, source, expected_sha256));
        }
        let (sender, receiver) = mpsc::channel();
        self.audacity.comparison.receiver = Some(receiver);
        self.audacity.comparison.loading = true;
        std::thread::spawn(move || {
            let mut prepared: Vec<AudacityComparisonPreview> = Vec::new();
            let mut total_preview_bytes = 0u64;
            let mut failure = None;
            for (name, storage_ref, source, expected_sha256) in inputs {
                match crate::audio_preview::prepare_preview(&source, &expected_sha256, &ffmpeg) {
                    Ok(path) => match std::fs::metadata(&path) {
                        Ok(metadata)
                            if total_preview_bytes.saturating_add(metadata.len())
                                <= 64 * 1024 * 1024 =>
                        {
                            total_preview_bytes += metadata.len();
                            prepared.push((storage_ref, name, path));
                        }
                        Ok(_) => {
                            let _ = std::fs::remove_file(&path);
                            failure = Some("Le cache WAV dépasserait 64 Mio; réduis le nombre ou la durée des sorties comparées.".to_owned());
                            break;
                        }
                        Err(error) => {
                            let _ = std::fs::remove_file(&path);
                            failure = Some(format!(
                                "Impossible de vérifier le cache WAV de {name} : {error}"
                            ));
                            break;
                        }
                    },
                    Err(error) => {
                        failure = Some(format!("{name} : {error}"));
                        break;
                    }
                }
            }
            if let Some(error) = failure {
                for (_, _, path) in prepared {
                    let _ = std::fs::remove_file(path);
                }
                let _ = sender.send(Err(error));
            } else if let Err(std::sync::mpsc::SendError(Ok(prepared))) = sender.send(Ok(prepared))
            {
                for (_, _, path) in prepared {
                    let _ = std::fs::remove_file(path);
                }
            }
        });
    }

    pub(super) fn poll_audacity_comparison(&mut self, ctx: &egui::Context) {
        if self.audacity.comparison.loading {
            let received = self
                .audacity
                .comparison
                .receiver
                .as_ref()
                .map(Receiver::try_recv);
            match received {
                Some(Ok(Ok(previews))) => {
                    self.audacity.comparison.receiver = None;
                    self.audacity.comparison.loading = false;
                    let mut pending_previews = previews.into_iter();
                    let mut open_error = None;
                    while let Some((storage_ref, label, wav_path)) = pending_previews.next() {
                        let mut player = crate::audio_preview::AudioPlayer::default();
                        match player.open(&wav_path) {
                            Ok(_) => {
                                self.audacity
                                    .comparison
                                    .players
                                    .push(AudacityComparisonPlayer {
                                        storage_ref,
                                        label,
                                        wav_path,
                                        player,
                                    })
                            }
                            Err(error) => {
                                let _ = std::fs::remove_file(&wav_path);
                                open_error = Some(error);
                                break;
                            }
                        }
                    }
                    if let Some(error) = open_error {
                        let mut close_errors = Vec::new();
                        for (_, _, wav_path) in pending_previews {
                            let _ = std::fs::remove_file(wav_path);
                        }
                        for mut candidate in self.audacity.comparison.players.drain(..) {
                            if let Err(close_error) = candidate.player.close() {
                                close_errors.push(close_error);
                            }
                            let _ = std::fs::remove_file(candidate.wav_path);
                        }
                        self.audacity.comparison.error = Some(if close_errors.is_empty() {
                            error
                        } else {
                            format!(
                                "{error} Fermeture des lecteurs : {}",
                                close_errors.join(" · ")
                            )
                        });
                    } else if self.audacity.comparison.players.len() < 2 {
                        let mut close_errors = Vec::new();
                        for mut candidate in self.audacity.comparison.players.drain(..) {
                            if let Err(error) = candidate.player.close() {
                                close_errors.push(error);
                            }
                            let _ = std::fs::remove_file(candidate.wav_path);
                        }
                        let message = "Moins de deux sorties ont pu être ouvertes; vérifie le run puis réessaie.";
                        self.audacity.comparison.error = Some(if close_errors.is_empty() {
                            message.to_owned()
                        } else {
                            format!(
                                "{message} Fermeture des lecteurs : {}",
                                close_errors.join(" · ")
                            )
                        });
                    }
                }
                Some(Ok(Err(error))) => {
                    self.audacity.comparison.receiver = None;
                    self.audacity.comparison.loading = false;
                    self.audacity.comparison.error = Some(error);
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.audacity.comparison.receiver = None;
                    self.audacity.comparison.loading = false;
                    self.audacity.comparison.error = Some(
                        "La préparation de la comparaison Audacity s’est arrêtée sans résultat."
                            .to_owned(),
                    );
                }
                Some(Err(TryRecvError::Empty)) | None => {}
            }
        }
        for candidate in &mut self.audacity.comparison.players {
            if let Err(error) = candidate.player.refresh() {
                self.audacity.comparison.error = Some(error);
            }
        }
        if self.audacity.comparison.loading
            || self
                .audacity
                .comparison
                .players
                .iter()
                .any(|candidate| candidate.player.is_playing())
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn play_audacity_comparison(&mut self) {
        let mut errors = Vec::new();
        for candidate in &mut self.audacity.comparison.players {
            if let Err(error) = candidate.player.stop() {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            for candidate in &mut self.audacity.comparison.players {
                if let Err(error) = candidate.player.play() {
                    errors.push(error);
                }
            }
        }
        if !errors.is_empty() {
            for candidate in &mut self.audacity.comparison.players {
                let _ = candidate.player.stop();
            }
        }
        self.audacity.comparison.error = (!errors.is_empty()).then(|| errors.join(" · "));
    }

    fn stop_audacity_comparison(&mut self) {
        let mut errors = Vec::new();
        for candidate in &mut self.audacity.comparison.players {
            if let Err(error) = candidate.player.stop() {
                errors.push(error);
            }
        }
        self.audacity.comparison.error = (!errors.is_empty()).then(|| errors.join(" · "));
    }

    pub(super) fn close_audacity_comparison(&mut self) {
        self.audacity.comparison.receiver = None;
        self.audacity.comparison.loading = false;
        let mut close_errors = Vec::new();
        for mut candidate in self.audacity.comparison.players.drain(..) {
            if let Err(error) = candidate.player.close() {
                close_errors.push(error);
            }
            let _ = std::fs::remove_file(candidate.wav_path);
        }
        self.audacity.comparison.error = (!close_errors.is_empty()).then(|| {
            format!(
                "Fermeture des lecteurs audio : {}",
                close_errors.join(" · ")
            )
        });
    }

    pub(super) fn clear_audacity_comparison_context(&mut self) {
        self.close_audacity_comparison();
        self.audacity.comparison.selection.clear();
        self.audacity.comparison.run_id.clear();
    }
}
