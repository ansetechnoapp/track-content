use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

use super::super::{
    TrackContentApp,
    app_state::{AudioTtsStatus, EditingStudioUiState},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{
    TtsVoiceEntry, Workspace as StudioWorkspace, is_forbidden_voice, tts_voices,
    tts_voices_for_language,
};

#[allow(dead_code)]
const TTS_PANEL_MAX_WIDTH: f32 = 480.0;
#[allow(dead_code)]
const TTS_PANEL_MAX_HEIGHT: f32 = 540.0;
#[allow(dead_code)]
const TTS_PANEL_SCOPE_GUTTER: f32 = 16.0;
#[allow(dead_code)]
const TTS_PANEL_FIXED_HEIGHT_RESERVE: f32 = 128.0;

pub(super) fn render_voice_generator_tab_content(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let reviewing_project_result = editor_ui.audio_tts_project_result.is_some();
    let candidate_mode = editor_ui.audio_tts_candidate_mode && !reviewing_project_result;
    let mut provider = editor_ui.audio_voice_generator.provider;
    let previous_provider = provider;

    if provider == super::AudioVoiceGeneratorProvider::EdgeTts
        && editor_ui.audio_tts_purpose.is_empty()
    {
        editor_ui.audio_tts_purpose = "audition".to_owned();
    }

    if provider == super::AudioVoiceGeneratorProvider::EdgeTts {
        let result_path = editor_ui.audio_tts_result_path.clone();
        if editor_ui.audio_tts_status == AudioTtsStatus::Ready
            && let Some(path) = result_path.as_deref()
            && editor_ui.audio_tts_preview_source_path.as_deref() != Some(path)
        {
            start_tts_audio_preview(ctx, path.to_owned(), editor_ui);
        }
        poll_tts_audio_preview(ctx, editor_ui);
    }

    let busy = matches!(
        editor_ui.audio_tts_status,
        AudioTtsStatus::Preflight | AudioTtsStatus::Generating
    );
    let other_provider_busy =
        super::voice_generator_modal::other_provider_is_busy(provider, editor_ui);
    let mut should_close = false;
    let mut generate_purpose = None;
    let mut should_insert = false;
    let mut request_changed = false;

    egui::ScrollArea::vertical()
        .id_salt("audio-voice-generator-tab-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // ── En-tête : Choix du moteur (Edge TTS vs Google Gemini) ──────────
            if !reviewing_project_result {
                ui.horizontal(|ui| {
                    let edge_label = if super::voice_generator_modal::provider_is_busy(
                        super::AudioVoiceGeneratorProvider::EdgeTts,
                        editor_ui,
                    ) {
                        "Edge TTS · En cours"
                    } else if super::voice_generator_modal::provider_is_ready(
                        super::AudioVoiceGeneratorProvider::EdgeTts,
                        editor_ui,
                    ) {
                        "Edge TTS · Prêt"
                    } else {
                        "Edge TTS"
                    };
                    if ui
                        .selectable_label(
                            provider == super::AudioVoiceGeneratorProvider::EdgeTts,
                            edge_label,
                        )
                        .clicked()
                    {
                        provider = super::AudioVoiceGeneratorProvider::EdgeTts;
                    }

                    let gemini_label = if super::voice_generator_modal::provider_is_busy(
                        super::AudioVoiceGeneratorProvider::Gemini,
                        editor_ui,
                    ) {
                        "Google Gemini · En cours"
                    } else if super::voice_generator_modal::provider_is_ready(
                        super::AudioVoiceGeneratorProvider::Gemini,
                        editor_ui,
                    ) {
                        "Google Gemini · Prêt"
                    } else {
                        "Google Gemini"
                    };
                    if ui
                        .selectable_label(
                            provider == super::AudioVoiceGeneratorProvider::Gemini,
                            gemini_label,
                        )
                        .clicked()
                    {
                        provider = super::AudioVoiceGeneratorProvider::Gemini;
                    }
                });
                ui.add_space(8.0);
            }

            if provider == super::AudioVoiceGeneratorProvider::Gemini
                && provider != previous_provider
            {
                super::gemini_generation::prepare_for_open(workspace, editor_ui);
            }

            let max_sub_height = (ui.available_height() - 40.0).max(200.0);

            if reviewing_project_result {
                render_project_audio_result_review(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    max_sub_height,
                    &mut should_close,
                    &mut should_insert,
                );
            } else if provider == super::AudioVoiceGeneratorProvider::Gemini {
                super::gemini_generation::render_content(
                    ui,
                    ctx,
                    workspace,
                    editor_ui,
                    max_sub_height,
                    other_provider_busy,
                    &mut should_close,
                );
            } else {
                render_tts_mode_selector(ui, editor_ui, busy);
                ui.add_space(6.0);
                if editor_ui.audio_tts_duo.enabled {
                    render_duo_generation_panel(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        max_sub_height,
                        busy,
                        &mut should_close,
                    );
                } else {
                    let voice_approved = current_voice_is_approved(&workspace.project_id, editor_ui);

                    if !candidate_mode {
                        render_workflow_section(
                            ui,
                            voice_approved,
                            &editor_ui.audio_tts_result_purpose,
                            editor_ui.audio_tts_result_approved
                                && editor_ui.audio_tts_result_path.is_some()
                                && editor_ui.audio_tts_result_request_id.is_some()
                                && editor_ui.audio_tts_result_text.as_deref()
                                    == Some(editor_ui.audio_tts_text.as_str()),
                            editor_ui.audio_tts_inserted_clip_id.is_some(),
                        );
                        ui.add_space(8.0);
                    } else {
                        ui.label(
                            egui::RichText::new("Chaque rendu sera déposé comme prise candidate sur la piste Voix.")
                                .small()
                                .color(TEXT_MUTED()),
                        );
                        ui.add_space(6.0);
                    }

                    request_changed |= render_text_section(ui, editor_ui, busy);
                    if !candidate_mode {
                        ui.add_space(4.0);
                        request_changed |= render_audition_section(ui, editor_ui, busy);
                    }
                    ui.add_space(6.0);
                    request_changed |= render_voice_section(
                        ui,
                        &workspace.project_id,
                        editor_ui,
                        busy,
                    );
                    ui.add_space(6.0);
                    request_changed |= super::tts_settings::render_voice_settings(ui, editor_ui, busy);
                    ui.add_space(6.0);
                    render_status_section(ui, ctx, &workspace.project_id, editor_ui);
                    if other_provider_busy {
                        ui.colored_label(
                            WARNING(),
                            "Google Gemini est en cours. Termine cette opération avant de lancer Edge TTS.",
                        );
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let narration_count = editor_ui.audio_tts_text.trim().chars().count();
                    let audition_text = editor_ui.resolved_audio_tts_test_excerpt();
                    let audition_count = audition_text.trim().chars().count();
                    let project_ready = !workspace.project_id.is_empty()
                        && workspace.project_id != "desktop-global";
                    let can_generate_audition = !busy
                        && !other_provider_busy
                        && !request_changed
                        && project_ready
                        && audition_count > 0
                        && audition_count <= 1_500;
                    let can_generate_narration = !busy
                        && !other_provider_busy
                        && !request_changed
                        && project_ready
                        && narration_count > 0
                        && narration_count <= 20_000
                        && (voice_approved || candidate_mode);

                    // Target track verification
                    let (
                        target_track_valid,
                        _target_track_locked,
                        track_reason,
                        candidate_track_valid,
                    ) = match &workspace.composition.active {
                        Some(comp) if comp.project_id == workspace.project_id => {
                            let voice_tracks = comp
                                .tracks
                                .iter()
                                .filter(|track| super::is_voice_track_name(&track.name))
                                .collect::<Vec<_>>();
                            match voice_tracks.as_slice() {
                                [] => (
                                    false,
                                    false,
                                    Some("La prise créera une piste Voix à l’import."),
                                    true,
                                ),
                                [track] if track.locked => (
                                    false,
                                    true,
                                    Some("La piste Voix est verrouillée. Déverrouille-la pour insérer."),
                                    false,
                                ),
                                [_] => (true, false, None, true),
                                _ => (
                                    false,
                                    false,
                                    Some("Plusieurs pistes Voix correspondent."),
                                    false,
                                ),
                            }
                        }
                        Some(_) => (
                            false,
                            false,
                            Some("Le montage actif n’appartient pas au projet courant."),
                            false,
                        ),
                        None => (
                            false,
                            false,
                            Some("Aucune composition active pour insérer l’audio."),
                            false,
                        ),
                    };

                    let already_inserted = editor_ui.audio_tts_inserted_clip_id.as_ref().is_some_and(|inserted_id| {
                        workspace.composition.active.as_ref().is_some_and(|comp| {
                            comp.audio_clips.iter().any(|c| &c.clip_id == inserted_id)
                        })
                    });

                    let can_insert = editor_ui.audio_tts_status == AudioTtsStatus::Ready
                        && !candidate_mode
                        && editor_ui.audio_tts_purpose == "narration"
                        && editor_ui.audio_tts_result_purpose == "narration"
                        && editor_ui.audio_tts_result_path.is_some()
                        && editor_ui.audio_tts_result_approved
                        && voice_approved
                        && editor_ui.audio_tts_result_request_id.is_some()
                        && editor_ui.audio_tts_result_request_id == editor_ui.audio_tts_request_id
                        && editor_ui.audio_tts_result_text.as_deref()
                            == Some(editor_ui.audio_tts_text.as_str())
                        && !already_inserted
                        && target_track_valid
                        && editor_ui.audio_tts_project_id == workspace.project_id
                        && workspace.composition.active.as_ref().is_some_and(|composition| {
                            composition.project_id == workspace.project_id
                        });

                    ui.horizontal(|ui| {
                        let narration_approved = editor_ui.audio_tts_result_purpose == "narration"
                            && editor_ui.audio_tts_result_approved
                            && editor_ui.audio_tts_result_path.is_some()
                            && editor_ui.audio_tts_result_request_id.is_some()
                            && editor_ui.audio_tts_result_request_id
                                == editor_ui.audio_tts_request_id
                            && editor_ui.audio_tts_result_text.as_deref()
                                == Some(editor_ui.audio_tts_text.as_str());
                        let (button_label, can_generate, purpose) = if candidate_mode {
                            (
                                if editor_ui.audio_tts_candidate_replace_clip_id.is_some() {
                                    "Régénérer la prise candidate"
                                } else {
                                    "Générer une prise candidate"
                                },
                                can_generate_narration && candidate_track_valid,
                                "narration",
                            )
                        } else if voice_approved {
                            (
                                if editor_ui.audio_tts_result_purpose == "narration"
                                    && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                                {
                                    "Régénérer la narration"
                                } else {
                                    "Générer la narration"
                                },
                                can_generate_narration && !narration_approved,
                                "narration",
                            )
                        } else {
                            (
                                if editor_ui.audio_tts_result_purpose == "audition"
                                    && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                                {
                                    "Retester la voix"
                                } else {
                                    "Tester la voix"
                                },
                                can_generate_audition,
                                "audition",
                            )
                        };
                        let generate_text = egui::RichText::new(button_label)
                            .strong()
                            .color(if can_generate { ACCENT() } else { TEXT_DISABLED() });
                        let generate_button = if can_generate {
                            egui::Button::new(generate_text)
                                .fill(PANEL_RAISED())
                                .stroke(egui::Stroke::new(1.0, ACCENT()))
                        } else {
                            egui::Button::new(generate_text)
                        };
                        if !narration_approved
                            && ui.add_enabled(can_generate, generate_button).clicked()
                        {
                            generate_purpose = Some(purpose);
                        }

                        if !candidate_mode {
                            let insert_text = egui::RichText::new("Insérer dans la timeline").strong().color(
                                if can_insert { ON_ACCENT() } else { TEXT_DISABLED() },
                            );
                            let insert_button = if can_insert {
                                egui::Button::new(insert_text).fill(ACCENT())
                            } else {
                                egui::Button::new(insert_text)
                            };
                            if ui.add_enabled(can_insert, insert_button).clicked() {
                                should_insert = true;
                            }
                        }
                    });

                    if !project_ready {
                        ui.colored_label(WARNING(), "Sélectionne un projet Desktop avant de générer une voix.");
                    }
                    if !candidate_mode && !voice_approved && audition_count > 1_500 {
                        ui.colored_label(
                            WARNING(),
                            "Réduis l’extrait d’essai sous 1 500 caractères.",
                        );
                    }
                    if voice_approved && narration_count > 20_000 {
                        ui.colored_label(
                            WARNING(),
                            "La narration complète doit rester sous 20 000 caractères.",
                        );
                    }
                    if !candidate_mode
                        && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                        && !can_insert
                        && !already_inserted
                    {
                        if editor_ui.audio_tts_result_purpose == "audition" {
                            ui.colored_label(
                                TEXT_MUTED(),
                                "Le test de voix ne peut pas être inséré. Génère puis valide la narration complète.",
                            );
                        } else if let Some(reason) = track_reason {
                            ui.colored_label(WARNING(), format!("Insertion désactivée : {reason}"));
                        }
                    }
                }
            }
        });

    if request_changed && editor_ui.audio_tts_status == AudioTtsStatus::Ready {
        invalidate_tts_result(editor_ui, true);
    }
    if provider != previous_provider {
        match previous_provider {
            super::AudioVoiceGeneratorProvider::EdgeTts => {
                close_tts_audio_preview(editor_ui, true);
            }
            super::AudioVoiceGeneratorProvider::Gemini => {
                editor_ui.gemini_voiceover_ui.suspend_preview();
            }
        }
        editor_ui.audio_voice_generator.provider = provider;
    }
    if should_close {
        let tab_ids: egui::Id = egui::Id::new("audio-left-tab");
        ui.data_mut(|d| d.insert_temp(tab_ids, super::sources::AudioLeftTab::Sources));
    }
    if let Some(purpose) = generate_purpose {
        start_edge_tts_generation(workspace, editor_ui, purpose, candidate_mode);
    }
    if should_insert {
        editor_ui.audio_tts_insert_requested = true;
    }
}

pub(in crate::app) fn start_edge_tts_generation(
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    purpose: &str,
    candidate_mode: bool,
) {
    close_tts_audio_preview(editor_ui, true);
    editor_ui.audio_tts_purpose = purpose.to_owned();
    editor_ui.audio_tts_result_purpose = purpose.to_owned();
    editor_ui.audio_tts_project_id = workspace.project_id.clone();
    editor_ui.audio_tts_composition_id = if candidate_mode {
        workspace
            .composition
            .active
            .as_ref()
            .filter(|composition| composition.project_id == workspace.project_id)
            .map_or_else(String::new, |composition| {
                composition.composition_id.clone()
            })
    } else {
        String::new()
    };
    editor_ui.audio_tts_project_result = None;
    editor_ui.audio_tts_request_text = if purpose == "audition" {
        editor_ui.resolved_audio_tts_test_excerpt()
    } else {
        editor_ui.audio_tts_text.clone()
    };
    editor_ui.audio_tts_request_path = None;
    editor_ui.audio_tts_request_id = None;
    editor_ui.audio_tts_request_sha256.clear();
    editor_ui.audio_tts_status = AudioTtsStatus::Preflight;
    editor_ui.audio_tts_error = None;
    editor_ui.audio_tts_notice = None;
    editor_ui.audio_tts_result_path = None;
    editor_ui.audio_tts_result_duration_us = None;
    editor_ui.audio_tts_result_text = None;
    editor_ui.audio_tts_result_request_id = None;
    editor_ui.audio_tts_variants.clear();
    editor_ui.audio_tts_result_approved = false;
    editor_ui.audio_tts_inserted_clip_id = None;
    editor_ui.audio_tts_preview_source_path = None;
    editor_ui.audio_tts_prepare_requested = true;
}

#[allow(dead_code)]
pub(super) fn render_tts_generation_modal(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    studio_bounds: egui::Rect,
) {
    let opened_this_frame = super::voice_generator_modal::take_opened_this_frame(ctx);
    let reviewing_project_result = editor_ui.audio_tts_project_result.is_some();
    let candidate_mode = editor_ui.audio_tts_candidate_mode && !reviewing_project_result;
    let mut provider = editor_ui.audio_voice_generator.provider;
    let previous_provider = provider;

    if provider == super::AudioVoiceGeneratorProvider::EdgeTts
        && editor_ui.audio_tts_purpose.is_empty()
    {
        editor_ui.audio_tts_purpose = "audition".to_owned();
    }

    if provider == super::AudioVoiceGeneratorProvider::EdgeTts {
        let result_path = editor_ui.audio_tts_result_path.clone();
        if editor_ui.audio_tts_status == AudioTtsStatus::Ready
            && let Some(path) = result_path.as_deref()
            && editor_ui.audio_tts_preview_source_path.as_deref() != Some(path)
        {
            start_tts_audio_preview(ctx, path.to_owned(), editor_ui);
        }
        poll_tts_audio_preview(ctx, editor_ui);
    }

    let busy = matches!(
        editor_ui.audio_tts_status,
        AudioTtsStatus::Preflight | AudioTtsStatus::Generating
    );
    let other_provider_busy =
        super::voice_generator_modal::other_provider_is_busy(provider, editor_ui);
    let mut should_close = false;
    let mut generate_purpose = None;
    let mut should_insert = false;
    let mut request_changed = false;

    // The generator is modal within the Studio surface; the sibling dock stays uncovered.
    let overlay_bounds = studio_bounds.intersect(ctx.content_rect());
    if !overlay_bounds.is_positive() {
        return;
    }
    let backdrop_id = egui::Id::new("audio-voice-generator-backdrop");
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, backdrop_id))
        .rect_filled(overlay_bounds, egui::CornerRadius::ZERO, BACKDROP());
    let pointer_in_backdrop = ctx.input(|input| {
        input
            .pointer
            .interact_pos()
            .is_some_and(|position| overlay_bounds.contains(position))
    });
    if pointer_in_backdrop {
        egui::Area::new(backdrop_id.with("click-surface"))
            .fixed_pos(overlay_bounds.min)
            .order(egui::Order::Middle)
            .constrain_to(overlay_bounds)
            .movable(false)
            .interactable(true)
            .show(ctx, |ui| {
                ui.allocate_exact_size(overlay_bounds.size(), egui::Sense::click());
            });
    }
    let panel_width = (overlay_bounds.width() - TTS_PANEL_SCOPE_GUTTER * 2.0)
        .min(TTS_PANEL_MAX_WIDTH)
        .max(0.0);
    let max_panel_height = (overlay_bounds.height() - TTS_PANEL_SCOPE_GUTTER * 2.0)
        .min(TTS_PANEL_MAX_HEIGHT)
        .max(0.0);
    let scroll_max_height = (max_panel_height - TTS_PANEL_FIXED_HEIGHT_RESERVE).max(0.0);

    let panel_response = egui::Area::new(egui::Id::new("audio-voice-generator-modal"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .constrain_to(overlay_bounds)
        .default_width(panel_width)
        .show(ctx, |area_ui| {
            area_ui.set_max_width(panel_width);
            area_ui.set_max_height(max_panel_height);
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(180),
                })
                .inner_margin(egui::Margin::same(16))
                .show(area_ui, |ui| {
                    super::super::editing_studio_editor_ui::apply_studio_theme(ui);

                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Générer une voix")
                                .strong()
                                .size(TEXT_TITLE)
                                .color(TEXT()),
                        );

                        if reviewing_project_result {
                            ui.label(
                                egui::RichText::new("Écoute et validation du rendu")
                                    .small()
                                    .color(TEXT_MUTED()),
                            );
                        } else {
                        let edge_label = if super::voice_generator_modal::provider_is_busy(
                            super::AudioVoiceGeneratorProvider::EdgeTts,
                            editor_ui,
                        ) {
                            "Edge TTS · En cours"
                        } else if super::voice_generator_modal::provider_is_ready(
                            super::AudioVoiceGeneratorProvider::EdgeTts,
                            editor_ui,
                        ) {
                            "Edge TTS · Prêt"
                        } else {
                            "Edge TTS"
                        };
                        if ui
                            .selectable_label(
                                provider == super::AudioVoiceGeneratorProvider::EdgeTts,
                                edge_label,
                            )
                            .clicked()
                        {
                            provider = super::AudioVoiceGeneratorProvider::EdgeTts;
                        }

                        let gemini_label = if super::voice_generator_modal::provider_is_busy(
                            super::AudioVoiceGeneratorProvider::Gemini,
                            editor_ui,
                        ) {
                            "Google Gemini · En cours"
                        } else if super::voice_generator_modal::provider_is_ready(
                            super::AudioVoiceGeneratorProvider::Gemini,
                            editor_ui,
                        ) {
                            "Google Gemini · Prêt"
                        } else {
                            "Google Gemini"
                        };
                        if ui
                            .selectable_label(
                                provider == super::AudioVoiceGeneratorProvider::Gemini,
                                gemini_label,
                            )
                            .clicked()
                        {
                            provider = super::AudioVoiceGeneratorProvider::Gemini;
                        }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(egui::RichText::new("×").color(TEXT_MUTED()))
                                .on_hover_text("Fermer")
                                .clicked()
                            {
                                should_close = true;
                            }
                        });
                    });
                    ui.add_space(8.0);

                    if provider == super::AudioVoiceGeneratorProvider::Gemini
                        && (opened_this_frame || provider != previous_provider)
                    {
                        super::gemini_generation::prepare_for_open(workspace, editor_ui);
                    }

                    if reviewing_project_result {
                        render_project_audio_result_review(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            scroll_max_height,
                            &mut should_close,
                            &mut should_insert,
                        );
                    } else if provider == super::AudioVoiceGeneratorProvider::Gemini {
                        super::gemini_generation::render_content(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            scroll_max_height,
                            other_provider_busy,
                            &mut should_close,
                        );
                    } else {
                    render_tts_mode_selector(ui, editor_ui, busy);
                    if editor_ui.audio_tts_duo.enabled {
                        render_duo_generation_panel(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            scroll_max_height,
                            busy,
                            &mut should_close,
                        );
                    } else {
                    let voice_approved = current_voice_is_approved(&workspace.project_id, editor_ui);

                    egui::ScrollArea::vertical()
                        .id_salt("audio-tts-scroll")
                        .max_height(scroll_max_height)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            if !candidate_mode {
                                render_workflow_section(
                                    ui,
                                    voice_approved,
                                    &editor_ui.audio_tts_result_purpose,
                                    editor_ui.audio_tts_result_approved
                                        && editor_ui.audio_tts_result_path.is_some()
                                        && editor_ui.audio_tts_result_request_id.is_some()
                                        && editor_ui.audio_tts_result_text.as_deref()
                                            == Some(editor_ui.audio_tts_text.as_str()),
                                    editor_ui.audio_tts_inserted_clip_id.is_some(),
                                );
                                ui.add_space(10.0);
                            } else {
                                ui.label(
                                    egui::RichText::new("Chaque rendu sera déposé comme prise candidate sur la piste Voix.")
                                        .small()
                                        .color(TEXT_MUTED()),
                                );
                                ui.add_space(6.0);
                            }
                            request_changed |= render_text_section(ui, editor_ui, busy);
                            if !candidate_mode {
                                ui.add_space(4.0);
                                request_changed |= render_audition_section(ui, editor_ui, busy);
                            }
                            ui.add_space(6.0);
                            request_changed |= render_voice_section(
                                ui,
                                &workspace.project_id,
                                editor_ui,
                                busy,
                            );
                            ui.add_space(6.0);
                            request_changed |= super::tts_settings::render_voice_settings(ui, editor_ui, busy);
                            ui.add_space(6.0);
                            render_status_section(ui, ctx, &workspace.project_id, editor_ui);
                            if other_provider_busy {
                                ui.colored_label(
                                    WARNING(),
                                    "Google Gemini est en cours. Termine cette opération avant de lancer Edge TTS.",
                                );
                            }
                        });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(8.0);

                    let narration_count = editor_ui.audio_tts_text.trim().chars().count();
                    let audition_text = editor_ui.resolved_audio_tts_test_excerpt();
                    let audition_count = audition_text.trim().chars().count();
                    let project_ready = !workspace.project_id.is_empty()
                        && workspace.project_id != "desktop-global";
                    let can_generate_audition = !busy
                        && !other_provider_busy
                        && !request_changed
                        && project_ready
                        && audition_count > 0
                        && audition_count <= 1_500;
                    let can_generate_narration = !busy
                        && !other_provider_busy
                        && !request_changed
                        && project_ready
                        && narration_count > 0
                        && narration_count <= 20_000
                        && (voice_approved || candidate_mode);

                    // Target track verification
                    let (
                        target_track_valid,
                        _target_track_locked,
                        track_reason,
                        candidate_track_valid,
                    ) = match &workspace.composition.active {
                        Some(comp) if comp.project_id == workspace.project_id => {
                            let voice_tracks = comp
                                .tracks
                                .iter()
                                .filter(|track| super::is_voice_track_name(&track.name))
                                .collect::<Vec<_>>();
                            match voice_tracks.as_slice() {
                                [] => (
                                    false,
                                    false,
                                    Some("La prise créera une piste Voix à l’import."),
                                    true,
                                ),
                                [track] if track.locked => (
                                    false,
                                    true,
                                    Some("La piste Voix est verrouillée. Déverrouille-la pour insérer."),
                                    false,
                                ),
                                [_] => (true, false, None, true),
                                _ => (
                                    false,
                                    false,
                                    Some("Plusieurs pistes Voix correspondent."),
                                    false,
                                ),
                            }
                        }
                        Some(_) => (
                            false,
                            false,
                            Some("Le montage actif n’appartient pas au projet courant."),
                            false,
                        ),
                        None => (
                            false,
                            false,
                            Some("Aucune composition active pour insérer l’audio."),
                            false,
                        ),
                    };

                    let already_inserted = editor_ui.audio_tts_inserted_clip_id.as_ref().is_some_and(|inserted_id| {
                        workspace.composition.active.as_ref().is_some_and(|comp| {
                            comp.audio_clips.iter().any(|c| &c.clip_id == inserted_id)
                        })
                    });

                    let can_insert = editor_ui.audio_tts_status == AudioTtsStatus::Ready
                        && !candidate_mode
                        && editor_ui.audio_tts_purpose == "narration"
                        && editor_ui.audio_tts_result_purpose == "narration"
                        && editor_ui.audio_tts_result_path.is_some()
                        && editor_ui.audio_tts_result_approved
                        && voice_approved
                        && editor_ui.audio_tts_result_request_id.is_some()
                        && editor_ui.audio_tts_result_request_id == editor_ui.audio_tts_request_id
                        && editor_ui.audio_tts_result_text.as_deref()
                            == Some(editor_ui.audio_tts_text.as_str())
                        && !already_inserted
                        && target_track_valid
                        && editor_ui.audio_tts_project_id == workspace.project_id
                        && workspace.composition.active.as_ref().is_some_and(|composition| {
                            composition.project_id == workspace.project_id
                        });

                    ui.horizontal(|ui| {
                        if ui.button("Fermer").clicked() {
                            should_close = true;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !candidate_mode {
                            let insert_text =
                                egui::RichText::new("Insérer dans la timeline").strong().color(
                                    if can_insert { ON_ACCENT() } else { TEXT_DISABLED() },
                                );
                            let insert_button = if can_insert {
                                egui::Button::new(insert_text).fill(ACCENT())
                            } else {
                                egui::Button::new(insert_text)
                            };
                            if ui
                                .add_enabled(can_insert, insert_button)
                                .clicked()
                            {
                                should_insert = true;
                            }
                            }

                            let narration_approved = editor_ui.audio_tts_result_purpose == "narration"
                                && editor_ui.audio_tts_result_approved
                                && editor_ui.audio_tts_result_path.is_some()
                                && editor_ui.audio_tts_result_request_id.is_some()
                                && editor_ui.audio_tts_result_request_id
                                    == editor_ui.audio_tts_request_id
                                && editor_ui.audio_tts_result_text.as_deref()
                                    == Some(editor_ui.audio_tts_text.as_str());
                            let (button_label, can_generate, purpose) = if candidate_mode {
                                (
                                    if editor_ui.audio_tts_candidate_replace_clip_id.is_some() {
                                        "Régénérer la prise candidate"
                                    } else {
                                        "Générer une prise candidate"
                                    },
                                    can_generate_narration && candidate_track_valid,
                                    "narration",
                                )
                            } else if voice_approved {
                                (
                                    if editor_ui.audio_tts_result_purpose == "narration"
                                        && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                                    {
                                        "Régénérer la narration"
                                    } else {
                                        "Générer la narration"
                                    },
                                    can_generate_narration && !narration_approved,
                                    "narration",
                                )
                            } else {
                                (
                                    if editor_ui.audio_tts_result_purpose == "audition"
                                        && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                                    {
                                        "Retester la voix"
                                    } else {
                                        "Tester la voix"
                                    },
                                    can_generate_audition,
                                    "audition",
                                )
                            };
                            let generate_text = egui::RichText::new(button_label)
                                .strong()
                                .color(if can_generate { ACCENT() } else { TEXT_DISABLED() });
                            let generate_button = if can_generate {
                                egui::Button::new(generate_text)
                                    .fill(PANEL_RAISED())
                                    .stroke(egui::Stroke::new(1.0, ACCENT()))
                            } else {
                                egui::Button::new(generate_text)
                            };
                            if !narration_approved
                                && ui.add_enabled(can_generate, generate_button).clicked()
                            {
                                generate_purpose = Some(purpose);
                            }
                        });
                    });

                    if !project_ready {
                        ui.colored_label(WARNING(), "Sélectionne un projet Desktop avant de générer une voix.");
                    }
                    if !candidate_mode && !voice_approved && audition_count > 1_500 {
                        ui.colored_label(
                            WARNING(),
                            "Réduis l’extrait d’essai sous 1 500 caractères.",
                        );
                    }
                    if voice_approved && narration_count > 20_000 {
                        ui.colored_label(
                            WARNING(),
                            "La narration complète doit rester sous 20 000 caractères.",
                        );
                    }
                    if !candidate_mode
                        && editor_ui.audio_tts_status == AudioTtsStatus::Ready
                        && !can_insert
                        && !already_inserted
                    {
                        if editor_ui.audio_tts_result_purpose == "audition" {
                            ui.colored_label(
                                TEXT_MUTED(),
                                "Le test de voix ne peut pas être inséré. Génère puis valide la narration complète.",
                            );
                        } else if let Some(reason) = track_reason {
                            ui.colored_label(WARNING(), format!("Insertion désactivée : {reason}"));
                        }
                    }
                    }
                    }
                });
        });

    let backdrop_clicked = !opened_this_frame
        && ctx.input(|input| {
            input.pointer.button_released(egui::PointerButton::Primary)
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|position| overlay_bounds.contains(position))
        })
        && !panel_response.response.contains_pointer();
    let escape_pressed = !egui::Popup::is_any_open(ctx)
        && ctx.memory(|memory| memory.top_modal_layer().is_none())
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if request_changed && editor_ui.audio_tts_status == AudioTtsStatus::Ready {
        invalidate_tts_result(editor_ui, true);
    }
    if provider != previous_provider {
        match previous_provider {
            super::AudioVoiceGeneratorProvider::EdgeTts => {
                close_tts_audio_preview(editor_ui, true);
            }
            super::AudioVoiceGeneratorProvider::Gemini => {
                editor_ui.gemini_voiceover_ui.suspend_preview();
            }
        }
        editor_ui.audio_voice_generator.provider = provider;
    }
    if should_close || backdrop_clicked || escape_pressed {
        super::voice_generator_modal::close(editor_ui);
    }
    if let Some(purpose) = generate_purpose {
        close_tts_audio_preview(editor_ui, true);
        editor_ui.audio_tts_purpose = purpose.to_owned();
        editor_ui.audio_tts_result_purpose = purpose.to_owned();
        editor_ui.audio_tts_project_id = workspace.project_id.clone();
        editor_ui.audio_tts_composition_id = if candidate_mode {
            workspace
                .composition
                .active
                .as_ref()
                .filter(|composition| composition.project_id == workspace.project_id)
                .map_or_else(String::new, |composition| {
                    composition.composition_id.clone()
                })
        } else {
            String::new()
        };
        editor_ui.audio_tts_project_result = None;
        editor_ui.audio_tts_request_text = if purpose == "audition" {
            editor_ui.resolved_audio_tts_test_excerpt()
        } else {
            editor_ui.audio_tts_text.clone()
        };
        editor_ui.audio_tts_request_path = None;
        editor_ui.audio_tts_request_id = None;
        editor_ui.audio_tts_request_sha256.clear();
        editor_ui.audio_tts_status = AudioTtsStatus::Preflight;
        editor_ui.audio_tts_error = None;
        editor_ui.audio_tts_notice = None;
        editor_ui.audio_tts_result_path = None;
        editor_ui.audio_tts_result_duration_us = None;
        editor_ui.audio_tts_result_text = None;
        editor_ui.audio_tts_result_request_id = None;
        editor_ui.audio_tts_variants.clear();
        editor_ui.audio_tts_result_approved = false;
        editor_ui.audio_tts_inserted_clip_id = None;
        editor_ui.audio_tts_preview_source_path = None;
        editor_ui.audio_tts_prepare_requested = true;
    }
    if should_insert {
        editor_ui.audio_tts_insert_requested = true;
    }
}

