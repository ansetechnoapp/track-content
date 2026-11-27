use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::super::{
    app_state::{AudioTtsStatus, EditingStudioUiState},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{ProjectAudioResult, Workspace as StudioWorkspace};

struct ProjectAudioResultsMessage {
    project_id: String,
    result: Result<Vec<ProjectAudioResult>, String>,
}

pub(crate) struct ProjectAudioResultsState {
    pub(crate) loaded_project_id: String,
    pub(crate) results: Vec<ProjectAudioResult>,
    pub(crate) loading: bool,
    pub(crate) error: Option<String>,
    receiver: Option<Receiver<ProjectAudioResultsMessage>>,
    expanded: bool,
}

impl Default for ProjectAudioResultsState {
    fn default() -> Self {
        Self {
            loaded_project_id: String::new(),
            results: Vec::new(),
            loading: false,
            error: None,
            receiver: None,
            expanded: false,
        }
    }
}

pub(super) fn render_project_audio_results(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let project_id = workspace.project_id.clone();
    if editor_ui.project_audio_results.loaded_project_id != project_id {
        let state = &mut editor_ui.project_audio_results;
        state.loaded_project_id = project_id.clone();
        state.results.clear();
        state.error = None;
        state.receiver = None;
        state.loading = false;
        request_refresh(ctx, editor_ui, &project_id);
    }
    poll_refresh(ctx, editor_ui);

    let pending_request_id = editor_ui
        .audio_tts_duo
        .pending_result_request_id
        .clone()
        .filter(|_| editor_ui.audio_tts_duo.project_id == project_id);
    if let Some(request_id) = pending_request_id {
        if let Some(result) = editor_ui
            .project_audio_results
            .results
            .iter()
            .find(|result| result.request_id == request_id)
            .cloned()
        {
            editor_ui.audio_tts_duo.pending_result_request_id = None;
            editor_ui.audio_tts_duo.result_refresh_attempts = 0;
            if editor_ui.audio_voice_generator.open {
                open_project_result(ctx, workspace, editor_ui, result, true);
            }
        } else if !editor_ui.project_audio_results.loading {
            if editor_ui.audio_tts_duo.result_refresh_attempts < 2 {
                editor_ui.audio_tts_duo.result_refresh_attempts += 1;
                request_refresh(ctx, editor_ui, &project_id);
            } else {
                editor_ui.audio_tts_duo.pending_result_request_id = None;
                editor_ui.audio_tts_error = Some(
                    "La génération est terminée, mais son reçu local n’apparaît pas dans Sources. Vérifie le reçu sous project/<folderId>/production/audio/ et le MP3 sous medias/<folderId>/02_generations/voix/.".to_owned(),
                );
            }
        }
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let count = editor_ui.project_audio_results.results.len();
        let disclosure = if editor_ui.project_audio_results.expanded { "▾" } else { "▸" };
        if ui
            .small_button(format!("{disclosure} Rendus de production · {count}"))
            .clicked()
        {
            editor_ui.project_audio_results.expanded = !editor_ui.project_audio_results.expanded;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let refresh = ui.add_enabled(
                !editor_ui.project_audio_results.loading,
                egui::Button::new("Actualiser").small(),
            );
            if refresh.clicked() {
                request_refresh(ctx, editor_ui, &project_id);
            }
        });
    });

    if !editor_ui.project_audio_results.expanded {
        return;
    }

    if editor_ui.project_audio_results.loading {
        ui.label(
            egui::RichText::new("Vérification des reçus et empreintes du projet…")
                .small()
                .color(TEXT_MUTED()),
        );
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    if let Some(error) = editor_ui.project_audio_results.error.as_deref() {
        ui.colored_label(WARNING(), format!("Actualisation impossible : {error}"));
    }

    let active_composition = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == project_id);
    let active_composition_id =
        active_composition.map(|composition| composition.composition_id.clone());
    let results = editor_ui.project_audio_results.results.clone();
    if results.is_empty() && !editor_ui.project_audio_results.loading {
        ui.label(
            egui::RichText::new("Aucun rendu en attente dans ce projet.")
                .small()
                .color(TEXT_MUTED()),
        );
        return;
    }

    for result in results {
        let inserted_for_composition = active_composition.is_some_and(|composition| {
            super::project_audio_clip_id(composition, &result.audio.sha256).is_some()
        });
        let approved_for_composition = result.review_status.as_deref() == Some("approved")
            && result.review_composition_id.as_deref() == active_composition_id.as_deref();
        egui::Frame::new()
            .fill(PANEL_RAISED())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(RADIUS_CONTROL)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&result.title).strong().color(TEXT()));
                    let status = if inserted_for_composition {
                        "Déjà insérée dans ce montage"
                    } else if approved_for_composition {
                        "Validée · prête à insérer"
                    } else if result.review_status.as_deref() == Some("approved") {
                        "À réécouter pour ce montage"
                    } else {
                        "À écouter"
                    };
                    ui.label(egui::RichText::new(status).small().color(if approved_for_composition || inserted_for_composition { ACCENT() } else { WARNING() }));
                });
                ui.label(
                    egui::RichText::new(format!(
                        "{}  ·  {}  ·  {} répliques  ·  {} mots",
                        duration_label(result.audio.duration_seconds),
                        result.engine,
                        result.turn_count,
                        result.text_audit.word_count,
                    ))
                    .small()
                    .color(TEXT_MUTED()),
                );
                let voices = result
                    .voices
                    .iter()
                    .map(|voice| format!("{} · {}", voice.speaker_label, voice.voice_label))
                    .collect::<Vec<_>>()
                    .join("  +  ");
                ui.label(egui::RichText::new(voices).small().color(TEXT_MUTED()));
                if result.word_timing_status != "complete" {
                    ui.colored_label(
                        WARNING(),
                        result
                            .word_timing_warning
                            .as_deref()
                            .unwrap_or("Les repères mot à mot ne sont pas complets; le SRT par réplique reste disponible."),
                    );
                }
                ui.add_space(4.0);
                let action = if inserted_for_composition {
                    "Voir le rendu"
                } else if approved_for_composition {
                    "Reprendre le rendu"
                } else {
                    "Écouter et valider"
                };
                let has_composition = active_composition_id.is_some();
                if ui
                    .add_enabled(
                        has_composition && !editor_ui.project_audio_results.loading,
                        egui::Button::new(egui::RichText::new(action).strong().color(ACCENT()))
                            .stroke(egui::Stroke::new(1.0, ACCENT())),
                    )
                    .clicked()
                {
                    open_project_result(ctx, workspace, editor_ui, result.clone(), true);
                }
                if !has_composition {
                    ui.label(egui::RichText::new("Ouvre une composition du projet pour écouter et valider ce rendu.").small().color(TEXT_MUTED()));
                }
            });
        ui.add_space(6.0);
    }
}

