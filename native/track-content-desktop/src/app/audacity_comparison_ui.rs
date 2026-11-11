//! Audacity run-output A/B comparison state, playback lifecycle, and UI.

use super::{TrackContentApp, local_desktop_artifact_path};
use eframe::egui;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

struct AudacityComparisonPreview {
    storage_ref: String,
    label: String,
    wav_path: PathBuf,
    prepared: Option<crate::audio_preview::PreparedAudioPreview>,
    cleanup_sender: Sender<AudacityWavCleanupResult>,
    cleanup_pending: Arc<AtomicUsize>,
}

impl Drop for AudacityComparisonPreview {
    fn drop(&mut self) {
        queue_audacity_wav_cleanup(
            self.wav_path.clone(),
            self.cleanup_sender.clone(),
            self.cleanup_pending.clone(),
        );
    }
}

struct AudacityComparisonWorkerMessage {
    project_id: String,
    run_id: String,
    generation: u64,
    selected_refs: Vec<String>,
    result: Result<Vec<AudacityComparisonPreview>, String>,
}

struct AudacityWavCleanupResult {
    path: PathBuf,
    result: Result<(), String>,
}

struct AudacityComparisonPlayer {
    storage_ref: String,
    label: String,
    player: crate::audio_preview::AudioPlayer,
}

#[derive(Default)]
pub(super) struct AudacityComparisonState {
    run_id: String,
    generation: u64,
    selection: BTreeSet<String>,
    players: Vec<AudacityComparisonPlayer>,
    receiver: Option<Receiver<AudacityComparisonWorkerMessage>>,
    cancel: Option<Arc<AtomicBool>>,
    loading: bool,
    error: Option<String>,
    cleanup_sender: Option<Sender<AudacityWavCleanupResult>>,
    cleanup_receiver: Option<Receiver<AudacityWavCleanupResult>>,
    cleanup_pending: Arc<AtomicUsize>,
    cleanup_retry_paths: Vec<PathBuf>,
    cleanup_error: Option<String>,
}

impl AudacityComparisonState {
    pub(super) fn is_active(&self) -> bool {
        self.loading || !self.players.is_empty()
    }
}

fn queue_audacity_wav_cleanup(
    path: PathBuf,
    sender: Sender<AudacityWavCleanupResult>,
    pending: Arc<AtomicUsize>,
) {
    pending.fetch_add(1, Ordering::Relaxed);
    let worker_path = path.clone();
    let worker_sender = sender.clone();
    let spawn_result = std::thread::Builder::new()
        .name("audacity-wav-cleanup".to_owned())
        .spawn(move || {
            let result = match std::fs::remove_file(&worker_path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(format!(
                    "Impossible de supprimer le WAV temporaire {} : {error}",
                    worker_path.display()
                )),
            };
            let _ = worker_sender.send(AudacityWavCleanupResult {
                path: worker_path,
                result,
            });
        });
    if let Err(error) = spawn_result {
        let _ = sender.send(AudacityWavCleanupResult {
            path,
            result: Err(format!(
                "Impossible de démarrer le nettoyage du WAV temporaire : {error}"
            )),
        });
    }
}

impl TrackContentApp {
    pub(super) fn audacity_comparison_error(&self) -> Option<String> {
        self.audacity.comparison.error.clone()
    }

    fn ensure_audacity_wav_cleanup_channel(&mut self) -> Sender<AudacityWavCleanupResult> {
        if self.audacity.comparison.cleanup_sender.is_none() {
            let (sender, receiver) = mpsc::channel();
            self.audacity.comparison.cleanup_sender = Some(sender);
            self.audacity.comparison.cleanup_receiver = Some(receiver);
        }
        match self.audacity.comparison.cleanup_sender.clone() {
            Some(sender) => sender,
            None => {
                let (sender, receiver) = mpsc::channel();
                self.audacity.comparison.cleanup_sender = Some(sender.clone());
                self.audacity.comparison.cleanup_receiver = Some(receiver);
                sender
            }
        }
    }