fn render_workflow_section(
    ui: &mut egui::Ui,
    voice_approved: bool,
    result_purpose: &str,
    result_approved: bool,
    inserted: bool,
) {
    let narration_approved = result_purpose == "narration" && result_approved;
    ui.horizontal_wrapped(|ui| {
        render_workflow_step(ui, "1", "Tester la voix", !voice_approved, voice_approved);
        ui.add_space(8.0);
        ui.label(egui::RichText::new("›").color(TEXT_MUTED()));
        ui.add_space(8.0);
        render_workflow_step(
            ui,
            "2",
            "Narration complète",
            voice_approved && !narration_approved,
            narration_approved,
        );
        ui.add_space(8.0);
        ui.label(egui::RichText::new("›").color(TEXT_MUTED()));
        ui.add_space(8.0);
        render_workflow_step(
            ui,
            "3",
            "Timeline",
            narration_approved && !inserted,
            inserted,
        );
    });
}

fn render_tts_mode_selector(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState, busy: bool) {
    let locked = busy
        || editor_ui.audio_tts_duo.active
        || editor_ui.audio_tts_duo.pending_result_request_id.is_some();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Mode").small().color(TEXT_MUTED()));
        let single = ui.add_enabled(
            !locked,
            egui::Button::selectable(!editor_ui.audio_tts_duo.enabled, "Voix unique"),
        );
        let duo = ui.add_enabled(
            !locked,
            egui::Button::selectable(editor_ui.audio_tts_duo.enabled, "Duo"),
        );
        let next = if single.clicked() {
            Some(false)
        } else if duo.clicked() {
            Some(true)
        } else {
            None
        };
        if let Some(enabled) = next
            && editor_ui.audio_tts_duo.enabled != enabled
        {
            invalidate_tts_result(editor_ui, true);
            editor_ui.audio_tts_duo.enabled = enabled;
            editor_ui.audio_tts_error = None;
            editor_ui.audio_tts_notice = None;
        }
    });
    ui.add_space(8.0);
}