pub(super) fn request_refresh(
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    project_id: &str,
) {
    if project_id.trim().is_empty() || editor_ui.project_audio_results.loading {
        return;
    }
    let project_id = project_id.to_owned();
    if editor_ui.project_audio_results.loaded_project_id != project_id {
        editor_ui.project_audio_results.loaded_project_id = project_id.clone();
        editor_ui.project_audio_results.results.clear();
    }
    let (sender, receiver) = mpsc::channel();
    let worker_project_id = project_id.clone();
    let repaint = ctx.clone();
    editor_ui.project_audio_results.loading = true;
    editor_ui.project_audio_results.error = None;
    editor_ui.project_audio_results.receiver = Some(receiver);
    let spawn = std::thread::Builder::new()
        .name("studio-project-audio-results".to_owned())
        .spawn(move || {
            let result = crate::editing_studio::load_project_audio_results(&worker_project_id);
            let _ = sender.send(ProjectAudioResultsMessage {
                project_id: worker_project_id,
                result,
            });
            repaint.request_repaint();
        });
    if let Err(error) = spawn {
        editor_ui.project_audio_results.loading = false;
        editor_ui.project_audio_results.receiver = None;
        editor_ui.project_audio_results.error = Some(format!(
            "Impossible de démarrer la vérification locale : {error}"
        ));
    }
}

pub(super) fn update_project_audio_result_review(
    editor_ui: &mut EditingStudioUiState,
    request_id: &str,
    review_status: &str,
    composition_id: &str,
) -> bool {
    if let Some(result) = editor_ui
        .project_audio_results
        .results
        .iter_mut()
        .find(|result| result.request_id == request_id)
    {
        result.review_status = Some(review_status.to_owned());
        result.review_composition_id = Some(composition_id.to_owned());
        true
    } else {
        false
    }
}