    fn retry_audacity_wav_cleanup(&mut self) {
        let paths = std::mem::take(&mut self.audacity.comparison.cleanup_retry_paths);
        if paths.is_empty() {
            return;
        }
        self.audacity.comparison.cleanup_error = None;
        let sender = self.ensure_audacity_wav_cleanup_channel();
        let pending = self.audacity.comparison.cleanup_pending.clone();
        for path in paths {
            queue_audacity_wav_cleanup(path, sender.clone(), pending.clone());
        }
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
                if ui
                    .add_enabled(
                        !self.audacity.comparison.loading,
                        egui::Checkbox::new(&mut selected, name),
                    )
                    .changed()
                {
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
                        egui::Button::new(if self.audacity.comparison.error.is_some() {
                            "Réessayer A/B"
                        } else {
                            "Préparer A/B"
                        }),
                    )
                    .clicked()
                {
                    start_requested = true;
                }
                if self.audacity.comparison.loading {
                    ui.spinner();
                    ui.label("Vérification des fichiers, SHA-256 et préparation des lecteurs…");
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
            if let Some(error) = &self.audacity.comparison.cleanup_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if !self.audacity.comparison.cleanup_retry_paths.is_empty()
                && ui
                    .small_button("Réessayer le nettoyage des WAV temporaires")
                    .clicked()
            {
                self.retry_audacity_wav_cleanup();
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
        if !(2..=4).contains(&selected.len()) {
            self.audacity.comparison.error = Some(
                "Sélectionne de deux à quatre sorties audio admissibles dans le run courant."
                    .to_owned(),
            );
            return;
        }
        let mut inputs = Vec::new();
        for (name, storage_ref, expected_sha256) in selected {
            inputs.push((name, storage_ref, expected_sha256));
        }
        if let Err(error) = self.close_audio_previews() {
            self.audacity.comparison.error = Some(error);
            return;
        }
        self.audacity.comparison.error = None;
        let project_id = self.shell.project_id.clone();
        let run_id = self.audacity.comparison.run_id.clone();
        let generation = self.audacity.comparison.generation;
        let mut selected_refs = inputs
            .iter()
            .map(|(_, storage_ref, _)| storage_ref.clone())
            .collect::<Vec<_>>();
        selected_refs.sort();
        let cleanup_sender = self.ensure_audacity_wav_cleanup_channel();
        let cleanup_pending = self.audacity.comparison.cleanup_pending.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (sender, receiver) = mpsc::channel();
        self.audacity.comparison.receiver = Some(receiver);
        self.audacity.comparison.cancel = Some(cancelled);
        self.audacity.comparison.loading = true;
        let spawn_result = std::thread::Builder::new()
            .name("audacity-comparison-preview".to_owned())
            .spawn(move || {
                let result = (|| {
                    let ffmpeg = TrackContentApp::ffmpeg_executable()?;
                    let mut prepared: Vec<AudacityComparisonPreview> = Vec::new();
                    let mut total_preview_bytes = 0u64;
                    for (name, storage_ref, expected_sha256) in inputs {
                        if worker_cancelled.load(Ordering::Acquire) {
                            return Err("La préparation de la comparaison Audacity a été annulée.".to_owned());
                        }
                        let source = local_desktop_artifact_path(&storage_ref)
                            .map_err(|error| format!("{name} : {error}"))?;
                        let metadata = std::fs::metadata(&source).map_err(|error| {
                            format!("Impossible de lire les métadonnées de {name} dans Desktop : {error}")
                        })?;
                        if !metadata.is_file()
                            || metadata.len() == 0
                            || metadata.len() > 32 * 1024 * 1024
                        {
                            return Err(format!(
                                "Le fichier {name} doit être non vide et faire 32 Mio maximum."
                            ));
                        }
                        let wav_path = crate::audio_preview::prepare_preview_cancellable(
                            &source,
                            &expected_sha256,
                            &ffmpeg,
                            Some(&worker_cancelled),
                        )
                        .map_err(|error| format!("{name} : {error}"))?;
                        let mut preview = AudacityComparisonPreview {
                            storage_ref,
                            label: name.clone(),
                            wav_path: wav_path.clone(),
                            prepared: None,
                            cleanup_sender: cleanup_sender.clone(),
                            cleanup_pending: cleanup_pending.clone(),
                        };
                        let metadata = std::fs::metadata(&wav_path).map_err(|error| {
                            format!("Impossible de vérifier le cache WAV de {name} : {error}")
                        })?;
                        if total_preview_bytes.saturating_add(metadata.len()) > 64 * 1024 * 1024 {
                            return Err("Le cache WAV dépasserait 64 Mio; réduis le nombre ou la durée des sorties comparées.".to_owned());
                        }
                        total_preview_bytes += metadata.len();
                        preview.prepared = Some(
                            crate::audio_preview::prepare_audio_preview_wave(&wav_path)
                                .map_err(|error| format!("{name} : {error}"))?,
                        );
                        prepared.push(preview);
                    }
                    Ok(prepared)
                })();
                let _ = sender.send(AudacityComparisonWorkerMessage {
                    project_id,
                    run_id,
                    generation,
                    selected_refs,
                    result,
                });
            });
        if let Err(error) = spawn_result {
            self.audacity.comparison.receiver = None;
            self.audacity.comparison.cancel = None;
            self.audacity.comparison.loading = false;
            self.audacity.comparison.error = Some(format!(
                "Impossible de démarrer la préparation de la comparaison Audacity : {error}"
            ));
        }
    }

    pub(super) fn poll_audacity_comparison(&mut self, ctx: &egui::Context) {
        let mut cleanup_results = Vec::new();
        if let Some(receiver) = &self.audacity.comparison.cleanup_receiver {
            loop {
                match receiver.try_recv() {
                    Ok(result) => cleanup_results.push(result),
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        for cleanup in cleanup_results {
            self.audacity
                .comparison
                .cleanup_pending
                .fetch_sub(1, Ordering::AcqRel);
            match cleanup.result {
                Ok(()) => {
                    self.audacity
                        .comparison
                        .cleanup_retry_paths
                        .retain(|path| path != &cleanup.path);
                    if self.audacity.comparison.cleanup_retry_paths.is_empty() {
                        self.audacity.comparison.cleanup_error = None;
                    }
                }
                Err(error) => {
                    if !self
                        .audacity
                        .comparison
                        .cleanup_retry_paths
                        .contains(&cleanup.path)
                    {
                        self.audacity
                            .comparison
                            .cleanup_retry_paths
                            .push(cleanup.path);
                    }
                    self.audacity.comparison.cleanup_error = Some(error);
                }
            }
        }
        if self.audacity.comparison.loading {
            let received = self
                .audacity
                .comparison
                .receiver
                .as_ref()
                .map(Receiver::try_recv);
            match received {
                Some(Ok(message)) => {
                    self.audacity.comparison.receiver = None;
                    self.audacity.comparison.cancel = None;
                    self.audacity.comparison.loading = false;
                    let mut current_selection = self
                        .audacity
                        .comparison
                        .selection
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>();
                    current_selection.sort();
                    let is_current = message.project_id == self.shell.project_id
                        && message.run_id == self.audacity.comparison.run_id
                        && message.generation == self.audacity.comparison.generation
                        && message.selected_refs == current_selection;
                    if !is_current {
                        drop(message);
                        self.audacity.comparison.error = Some(
                            "Le projet, le run ou la sélection a changé pendant la préparation; les résultats périmés ont été ignorés. Relance la comparaison.".to_owned(),
                        );
                    } else {
                        match message.result {
                            Err(error) => self.audacity.comparison.error = Some(error),
                            Ok(previews) => {
                                let mut open_error = None;
                                for mut preview in previews {
                                    let prepared = match preview.prepared.take() {
                                        Some(prepared) => prepared,
                                        None => {
                                            open_error = Some(
                                                "Le worker n’a pas préparé les données PCM du WAV."
                                                    .to_owned(),
                                            );
                                            break;
                                        }
                                    };
                                    let mut player = crate::audio_preview::AudioPlayer::default();
                                    match player.open_prepared(prepared) {
                                        Ok(_) => self.audacity.comparison.players.push(
                                            AudacityComparisonPlayer {
                                                storage_ref: preview.storage_ref.clone(),
                                                label: preview.label.clone(),
                                                player,
                                            },
                                        ),
                                        Err(error) => {
                                            open_error = Some(error);
                                            break;
                                        }
                                    }
                                }
                                if let Some(error) = open_error {
                                    let mut close_errors = Vec::new();
                                    for mut candidate in self.audacity.comparison.players.drain(..)
                                    {
                                        if let Err(close_error) = candidate.player.close() {
                                            close_errors.push(close_error);
                                        }
                                    }
                                    self.audacity.comparison.error =
                                        Some(if close_errors.is_empty() {
                                            error
                                        } else {
                                            format!(
                                                "{error} Fermeture des lecteurs : {}",
                                                close_errors.join(" · ")
                                            )
                                        });
                                } else if self.audacity.comparison.players.len() < 2 {
                                    let mut close_errors = Vec::new();
                                    for mut candidate in self.audacity.comparison.players.drain(..)
                                    {
                                        if let Err(error) = candidate.player.close() {
                                            close_errors.push(error);
                                        }
                                    }
                                    let message = "Moins de deux sorties ont pu être ouvertes; vérifie le run puis réessaie.";
                                    self.audacity.comparison.error =
                                        Some(if close_errors.is_empty() {
                                            message.to_owned()
                                        } else {
                                            format!(
                                                "{message} Fermeture des lecteurs : {}",
                                                close_errors.join(" · ")
                                            )
                                        });
                                }
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                Some(Err(TryRecvError::Disconnected)) => {
                    self.audacity.comparison.receiver = None;
                    self.audacity.comparison.cancel = None;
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
                .cleanup_pending
                .load(Ordering::Acquire)
                > 0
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
        if let Some(cancel) = self.audacity.comparison.cancel.take() {
            cancel.store(true, Ordering::Release);
        }
        self.audacity.comparison.generation = self.audacity.comparison.generation.wrapping_add(1);
        self.audacity.comparison.receiver = None;
        self.audacity.comparison.loading = false;
        let mut close_errors = Vec::new();
        for mut candidate in self.audacity.comparison.players.drain(..) {
            if let Err(error) = candidate.player.close() {
                close_errors.push(error);
            }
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