fn render_duo_generation_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    max_height: f32,
    busy: bool,
    should_close: &mut bool,
) {
    poll_duo_manifest_picker(ctx, editor_ui, &workspace.project_id);
    egui::ScrollArea::vertical()
        .id_salt("audio-tts-duo-scroll")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("Narration à deux voix")
                    .strong()
                    .size(TEXT_PANEL_TITLE)
                    .color(TEXT()),
            );
            ui.label(
                egui::RichText::new(
                    "Les rôles et leurs voix viennent du manifeste du projet. Le script source reste inchangé.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Manifeste du duo").strong().color(TEXT()));
            ui.horizontal(|ui| {
                let path = if editor_ui.audio_tts_duo.manifest_path.is_empty() {
                    "Choisis un JSON sous production/ du projet actif".to_owned()
                } else {
                    editor_ui.audio_tts_duo.manifest_path.clone()
                };
                ui.add_sized(
                    [ui.available_width() - 118.0, 30.0],
                    egui::Label::new(egui::RichText::new(path).small().color(TEXT_MUTED()))
                        .truncate(),
                );
                let picking = editor_ui.audio_tts_duo.manifest_picker_rx.is_some();
                if ui
                    .add_enabled(!picking && !busy, egui::Button::new("Parcourir…"))
                    .clicked()
                {
                    start_duo_manifest_picker(ctx, editor_ui);
                }
                if picking {
                    ui.spinner();
                }
            });
            ui.add_space(8.0);
            if editor_ui.audio_tts_duo.role_summary.is_empty() {
                ui.label(
                    egui::RichText::new("Le manifeste doit déclarer deux rôles dans le projet actif.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            } else {
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                    .corner_radius(RADIUS_CONTROL)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("Rôles déclarés")
                                .small()
                                .strong()
                                .color(TEXT_MUTED()),
                        );
                        for role in &editor_ui.audio_tts_duo.role_summary {
                            ui.label(egui::RichText::new(role).small().color(TEXT()));
                        }
                    });
            }
            if editor_ui.audio_tts_duo.active {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.colored_label(ACCENT(), "Génération du duo Edge TTS… Le rendu sera repris dans Sources.");
                });
            }
            if editor_ui.audio_tts_duo.pending_result_request_id.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(egui::RichText::new("Vérification du reçu local avant ouverture de l’écoute…").small().color(TEXT_MUTED()));
                });
            }
            if let Some(error) = &editor_ui.audio_tts_error {
                ui.colored_label(ERROR(), error);
            }
            if let Some(notice) = &editor_ui.audio_tts_notice {
                ui.colored_label(COMMENT_RESOLVED(), notice);
            }
        });

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
    let project_ready =
        !workspace.project_id.is_empty() && workspace.project_id != "desktop-global";
    let can_generate = project_ready
        && !editor_ui.audio_tts_duo.manifest_path.is_empty()
        && !busy
        && !editor_ui.audio_tts_duo.active
        && editor_ui.audio_tts_duo.pending_result_request_id.is_none();
    ui.horizontal(|ui| {
        if ui.button("Fermer").clicked() {
            *should_close = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = egui::RichText::new("Générer le duo")
                .strong()
                .color(if can_generate {
                    ON_ACCENT()
                } else {
                    TEXT_DISABLED()
                });
            let button = if can_generate {
                egui::Button::new(label).fill(ACCENT())
            } else {
                egui::Button::new(label)
            };
            if ui.add_enabled(can_generate, button).clicked() {
                editor_ui.audio_tts_duo.start_requested = true;
            }
        });
    });
    if !project_ready {
        ui.colored_label(
            WARNING(),
            "Sélectionne un projet Studio avant de lancer le duo.",
        );
    }
}