fn poll_refresh(ctx: &egui::Context, editor_ui: &mut EditingStudioUiState) {
    let message = editor_ui
        .project_audio_results
        .receiver
        .as_ref()
        .and_then(|receiver| match receiver.try_recv() {
            Ok(message) => Some(Ok(message)),
            Err(TryRecvError::Disconnected) => Some(Err(())),
            Err(TryRecvError::Empty) => None,
        });
    match message {
        Some(Ok(message)) => {
            editor_ui.project_audio_results.receiver = None;
            editor_ui.project_audio_results.loading = false;
            if editor_ui.project_audio_results.loaded_project_id == message.project_id {
                match message.result {
                    Ok(results) => {
                        editor_ui.project_audio_results.results = results;
                        editor_ui.project_audio_results.error = None;
                    }
                    Err(error) => editor_ui.project_audio_results.error = Some(error),
                }
            }
            ctx.request_repaint();
        }
        Some(Err(())) => {
            editor_ui.project_audio_results.receiver = None;
            editor_ui.project_audio_results.loading = false;
            editor_ui.project_audio_results.error =
                Some("Le worker de vérification s’est arrêté sans reçu.".to_owned());
            ctx.request_repaint();
        }
        None => {}
    }
}

fn open_project_result(
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    result: ProjectAudioResult,
    open_modal: bool,
) {
    super::tts_generation::close_tts_audio_preview(editor_ui, true);
    let active_composition = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == workspace.project_id);
    let composition_id = active_composition.map(|composition| composition.composition_id.clone());
    let inserted_clip_id = active_composition
        .and_then(|composition| super::project_audio_clip_id(composition, &result.audio.sha256));
    let inserted = inserted_clip_id.is_some();
    let approved = !inserted
        && result.review_status.as_deref() == Some("approved")
        && result.review_composition_id.as_deref() == composition_id.as_deref();
    editor_ui.audio_tts_project_id = workspace.project_id.clone();
    editor_ui.audio_tts_composition_id = composition_id.unwrap_or_default();
    editor_ui.audio_tts_project_result = Some(result.clone());
    editor_ui.audio_tts_purpose = "narration".to_owned();
    editor_ui.audio_tts_result_purpose = "narration".to_owned();
    editor_ui.audio_tts_request_id = Some(result.request_id.clone());
    editor_ui.audio_tts_request_sha256 = result.text_sha256.clone();
    editor_ui.audio_tts_request_text = result.spoken_text.clone();
    editor_ui.audio_tts_text = result.spoken_text.clone();
    editor_ui.audio_tts_result_request_id = Some(result.request_id.clone());
    editor_ui.audio_tts_result_text = Some(result.spoken_text.clone());
    editor_ui.audio_tts_result_path =
        Some(result.audio_absolute_path.to_string_lossy().into_owned());
    editor_ui.audio_tts_result_duration_us =
        Some((result.audio.duration_seconds * 1_000_000.0).round() as i64);
    editor_ui.audio_tts_result_receipt = None;
    editor_ui.audio_tts_result_approved = approved;
    editor_ui.audio_tts_approved_voice = None;
    editor_ui.audio_tts_status = AudioTtsStatus::Ready;
    editor_ui.audio_tts_error = None;
    editor_ui.audio_tts_notice = Some(if inserted {
        "Ce rendu est déjà inséré dans cette composition.".to_owned()
    } else if approved {
        "Ce rendu a déjà été écouté et validé pour cette composition.".to_owned()
    } else {
        "Écoute le rendu jusqu’au bout pour activer la validation.".to_owned()
    });
    editor_ui.audio_tts_preview_source_path = None;
    editor_ui.audio_tts_preview_autoplay = false;
    editor_ui.audio_tts_preview_completed = false;
    editor_ui.audio_tts_inserted_clip_id = inserted_clip_id;
    editor_ui.audio_tts_profile = result
        .voices
        .first()
        .map(|voice| voice.profile.clone())
        .unwrap_or_default();
    editor_ui.audio_tts_voice = result
        .voices
        .first()
        .map(|voice| voice.voice_key.clone())
        .unwrap_or_default();
    editor_ui.audio_tts_language = "fr".to_owned();
    editor_ui.audio_tts_variants.clear();
    editor_ui.audio_tts_workflow = Default::default();
    editor_ui.audio_tts_duo.active = false;
    editor_ui.audio_tts_duo.plan_sent = false;
    editor_ui.audio_tts_duo.approval_sent = false;
    if open_modal {
        super::open_audio_voice_generator(
            ctx,
            editor_ui,
            super::AudioVoiceGeneratorProvider::EdgeTts,
        );
    }
}

fn duration_label(duration_seconds: f64) -> String {
    let seconds = duration_seconds.round().max(0.0) as u64;
    let minutes = seconds / 60;
    let remainder = seconds % 60;
    format!("{minutes} min {remainder:02} s")
}