fn start_duo_manifest_picker(ctx: &egui::Context, editor_ui: &mut EditingStudioUiState) {
    let picker = rfd::AsyncFileDialog::new()
        .set_title("Choisir le manifeste de narration duo")
        .add_filter("Manifeste JSON", &["json"])
        .pick_file();
    let future = async move { picker.await.map(|file| file.path().to_path_buf()) };
    match super::super::media_viewer_ui::spawn_ui_future(
        ctx.clone(),
        "studio-audio-duo-manifest-picker",
        future,
    ) {
        Ok(receiver) => editor_ui.audio_tts_duo.manifest_picker_rx = Some(receiver),
        Err(error) => editor_ui.audio_tts_error = Some(error),
    }
}

fn poll_duo_manifest_picker(
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    project_id: &str,
) {
    let received = editor_ui
        .audio_tts_duo
        .manifest_picker_rx
        .as_ref()
        .map(Receiver::try_recv);
    match received {
        Some(Ok(Some(path))) => {
            editor_ui.audio_tts_duo.manifest_picker_rx = None;
            match validate_project_duo_manifest(project_id, &path) {
                Ok((canonical_path, roles)) => {
                    editor_ui.audio_tts_duo.manifest_path =
                        canonical_path.to_string_lossy().into_owned();
                    editor_ui.audio_tts_duo.role_summary = roles;
                    editor_ui.audio_tts_error = None;
                }
                Err(error) => editor_ui.audio_tts_error = Some(error),
            }
        }
        Some(Ok(None)) => editor_ui.audio_tts_duo.manifest_picker_rx = None,
        Some(Err(TryRecvError::Disconnected)) => {
            editor_ui.audio_tts_duo.manifest_picker_rx = None;
            editor_ui.audio_tts_error =
                Some("La fenêtre de choix du manifeste s’est arrêtée.".to_owned());
        }
        Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(Duration::from_millis(100)),
        None => {}
    }
}

fn validate_project_duo_manifest(
    project_id: &str,
    selected_path: &std::path::Path,
) -> Result<(PathBuf, Vec<String>), String> {
    let projects = crate::project_registry_sync::read_canonical_projects(&[])?;
    let project = projects
        .into_iter()
        .find(|project| project.project_id == project_id && !project.archived)
        .ok_or_else(|| "Le projet actif est absent du registre canonique.".to_owned())?;
    let root = crate::project_root::discover_canonical_project_root()?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let project_folder = root.join(&project.folder_id);
    let folder_metadata = std::fs::symlink_metadata(&project_folder)
        .map_err(|error| format!("Dossier du projet indisponible : {error}"))?;
    if folder_metadata.file_type().is_symlink() || !folder_metadata.is_dir() {
        return Err("Le dossier du projet doit être un dossier local régulier.".to_owned());
    }
    let project_folder = project_folder
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !project_folder.starts_with(&root) {
        return Err("Le dossier du projet sort du registre canonique.".to_owned());
    }
    let metadata = std::fs::symlink_metadata(selected_path)
        .map_err(|error| format!("Manifeste inaccessible : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.len() > 128 * 1024 {
        return Err(
            "Le manifeste doit être un fichier JSON régulier de 128 Ko maximum.".to_owned(),
        );
    }
    let manifest_path = selected_path
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let production = project_folder
        .join("production")
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if manifest_path.parent() != Some(production.as_path())
        || !manifest_path.starts_with(&project_folder)
        || manifest_path.extension().and_then(std::ffi::OsStr::to_str) != Some("json")
    {
        return Err(
            "Choisis un manifeste JSON directement dans production/ du projet actif.".to_owned(),
        );
    }
    let bytes = std::fs::read(&manifest_path)
        .map_err(|error| format!("Lecture du manifeste impossible : {error}"))?;
    let manifest: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Le JSON du manifeste est invalide : {error}"))?;
    if manifest
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        != Some(1)
        || manifest
            .get("project_folder_id")
            .and_then(serde_json::Value::as_str)
            != Some(project.folder_id.as_str())
        || manifest
            .get("project_id")
            .and_then(serde_json::Value::as_str)
            != Some(project_id)
    {
        return Err("Le manifeste ne correspond pas à l’identité du projet actif.".to_owned());
    }
    let source_script = manifest
        .get("source_script")
        .and_then(serde_json::Value::as_str)
        .filter(|value| {
            std::path::Path::new(value)
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                == Some(*value)
                && value.ends_with(".txt")
        })
        .ok_or_else(|| {
            "Le manifeste doit désigner un script .txt du dossier production/.".to_owned()
        })?;
    let source = production.join(source_script);
    let source_metadata = std::fs::symlink_metadata(&source)
        .map_err(|error| format!("Script source indisponible : {error}"))?;
    if source_metadata.file_type().is_symlink() || !source_metadata.is_file() {
        return Err("Le script source doit être un fichier local régulier.".to_owned());
    }
    let roles = manifest
        .get("roles")
        .and_then(serde_json::Value::as_array)
        .filter(|roles| roles.len() == 2)
        .ok_or_else(|| "Le manifeste doit déclarer exactement deux rôles.".to_owned())?;
    let mut speakers = std::collections::BTreeSet::new();
    let mut summary = Vec::with_capacity(2);
    for role in roles {
        let speaker_number = role
            .get("speakerNumber")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| "Un rôle n’a pas de numéro de locuteur valide.".to_owned())?;
        if !matches!(speaker_number, 1 | 2) || !speakers.insert(speaker_number) {
            return Err(
                "Les rôles doivent déclarer les locuteurs 1 et 2 une seule fois.".to_owned(),
            );
        }
        let speaker = role
            .get("speakerLabel")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Un rôle n’a pas de nom de locuteur.".to_owned())?;
        let voice = role
            .get("voiceLabel")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| "Un rôle n’a pas de voix déclarée.".to_owned())?;
        let profile = role
            .get("profile")
            .and_then(serde_json::Value::as_str)
            .filter(|value| matches!(*value, "natural" | "warm" | "clear" | "dynamic"))
            .ok_or_else(|| "Un profil vocal du manifeste n’est pas autorisé.".to_owned())?;
        summary.push((
            speaker_number,
            format!("{speaker} · {voice} · {}", profile_label(profile)),
        ));
    }
    summary.sort_by_key(|(speaker_number, _)| *speaker_number);
    Ok((
        manifest_path,
        summary.into_iter().map(|(_, line)| line).collect(),
    ))
}

fn profile_label(profile: &str) -> &'static str {
    match profile {
        "natural" => "naturel",
        "warm" => "chaleureux",
        "clear" => "clair",
        "dynamic" => "dynamique",
        _ => "inconnu",
    }
}

fn render_project_audio_result_review(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    max_height: f32,
    should_close: &mut bool,
    should_insert: &mut bool,
) {
    let Some(result) = editor_ui.audio_tts_project_result.clone() else {
        return;
    };
    egui::ScrollArea::vertical()
        .id_salt("studio-project-audio-result-review")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(&result.title)
                    .strong()
                    .size(TEXT_PANEL_TITLE)
                    .color(TEXT()),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{} · {} répliques · {} mots",
                    format_duration(result.audio.duration_seconds),
                    result.turn_count,
                    result.text_audit.word_count,
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            let voice_summary = result
                .voices
                .iter()
                .map(|voice| format!("{} · {}", voice.speaker_label, voice.voice_label))
                .collect::<Vec<_>>()
                .join("  +  ");
            ui.label(egui::RichText::new(voice_summary).small().color(TEXT_MUTED()));
            ui.add_space(8.0);
            let current_composition_id = workspace
                .composition
                .active
                .as_ref()
                .filter(|composition| composition.project_id == workspace.project_id)
                .map(|composition| composition.composition_id.as_str());
            let same_composition = editor_ui.audio_tts_project_id == workspace.project_id
                && current_composition_id == Some(editor_ui.audio_tts_composition_id.as_str());
            if !same_composition {
                ui.colored_label(
                    WARNING(),
                    "Le projet ou le montage actif a changé. Ferme cette fenêtre et rouvre le rendu depuis Sources.",
                );
            }
            if result.word_timing_status != "complete" {
                ui.colored_label(
                    WARNING(),
                    result.word_timing_warning.as_deref().unwrap_or(
                        "Le minutage mot à mot est incomplet; le SRT synchronisé par réplique reste disponible.",
                    ),
                );
            } else {
                ui.label(
                    egui::RichText::new("Le SRT mot à mot est disponible.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            }
            ui.label(
                egui::RichText::new("SRT par réplique conservé avec le rendu.")
                    .small()
                    .color(TEXT_MUTED()),
            );

            egui::Frame::new()
                .fill(INPUT_BG())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(RADIUS_CONTROL)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    verified_line(
                        ui,
                        &format!(
                            "MP3 vérifié · {:.1} min",
                            result.audio.duration_seconds / 60.0
                        ),
                    );
                    render_preview_controls(ui, ctx, editor_ui);
                    let already_inserted = project_audio_result_is_in_composition(
                        workspace,
                        &result,
                        &editor_ui.audio_tts_composition_id,
                    );
                    let approved = editor_ui.audio_tts_result_approved
                        && result.review_status.as_deref() == Some("approved")
                        && result.review_composition_id.as_deref()
                            == Some(editor_ui.audio_tts_composition_id.as_str());
                    let can_approve = same_composition && editor_ui.audio_tts_can_be_approved();
                    let mut approval_requested = false;
                    ui.horizontal(|ui| {
                        let label = if already_inserted {
                            "Déjà inséré dans ce montage"
                        } else {
                            "Valider le rendu"
                        };
                        if validate_listened_button(
                            ui,
                            approved || already_inserted || can_approve,
                            approved || already_inserted,
                            label,
                        )
                        .clicked()
                        {
                            approval_requested = true;
                        }
                        render_volume_control(ui, editor_ui);
                    });
                    if approval_requested && can_approve && !already_inserted {
                        editor_ui.audio_tts_approve_requested = true;
                        ctx.request_repaint();
                    }
                    if !approved && !already_inserted && !can_approve {
                        ui.label(
                            egui::RichText::new("La validation s’active après l’écoute complète du MP3.")
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
                    if already_inserted {
                        verified_line(ui, "Ce rendu est déjà présent dans ce montage.");
                    }
                });

            if let Some(notice) = &editor_ui.audio_tts_notice {
                ui.colored_label(COMMENT_RESOLVED(), notice);
            }
            if let Some(error) = &editor_ui.audio_tts_error {
                ui.colored_label(ERROR(), error);
            }
            if let Some(error) = &editor_ui.audio_tts_preview_error {
                ui.colored_label(ERROR(), error);
            }

            let track_available = workspace.composition.active.as_ref().is_some_and(|composition| {
                composition.tracks.iter().any(|track| {
                    super::is_voice_track_name(&track.name) && !track.locked
                })
            });
            let approved_for_this_composition = editor_ui.audio_tts_result_approved
                && result.review_status.as_deref() == Some("approved")
                && result.review_composition_id.as_deref()
                    == Some(editor_ui.audio_tts_composition_id.as_str());
            let already_inserted = project_audio_result_is_in_composition(
                workspace,
                &result,
                &editor_ui.audio_tts_composition_id,
            );
            let can_insert = same_composition
                && approved_for_this_composition
                && !already_inserted
                && track_available
                && editor_ui.audio_tts_status == AudioTtsStatus::Ready;
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Fermer").clicked() {
                    *should_close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = egui::RichText::new("Insérer dans la timeline")
                        .strong()
                        .color(if can_insert { ON_ACCENT() } else { TEXT_DISABLED() });
                    let button = if can_insert {
                        egui::Button::new(label).fill(ACCENT())
                    } else {
                        egui::Button::new(label)
                    };
                    if ui.add_enabled(can_insert, button).clicked() {
                        *should_insert = true;
                    }
                });
            });
            if approved_for_this_composition && !track_available && !already_inserted {
                ui.colored_label(WARNING(), "Déverrouille ou ajoute une piste Voix pour insérer ce rendu.");
            }
        });
}

fn project_audio_result_is_in_composition(
    workspace: &StudioWorkspace,
    result: &crate::editing_studio::ProjectAudioResult,
    composition_id: &str,
) -> bool {
    workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| {
            composition.project_id == workspace.project_id
                && composition.composition_id == composition_id
        })
        .is_some_and(|composition| {
            super::project_audio_clip_id(composition, &result.audio.sha256).is_some()
        })
}

fn format_duration(duration_seconds: f64) -> String {
    let total = duration_seconds.max(0.0).round() as u64;
    format!("{} min {:02} s", total / 60, total % 60)
}

fn render_workflow_step(
    ui: &mut egui::Ui,
    number: &str,
    label: &str,
    active: bool,
    complete: bool,
) {
    let color = if complete {
        COMMENT_RESOLVED()
    } else if active {
        ACCENT()
    } else {
        TEXT_MUTED()
    };
    ui.horizontal(|ui| {
        let (marker_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        if complete {
            paint_check(ui, marker_rect.shrink(2.0), color);
        } else {
            ui.painter().text(
                marker_rect.center(),
                egui::Align2::CENTER_CENTER,
                number,
                egui::FontId::proportional(10.0),
                color,
            );
        }
        ui.label(egui::RichText::new(label).small().color(color));
    });
}

fn render_text_section(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    ui.label(
        egui::RichText::new("Texte de narration")
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT()),
    );
    ui.label(
        egui::RichText::new("Saisis le texte complet à lire (max 20 000 caractères). L’extrait d’essai se règle séparément juste en dessous.")
        .small()
        .color(TEXT_MUTED()),
    );
    ui.add_space(4.0);
    let response = ui.add_enabled(
        !busy,
        egui::TextEdit::multiline(&mut editor_ui.audio_tts_text)
            .desired_rows(5)
            .desired_width(f32::INFINITY)
            .hint_text("Texte complet à faire lire…"),
    );
    let count = editor_ui.audio_tts_text.trim().chars().count();
    let words = editor_ui.audio_tts_text.split_whitespace().count();
    ui.label(
        egui::RichText::new(format!(
            "{count} / {} caractères · {words} mots",
            format_with_thousands(20_000)
        ))
        .small()
        .color(if count > 20_000 { ERROR() } else { TEXT_MUTED() }),
    );
    response.changed()
}

fn render_audition_section(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    let mut changed = false;
    let mut excerpt = editor_ui.resolved_audio_tts_test_excerpt();
    egui::CollapsingHeader::new("Extrait pour tester la voix · 1 500 caractères max")
        .id_salt("audio-tts-test-excerpt")
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "Par défaut, le test reprend le début de la narration. Tu peux choisir un autre extrait.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);
            let response = ui.add_enabled(
                !busy,
                egui::TextEdit::multiline(&mut excerpt)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("Un ou deux paragraphes représentatifs…"),
            );
            if response.changed() {
                editor_ui.audio_tts_test_excerpt = Some(excerpt.clone());
                changed = true;
            }
            let count = excerpt.trim().chars().count();
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{count} / 1 500 caractères"))
                        .small()
                        .color(if count > 1_500 { ERROR() } else { TEXT_MUTED() }),
                );
                if editor_ui.audio_tts_test_excerpt.is_some()
                    && ui.small_button("Reprendre le début de la narration").clicked()
                {
                    editor_ui.audio_tts_test_excerpt = None;
                    changed = true;
                }
            });
        });
    changed
}

fn format_with_thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push('\u{00a0}');
        }
        grouped.push(character);
    }
    grouped
}

fn render_voice_section(
    ui: &mut egui::Ui,
    project_id: &str,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    let mut changed = false;
    ui.label(
        egui::RichText::new("Langue et voix")
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT()),
    );
    ui.add_space(4.0);

    let lang_labels: &[(&str, &str, &str)] = &[
        ("auto", "Auto · selon le texte", "toutes langues confondues"),
        ("fr", "Français (France)", "en français"),
        ("en", "English", "en anglais"),
        ("es", "Español", "en espagnol"),
        ("it", "Italiano", "en italien"),
        ("de", "Deutsch", "en allemand"),
        ("pt", "Português", "en portugais"),
    ];
    let selected_lang_label = lang_labels
        .iter()
        .find(|(value, ..)| *value == editor_ui.audio_tts_language.as_str())
        .map(|(_, label, _)| *label)
        .unwrap_or("Français (France)");
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Langue :").color(TEXT_MUTED()));
        ui.add_enabled_ui(!busy, |ui| {
            egui::ComboBox::from_id_salt("audio-tts-language")
                .width(150.0)
                .selected_text(selected_lang_label)
                .show_ui(ui, |ui| {
                    for (value, label, _) in lang_labels {
                        changed |= ui
                            .selectable_value(
                                &mut editor_ui.audio_tts_language,
                                value.to_string(),
                                *label,
                            )
                            .changed();
                    }
                });
        });
        ui.add_space(10.0);
        ui.label(egui::RichText::new("Rechercher :").color(TEXT_MUTED()));
        ui.add_enabled(
            !busy,
            egui::TextEdit::singleline(&mut editor_ui.audio_tts_voice_query)
                .desired_width(f32::INFINITY)
                .hint_text("Nom, région, genre..."),
        );
    });

    if !matches!(
        editor_ui.audio_tts_language.as_str(),
        "auto" | "fr" | "en" | "es" | "it" | "de" | "pt"
    ) {
        editor_ui.audio_tts_language = "fr".to_owned();
        changed = true;
    }

    ui.add_space(6.0);

    let query = editor_ui.audio_tts_voice_query.trim().to_lowercase();
    let language_pool = tts_voices_for_language(&editor_ui.audio_tts_language);
    let mut entries: Vec<&'static TtsVoiceEntry> = if query.is_empty() {
        language_pool
    } else {
        language_pool
            .into_iter()
            .filter(|entry| {
                format!(
                    "{} {} {} {} {}",
                    entry.name, entry.region, entry.gender, entry.locale, entry.language_label
                )
                .to_lowercase()
                .contains(&query)
            })
            .collect()
    };
    entries.sort_by_key(|entry| !entry.is_default);

    ui.add_space(4.0);
    let catalog_total = tts_voices()
        .iter()
        .filter(|entry| !is_forbidden_voice(&entry.key, &entry.id))
        .count();
    let scope = lang_labels
        .iter()
        .find(|(value, _, _)| *value == editor_ui.audio_tts_language.as_str())
        .map(|(_, _, scope)| *scope)
        .unwrap_or("toutes langues confondues");
    ui.label(
        egui::RichText::new(format!(
            "Voix disponibles · {} voix {scope} ({catalog_total} dans le catalogue)",
            entries.len()
        ))
        .small()
        .color(TEXT_MUTED()),
    );
    ui.add_space(4.0);

    egui::Frame::new()
        .fill(INPUT_BG())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(RADIUS_CONTROL)
        .inner_margin(egui::Margin::same(2))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("audio-tts-voice-list")
                .max_height(130.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if entries.is_empty() {
                        ui.label(
                            egui::RichText::new("Aucune voix trouvée.")
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
                    for entry in entries {
                        let selected = entry.key == editor_ui.audio_tts_voice
                            && (editor_ui.audio_tts_language == "auto"
                                || editor_ui.audio_tts_language == entry.language);
                        let (row_rect, row_response) = ui.allocate_at_least(
                            egui::vec2(ui.available_width(), 25.0),
                            egui::Sense::click(),
                        );
                        if selected {
                            ui.painter().rect_filled(
                                row_rect,
                                egui::CornerRadius::ZERO,
                                ROW_SELECTED(),
                            );
                        }

                        let mid_y = row_rect.center().y;
                        ui.painter().circle_stroke(
                            egui::pos2(row_rect.min.x + 13.0, mid_y),
                            5.0,
                            egui::Stroke::new(1.0, if selected { ACCENT() } else { TEXT_MUTED() }),
                        );
                        if selected {
                            ui.painter().circle_filled(
                                egui::pos2(row_rect.min.x + 13.0, mid_y),
                                2.5,
                                ACCENT(),
                            );
                        }
                        let name = if entry.is_default {
                            format!("{} · défaut", entry.name)
                        } else {
                            entry.name.clone()
                        };
                        let name_text = egui::RichText::new(name).size(TEXT_SMALL);
                        let name_text = if selected {
                            name_text.strong().color(ACCENT())
                        } else {
                            name_text.color(TEXT())
                        };
                        ui.put(
                            egui::Rect::from_min_max(
                                egui::pos2(row_rect.min.x + 24.0, row_rect.min.y),
                                egui::pos2(row_rect.min.x + 194.0, row_rect.max.y),
                            ),
                            egui::Label::new(name_text)
                                .truncate()
                                .halign(egui::Align::LEFT),
                        );
                        ui.put(
                            egui::Rect::from_min_max(
                                egui::pos2(row_rect.min.x + 198.0, row_rect.min.y),
                                egui::pos2(row_rect.max.x - 8.0, row_rect.max.y),
                            ),
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{} · {} · {}",
                                    entry.region, entry.gender, entry.locale
                                ))
                                .size(TEXT_TINY)
                                .color(TEXT_MUTED()),
                            )
                            .truncate()
                            .halign(egui::Align::LEFT),
                        );
                        if row_response.clicked() && !busy && !selected {
                            editor_ui.audio_tts_voice = entry.key.clone();
                            apply_voice_language(entry, editor_ui);
                            changed = true;
                        }
                    }
                });
        });

    let available_for_language = tts_voices_for_language(&editor_ui.audio_tts_language);
    if !available_for_language
        .iter()
        .any(|entry| entry.key == editor_ui.audio_tts_voice)
    {
        editor_ui.audio_tts_voice = "female".to_owned();
        changed = true;
    }
    if editor_ui.audio_tts_language == "auto"
        && matches!(
            editor_ui.audio_tts_voice.as_str(),
            "denise" | "ariane" | "charline"
        )
    {
        ui.colored_label(
            WARNING(),
            "Cette voix demande un texte détecté en français. Choisis Français pour verrouiller la langue.",
        );
    }
    if let Some(approval) = &editor_ui.audio_tts_approved_voice
        && !approval.matches(
            project_id,
            &editor_ui.audio_tts_voice,
            &editor_ui.audio_tts_language,
            &editor_ui.audio_tts_profile,
            &effective_tts_settings(editor_ui),
        )
    {
        ui.colored_label(
            WARNING(),
            "La voix, la langue, le profil ou les réglages actuels diffèrent de l’audition validée. Génère et valide une nouvelle audition avant la narration complète.",
        );
    }
    changed
}

fn render_audition_variants(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) {
    if editor_ui.audio_tts_result_purpose != "audition" || editor_ui.audio_tts_variants.is_empty() {
        return;
    }
    ui.label(
        egui::RichText::new("Comparer les quatre auditions")
            .strong()
            .color(TEXT()),
    );
    ui.label(
        egui::RichText::new(
            "Écoute les quatre variantes en entier, puis valide celle que tu préfères.",
        )
        .small()
        .color(TEXT_MUTED()),
    );
    let mut selected: Option<(super::super::app_state::AudioTtsVariant, bool)> = None;
    for variant in &editor_ui.audio_tts_variants {
        let label = match variant.profile.as_str() {
            "natural" => "Naturelle",
            "warm" => "Chaleureuse",
            "clear" => "Claire",
            "dynamic" => "Dynamique",
            _ => continue,
        };
        let active =
            editor_ui.audio_tts_result_request_id.as_deref() == Some(variant.request_id.as_str());
        let duration = variant
            .duration_us
            .map(|value| format!(" · {:.1} s", value as f64 / 1_000_000.0))
            .unwrap_or_default();
        ui.horizontal(|ui| {
            if ui
                .selectable_label(active, format!("{label}{duration}"))
                .clicked()
                && !active
            {
                selected = Some((variant.clone(), false));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let listen_label = if variant.listened {
                    "▶ Réécouter"
                } else {
                    "▶ Écouter"
                };
                if ui.button(listen_label).clicked() {
                    selected = Some((variant.clone(), true));
                }
                let status = if variant.listened {
                    "Écoutée"
                } else {
                    "À écouter"
                };
                ui.label(egui::RichText::new(status).small().color(TEXT_MUTED()));
            });
        });
    }
    if let Some((variant, autoplay)) = selected {
        let changed_variant =
            editor_ui.audio_tts_result_request_id.as_deref() != Some(variant.request_id.as_str());
        close_tts_audio_preview(editor_ui, true);
        editor_ui.audio_tts_profile = variant.profile;
        editor_ui.audio_tts_settings = variant.settings;
        editor_ui.audio_tts_result_path = Some(variant.path);
        editor_ui.audio_tts_result_duration_us = variant.duration_us;
        editor_ui.audio_tts_result_receipt = Some(variant.receipt);
        if changed_variant {
            editor_ui.audio_tts_result_approved = false;
            editor_ui.audio_tts_approved_voice = None;
        }
        editor_ui.audio_tts_result_request_id = Some(variant.request_id);
        editor_ui.audio_tts_preview_autoplay = autoplay;
        editor_ui.audio_tts_preview_completed = false;
    }
}

fn render_status_section(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    project_id: &str,
    editor_ui: &mut EditingStudioUiState,
) {
    match editor_ui.audio_tts_status {
        AudioTtsStatus::Idle => {}
        AudioTtsStatus::Preflight => {
            ui.colored_label(
                TEXT_MUTED(),
                "Préparation en cours… vérification du projet, d’Edge TTS, de FFmpeg et de l’espace disque.",
            );
        }
        AudioTtsStatus::Generating => {
            ui.colored_label(ACCENT(), "Génération et vérification de l’audio en cours…");
        }
        AudioTtsStatus::Ready => {
            render_audition_variants(ui, editor_ui);
            egui::Frame::new()
                .fill(INPUT_BG())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(RADIUS_CONTROL)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    let result_label = if editor_ui.audio_tts_result_purpose == "audition"
                        && editor_ui.audio_tts_variants.len() == 4
                    {
                        "Quatre auditions générées et vérifiées"
                    } else if editor_ui.audio_tts_result_purpose == "audition" {
                        "Test de voix généré et vérifié"
                    } else {
                        "Narration complète générée et vérifiée"
                    };
                    let status_line = match editor_ui.audio_tts_result_duration_us {
                        Some(duration_us) => format!(
                            "{result_label} · Durée : {:.1} s",
                            duration_us as f64 / 1_000_000.0
                        ),
                        None => result_label.to_owned(),
                    };
                    verified_line(ui, &status_line);
                    if editor_ui.audio_tts_project_id != project_id {
                        ui.colored_label(
                            WARNING(),
                            format!("Ce résultat appartient au projet {}. Reviens à ce projet pour l’insérer.", editor_ui.audio_tts_project_id),
                        );
                    }
                    render_preview_controls(ui, ctx, editor_ui);
                    let approved = editor_ui.audio_tts_result_approved;
                    let can_approve = editor_ui.audio_tts_can_be_approved();
                    let validation_label = if editor_ui.audio_tts_result_purpose == "audition" {
                        "Valider l’audition"
                    } else {
                        "Valider la narration"
                    };
                    let mut approval_requested = false;
                    ui.horizontal(|ui| {
                        if validate_listened_button(
                            ui,
                            approved || can_approve,
                            approved,
                            validation_label,
                        )
                        .clicked()
                        {
                            approval_requested = true;
                        }
                        render_volume_control(ui, editor_ui);
                    });
                    if approval_requested {
                        editor_ui.audio_tts_approve_requested = true;
                        ctx.request_repaint();
                    }
                    if !approved && !can_approve {
                        let instruction = if !editor_ui.audio_tts_variants.is_empty()
                            && !editor_ui.audio_tts_all_variants_listened()
                        {
                            "Écoute les quatre variantes en entier pour valider ton choix."
                        } else {
                            "Le bouton de validation s’active à la fin de la lecture."
                        };
                        ui.label(
                            egui::RichText::new(instruction).small().color(TEXT_MUTED()),
                        );
                    }
                    if editor_ui.audio_tts_inserted_clip_id.is_some() {
                        verified_line(ui, "Ce résultat a déjà été inséré dans la timeline.");
                    }
                });
        }
        AudioTtsStatus::Error => {
            if let Some(error) = &editor_ui.audio_tts_error {
                ui.colored_label(ERROR(), error);
            }
        }
    }
    if let Some(notice) = &editor_ui.audio_tts_notice {
        ui.colored_label(COMMENT_RESOLVED(), notice);
    }
    if let Some(error) = &editor_ui.audio_tts_preview_error {
        ui.colored_label(ERROR(), error);
        if !editor_ui.audio_tts_preview_loading
            && ui.button("Réessayer la préparation audio").clicked()
        {
            editor_ui.audio_tts_preview_source_path = None;
        }
    }
}

fn render_preview_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
) {
    if editor_ui.audio_tts_preview_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Préparation de l’écoute audio…");
        });
    }
    if !editor_ui.audio_tts_preview_player.is_open() {
        if !editor_ui.audio_tts_preview_loading
            && editor_ui.audio_tts_preview_error.is_none()
            && ui.button("Préparer l’écoute").clicked()
        {
            editor_ui.audio_tts_preview_source_path = None;
        }
        return;
    }

    ui.horizontal(|ui| {
        if editor_ui.audio_tts_preview_player.is_playing() {
            if ui.button("Pause").clicked() {
                if let Err(error) = editor_ui.audio_tts_preview_player.pause() {
                    editor_ui.audio_tts_preview_error = Some(error);
                }
            }
        } else {
            let label = if editor_ui.audio_tts_preview_player.is_paused() {
                "Reprendre"
            } else {
                "Lire"
            };
            if ui.button(label).clicked() {
                match editor_ui.audio_tts_preview_player.play() {
                    Ok(()) => editor_ui.audio_tts_preview_started = true,
                    Err(error) => editor_ui.audio_tts_preview_error = Some(error),
                }
            }
        }
        if ui.button("Recommencer").clicked() {
            if let Err(error) = editor_ui.audio_tts_preview_player.stop() {
                editor_ui.audio_tts_preview_error = Some(error);
            } else if let Err(error) = editor_ui.audio_tts_preview_player.play() {
                editor_ui.audio_tts_preview_error = Some(error);
            } else {
                editor_ui.audio_tts_preview_started = true;
            }
        }

        let duration_ms = editor_ui.audio_tts_preview_player.duration_ms();
        let position_ms = editor_ui.audio_tts_preview_player.position_ms();
        let is_playing = editor_ui.audio_tts_preview_player.is_playing();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{:.2} s / {:.2} s",
                    position_ms as f64 / 1000.0,
                    duration_ms as f64 / 1000.0,
                ))
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
            );
            let mut position = position_ms;
            let seek = ui.add_enabled(
                !is_playing && editor_ui.audio_tts_preview_completed,
                egui::Slider::new(&mut position, 0..=duration_ms).show_value(false),
            );
            if seek.changed() {
                if let Err(error) = editor_ui.audio_tts_preview_player.seek(position) {
                    editor_ui.audio_tts_preview_error = Some(error);
                }
            }
        });
    });
    if editor_ui.audio_tts_preview_player.is_playing() {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn render_volume_control(ui: &mut egui::Ui, editor_ui: &mut EditingStudioUiState) {
    if !editor_ui.audio_tts_preview_player.is_open() {
        return;
    }
    let mut volume = editor_ui.audio_tts_preview_player.volume_percent();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let slider = ui.add_sized(
            [110.0, 20.0],
            egui::Slider::new(&mut volume, 0..=100).show_value(false),
        );
        ui.label(
            egui::RichText::new(format!("{volume}"))
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
        ui.label(
            egui::RichText::new("Volume")
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
        if slider.changed()
            && let Err(error) = editor_ui
                .audio_tts_preview_player
                .set_volume_percent(volume)
        {
            editor_ui.audio_tts_preview_error = Some(error);
        }
    });
}

fn apply_voice_language(entry: &TtsVoiceEntry, editor_ui: &mut EditingStudioUiState) {
    if matches!(entry.key.as_str(), "denise" | "ariane" | "charline") {
        editor_ui.audio_tts_language = "fr".to_owned();
    } else if matches!(entry.key.as_str(), "male" | "female")
        && editor_ui.audio_tts_language != "auto"
        && editor_ui.audio_tts_language != entry.language
    {
        editor_ui.audio_tts_language = entry.language.clone();
    }
}

fn effective_tts_settings(
    editor_ui: &EditingStudioUiState,
) -> std::collections::BTreeMap<String, i32> {
    super::effective_tts_settings(editor_ui)
}

fn current_voice_is_approved(project_id: &str, editor_ui: &EditingStudioUiState) -> bool {
    editor_ui
        .audio_tts_approved_voice
        .as_ref()
        .is_some_and(|approval| {
            approval.matches(
                project_id,
                &editor_ui.audio_tts_voice,
                &editor_ui.audio_tts_language,
                &editor_ui.audio_tts_profile,
                &effective_tts_settings(editor_ui),
            )
        })
}

pub(super) fn invalidate_tts_result(editor_ui: &mut EditingStudioUiState, forget_preview: bool) {
    close_tts_audio_preview(editor_ui, forget_preview);
    editor_ui.audio_tts_status = AudioTtsStatus::Idle;
    editor_ui.audio_tts_request_path = None;
    editor_ui.audio_tts_request_sha256.clear();
    editor_ui.audio_tts_request_id = None;
    editor_ui.audio_tts_result_path = None;
    editor_ui.audio_tts_result_duration_us = None;
    editor_ui.audio_tts_result_text = None;
    editor_ui.audio_tts_result_request_id = None;
    editor_ui.audio_tts_variants.clear();
    editor_ui.audio_tts_result_purpose.clear();
    editor_ui.audio_tts_result_receipt = None;
    editor_ui.audio_tts_result_approved = false;
    editor_ui.audio_tts_inserted_clip_id = None;
    editor_ui.audio_tts_project_result = None;
    editor_ui.audio_tts_composition_id.clear();
    editor_ui.audio_tts_error = None;
    editor_ui.audio_tts_notice =
        Some("La demande a changé. Génère un nouvel audio pour continuer.".to_owned());
}

fn start_tts_audio_preview(
    ctx: &egui::Context,
    source_path: String,
    editor_ui: &mut EditingStudioUiState,
) {
    let autoplay = editor_ui.audio_tts_preview_autoplay;
    close_tts_audio_preview(editor_ui, false);
    editor_ui.audio_tts_preview_autoplay = autoplay;
    editor_ui.audio_tts_preview_source_path = Some(source_path.clone());
    editor_ui.audio_tts_preview_error = None;
    editor_ui.audio_tts_preview_loading = true;
    let (sender, receiver) = mpsc::channel();
    let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_cancelled = std::sync::Arc::clone(&cancelled);
    editor_ui.audio_tts_preview_cancel = Some(cancelled);
    editor_ui.audio_tts_preview_receiver = Some(receiver);
    let repaint = ctx.clone();
    let spawn = std::thread::Builder::new()
        .name("audio-tts-preview-preparation".to_owned())
        .spawn(move || {
            let result = (|| {
                let source = PathBuf::from(&source_path);
                if worker_cancelled.load(std::sync::atomic::Ordering::Acquire) {
                    return Err("La préparation de l’écoute audio a été annulée.".to_owned());
                }
                let sha256 =
                    crate::editing_studio::hash_file_cancellable(&source, &worker_cancelled)?;
                let ffmpeg = TrackContentApp::ffmpeg_executable()?;
                let wave_path = crate::audio_preview::prepare_preview_cancellable(
                    &source,
                    &sha256,
                    &ffmpeg,
                    Some(&worker_cancelled),
                )?;
                match crate::audio_preview::prepare_audio_preview_wave(&wave_path) {
                    Ok(prepared) => Ok((wave_path, prepared)),
                    Err(error) => {
                        let _ = std::fs::remove_file(&wave_path);
                        Err(error)
                    }
                }
            })();
            if let Err(std::sync::mpsc::SendError(Ok((path, _)))) = sender.send(result) {
                let _ = std::fs::remove_file(path);
            }
            repaint.request_repaint();
        });
    if let Err(error) = spawn {
        editor_ui.audio_tts_preview_receiver = None;
        editor_ui.audio_tts_preview_cancel = None;
        editor_ui.audio_tts_preview_loading = false;
        editor_ui.audio_tts_preview_error = Some(format!(
            "Impossible de démarrer la préparation de l’écoute audio : {error}"
        ));
    }
    ctx.request_repaint();
}

fn audio_tts_preview_reached_end(
    started: bool,
    duration_ms: u64,
    position_ms: u64,
    is_playing: bool,
) -> bool {
    started && duration_ms > 0 && position_ms >= duration_ms && !is_playing
}

fn mark_audio_tts_variant_listened(
    variants: &mut [super::super::app_state::AudioTtsVariant],
    request_id: Option<&str>,
    selected_path: Option<&str>,
    preview_source_path: Option<&str>,
) -> bool {
    let (Some(request_id), Some(selected_path), Some(preview_source_path)) =
        (request_id, selected_path, preview_source_path)
    else {
        return false;
    };
    if selected_path != preview_source_path {
        return false;
    }
    let Some(variant) = variants
        .iter_mut()
        .find(|variant| variant.request_id == request_id && variant.path == selected_path)
    else {
        return false;
    };
    variant.listened = true;
    true
}

fn poll_tts_audio_preview(ctx: &egui::Context, editor_ui: &mut EditingStudioUiState) {
    if editor_ui.audio_tts_preview_loading {
        let received = editor_ui
            .audio_tts_preview_receiver
            .as_ref()
            .map(Receiver::try_recv);
        match received {
            Some(Ok(Ok((path, prepared)))) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_cancel = None;
                editor_ui.audio_tts_preview_loading = false;
                let open_result = editor_ui.audio_tts_preview_player.open_prepared(prepared);
                let _ = std::fs::remove_file(&path);
                let autoplay = std::mem::take(&mut editor_ui.audio_tts_preview_autoplay);
                match open_result {
                    Ok(_) => {
                        editor_ui.audio_tts_preview_error = None;
                        editor_ui.audio_tts_preview_started = false;
                        editor_ui.audio_tts_preview_completed = false;
                        if autoplay {
                            match editor_ui.audio_tts_preview_player.play() {
                                Ok(()) => editor_ui.audio_tts_preview_started = true,
                                Err(error) => editor_ui.audio_tts_preview_error = Some(error),
                            }
                        }
                    }
                    Err(error) => editor_ui.audio_tts_preview_error = Some(error),
                }
            }
            Some(Ok(Err(error))) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_cancel = None;
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error = Some(error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_cancel = None;
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error = Some(
                    "La préparation de l’écoute audio s’est arrêtée sans résultat.".to_owned(),
                );
            }
            Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(Duration::from_millis(80)),
            None => {
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error =
                    Some("Le canal de préparation audio est indisponible.".to_owned());
            }
        }
    }
    if editor_ui.audio_tts_preview_player.is_open() {
        if let Err(error) = editor_ui.audio_tts_preview_player.refresh() {
            let close_error = editor_ui.audio_tts_preview_player.close().err();
            editor_ui.audio_tts_preview_error = Some(match close_error {
                Some(close_error) => format!("{error} Fermeture du lecteur : {close_error}"),
                None => error,
            });
        }
        let duration_ms = editor_ui.audio_tts_preview_player.duration_ms();
        let position_ms = editor_ui.audio_tts_preview_player.position_ms();
        // WinMM tronque la position rendue : la dernière trame peut rester sous `duration_ms`
        // d'une milliseconde alors que la piste est jouée jusqu'au bout.
        if audio_tts_preview_reached_end(
            editor_ui.audio_tts_preview_started,
            duration_ms,
            position_ms,
            editor_ui.audio_tts_preview_player.is_playing(),
        ) {
            editor_ui.audio_tts_preview_completed = true;
            if editor_ui.audio_tts_result_purpose == "audition" {
                let selected_request_id = editor_ui.audio_tts_result_request_id.clone();
                let selected_path = editor_ui.audio_tts_result_path.clone();
                let preview_path = editor_ui.audio_tts_preview_source_path.clone();
                mark_audio_tts_variant_listened(
                    &mut editor_ui.audio_tts_variants,
                    selected_request_id.as_deref(),
                    selected_path.as_deref(),
                    preview_path.as_deref(),
                );
            }
        }
        if editor_ui.audio_tts_preview_player.is_playing() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

pub(super) fn close_tts_audio_preview(editor_ui: &mut EditingStudioUiState, forget_source: bool) {
    if let Some(cancelled) = editor_ui.audio_tts_preview_cancel.take() {
        cancelled.store(true, std::sync::atomic::Ordering::Release);
    }
    if let Err(error) = editor_ui.audio_tts_preview_player.close() {
        editor_ui.audio_tts_preview_error = Some(error);
    }
    editor_ui.audio_tts_preview_receiver = None;
    editor_ui.audio_tts_preview_loading = false;
    editor_ui.audio_tts_preview_started = false;
    editor_ui.audio_tts_preview_completed = false;
    editor_ui.audio_tts_preview_autoplay = false;
    if forget_source {
        editor_ui.audio_tts_preview_source_path = None;
    }
}

/// La police embarquée ne contient pas U+2713 : les coches sont dessinées.
fn paint_check(ui: &egui::Ui, rect: egui::Rect, color: egui::Color32) {
    let points = vec![
        rect.min + egui::vec2(rect.width() * 0.06, rect.height() * 0.54),
        rect.min + egui::vec2(rect.width() * 0.36, rect.height() * 0.88),
        rect.min + egui::vec2(rect.width() * 0.96, rect.height() * 0.10),
    ];
    let stroke = egui::Stroke::new((rect.width() * 0.12).max(1.0), color);
    ui.painter().add(egui::Shape::line(points, stroke));
}

fn verified_line(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        let side = TEXT_SMALL;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        paint_check(ui, rect, COMMENT_RESOLVED());
        ui.label(
            egui::RichText::new(text)
                .size(TEXT_SMALL)
                .strong()
                .color(COMMENT_RESOLVED()),
        );
    });
}

fn validate_listened_button(
    ui: &mut egui::Ui,
    armed: bool,
    checked: bool,
    label_text: &str,
) -> egui::Response {
    let clickable = armed && !checked;
    let (rect, response) = ui.allocate_at_least(
        egui::vec2(240.0, 24.0),
        if clickable {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let color = if armed { COMMENT_RESOLVED() } else { TEXT() };
    if armed {
        ui.painter().rect_filled(rect, 3, PANEL_RAISED());
        ui.painter().rect_stroke(
            rect,
            3,
            egui::Stroke::new(1.0, COMMENT_RESOLVED()),
            egui::StrokeKind::Inside,
        );
    }
    paint_check(
        ui,
        egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 12.0, rect.center().y - TEXT_TINY / 2.0),
            egui::vec2(TEXT_TINY, TEXT_TINY),
        ),
        color,
    );
    let mut label = egui::Label::new(
        egui::RichText::new(label_text)
            .size(TEXT_TINY)
            .strong()
            .color(color),
    )
    .truncate()
    .halign(egui::Align::LEFT);
    if clickable {
        // Sans ce sens, l'étiquette posée par-dessus la zone cliquable absorbe
        // les clics et le reste du contrôle ne réagit plus.
        label = label.sense(egui::Sense::click());
    }
    let label_response = ui.put(
        egui::Rect::from_min_max(
            egui::pos2(rect.min.x + 26.0, rect.min.y),
            egui::pos2(rect.max.x, rect.max.y),
        ),
        label,
    );
    response.union(label_response)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: egui::Rect =
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1600.0, 1000.0));
    const STUDIO_BOUNDS: egui::Rect =
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1100.0, 1000.0));
    const WIDE_STUDIO_BOUNDS: egui::Rect =
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1300.0, 1000.0));

    fn click_at(
        ctx: &egui::Context,
        position: egui::Pos2,
        mut render_ui: impl FnMut(&egui::Context),
    ) {
        let mut render = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(SCREEN),
                    events,
                    ..Default::default()
                },
                |ctx| render_ui(ctx),
            );
        };

        render(vec![egui::Event::PointerMoved(position)]);
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }

    #[test]
    fn opening_button_release_does_not_dismiss_modal_on_the_same_frame() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        let mut button_rect = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(SCREEN),
                ..Default::default()
            },
            |ctx| {
                button_rect = Some(
                    egui::Area::new(egui::Id::new("tts-open-modal-test-button"))
                        .fixed_pos(egui::pos2(20.0, 20.0))
                        .order(egui::Order::Foreground)
                        .show(ctx, |ui| ui.add(egui::Button::new("Générer une voix TTS")))
                        .inner
                        .rect,
                );
            },
        );
        let button_position = button_rect
            .expect("the test button must be laid out")
            .center();
        let mut button_clicked = false;

        click_at(&ctx, button_position, |ctx| {
            let button_response = egui::Area::new(egui::Id::new("tts-open-modal-test-button"))
                .fixed_pos(egui::pos2(20.0, 20.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| ui.add(egui::Button::new("Générer une voix TTS")))
                .inner;
            if button_response.clicked() {
                button_clicked = true;
                super::super::open_tts_generation_modal(ctx, &mut editor_ui);
            }
            if editor_ui.audio_voice_generator.open {
                render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, STUDIO_BOUNDS);
            }
        });

        assert!(
            button_clicked,
            "the test button must receive the release event"
        );
        assert!(
            editor_ui.audio_voice_generator.open,
            "the button release that opens the TTS modal must not dismiss it as a backdrop click"
        );
    }

    #[test]
    fn backdrop_click_closes_modal_without_clicking_content_behind_it() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.audio_voice_generator.open = true;
        let background_clicks = std::cell::Cell::new(0);

        // The modal registers its backdrop rect on the following frame, so the
        // pointer must arrive after the panel has already been rendered once.
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(SCREEN),
                    ..Default::default()
                },
                |ctx| {
                    render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, STUDIO_BOUNDS);
                },
            );
        }
        assert!(editor_ui.audio_voice_generator.open);

        click_at(&ctx, egui::pos2(80.0, 500.0), |ctx| {
            let background_response =
                egui::Area::new(egui::Id::new("tts-backdrop-test-background"))
                    .fixed_pos(SCREEN.min)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.allocate_exact_size(SCREEN.size(), egui::Sense::click())
                            .1
                    })
                    .inner;
            if background_response.clicked() {
                background_clicks.set(background_clicks.get() + 1);
            }
            render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, STUDIO_BOUNDS);
        });

        assert_eq!(
            background_clicks.get(),
            0,
            "the backdrop click must not reach the content behind the modal"
        );
        assert!(
            !editor_ui.audio_voice_generator.open,
            "clicking the backdrop must close the TTS generation modal"
        );
    }

    #[test]
    fn escape_closes_modal() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.audio_voice_generator.open = true;

        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(SCREEN),
                    ..Default::default()
                },
                |ctx| {
                    render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, STUDIO_BOUNDS)
                },
            );
        }
        assert!(editor_ui.audio_voice_generator.open);

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(SCREEN),
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ctx| render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, STUDIO_BOUNDS),
        );

        assert!(
            !editor_ui.audio_voice_generator.open,
            "Escape must close the TTS generation modal"
        );
    }

    #[test]
    fn resized_backdrop_does_not_capture_sibling_panel_clicks() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.audio_voice_generator.open = true;
        let dock_clicks = std::cell::Cell::new(0);
        let mut render = |ctx: &egui::Context, studio_bounds: egui::Rect| {
            let dock_response = egui::Area::new(egui::Id::new("tts-resize-test-dock"))
                .fixed_pos(SCREEN.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    ui.allocate_exact_size(SCREEN.size(), egui::Sense::click())
                        .1
                })
                .inner;
            if dock_response.clicked() {
                dock_clicks.set(dock_clicks.get() + 1);
            }
            render_tts_generation_modal(ctx, &mut workspace, &mut editor_ui, studio_bounds);
        };

        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(SCREEN),
                    ..Default::default()
                },
                |ctx| render(ctx, WIDE_STUDIO_BOUNDS),
            );
        }
        let position = egui::pos2(1200.0, 900.0);
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(SCREEN),
                    events: vec![
                        egui::Event::PointerMoved(position),
                        egui::Event::PointerButton {
                            pos: position,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| render(ctx, STUDIO_BOUNDS),
            );
        }
        drop(render);

        assert_eq!(
            dock_clicks.get(),
            1,
            "the resized backdrop must not capture a dock click"
        );
        assert!(
            editor_ui.audio_voice_generator.open,
            "a click outside the Studio scope must not dismiss the TTS modal"
        );
    }

    #[test]
    fn tts_preview_counts_as_complete_only_after_playback_reaches_the_end() {
        assert!(audio_tts_preview_reached_end(true, 1_000, 1_000, false));
        assert!(!audio_tts_preview_reached_end(false, 1_000, 1_000, false));
        assert!(!audio_tts_preview_reached_end(true, 0, 0, false));
        assert!(!audio_tts_preview_reached_end(true, 1_000, 999, false));
        assert!(!audio_tts_preview_reached_end(true, 1_000, 1_000, true));
    }

    #[test]
    fn tts_preview_marks_only_the_variant_matching_both_request_and_source_path() {
        use super::super::super::app_state::AudioTtsVariant;

        let mut variants = vec![AudioTtsVariant {
            profile: "natural".to_owned(),
            request_id: "request-natural".to_owned(),
            path: "C:\\voice\\natural\\narration.mp3".to_owned(),
            duration_us: Some(1_000_000),
            receipt: serde_json::Value::Null,
            settings: Default::default(),
            listened: false,
        }];

        assert!(!mark_audio_tts_variant_listened(
            &mut variants,
            Some("stale-request"),
            Some("C:\\voice\\natural\\narration.mp3"),
            Some("C:\\voice\\natural\\narration.mp3"),
        ));
        assert!(!mark_audio_tts_variant_listened(
            &mut variants,
            Some("request-natural"),
            Some("C:\\voice\\natural\\narration.mp3"),
            Some("C:\\voice\\warm\\narration.mp3"),
        ));
        assert!(!variants[0].listened);

        assert!(mark_audio_tts_variant_listened(
            &mut variants,
            Some("request-natural"),
            Some("C:\\voice\\natural\\narration.mp3"),
            Some("C:\\voice\\natural\\narration.mp3"),
        ));
        assert!(variants[0].listened);
    }
}
