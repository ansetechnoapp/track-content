use crate::editing_studio::{
    Composition, VideoAbAssemblyPreview, VideoAbSource, Workspace as StudioWorkspace,
    scale_video_time_us,
};
use eframe::egui;

use super::app_state::{
    EditingStudioUiState, VideoAbAssemblyUiState, VideoAbAudioModeUi, VideoAbPatternUi,
};
use super::editing_studio_theme as theme;

#[allow(non_snake_case)] fn PANEL() -> egui::Color32 { theme::PANEL() }
#[allow(non_snake_case)] fn LINE() -> egui::Color32 { theme::SEPARATOR() }
#[allow(non_snake_case)] fn TEXT() -> egui::Color32 { theme::TEXT() }
#[allow(non_snake_case)] fn MUTED() -> egui::Color32 { theme::TEXT_MUTED() }
#[allow(non_snake_case)] fn ACCENT() -> egui::Color32 { theme::ACCENT() }
#[allow(non_snake_case)] fn A_FILL() -> egui::Color32 {
    if crate::ui_theme::is_dark_mode() { egui::Color32::from_rgb(25, 47, 51) }
    else { egui::Color32::from_rgb(216, 239, 243) }
}
#[allow(non_snake_case)] fn B_ACCENT() -> egui::Color32 {
    if crate::ui_theme::is_dark_mode() { egui::Color32::from_rgb(160, 138, 255) }
    else { egui::Color32::from_rgb(104, 70, 166) }
}
#[allow(non_snake_case)] fn B_FILL() -> egui::Color32 {
    if crate::ui_theme::is_dark_mode() { egui::Color32::from_rgb(43, 39, 55) }
    else { egui::Color32::from_rgb(231, 225, 244) }
}
#[allow(non_snake_case)] fn ERROR() -> egui::Color32 { theme::ERROR() }
#[allow(non_snake_case)] fn SUCCESS() -> egui::Color32 { theme::STATUS_SUCCESS() }

struct ClipSummary {
    title: String,
    details: String,
    is_video: bool,
}

pub(super) fn draw_timeline_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if synchronize_assembly_context(ctx, workspace, editor_ui).is_none()
        || !editor_ui.video_ab_assembly.active
    {
        return;
    }

    draw_active_controls(ui, ctx, workspace, &mut editor_ui.video_ab_assembly);
}

pub(super) fn draw_toolbar_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let Some(share_mode) = synchronize_assembly_context(ctx, workspace, editor_ui) else {
        return;
    };
    let state = &mut editor_ui.video_ab_assembly;
    let active = state.active;
    let enabled = active || !share_mode;
    let response = ui
        .add_enabled(
            enabled,
            egui::Button::selectable(active, egui::RichText::new("A/B").strong())
                .min_size(egui::vec2(28.0, 28.0)),
        )
        .on_hover_text(if active {
            "Mode Assembler A/B actif · cliquer pour quitter."
        } else if share_mode {
            "Quitte d’abord la sélection de passages."
        } else {
            "Choisir deux clips vidéo voisins dans la même séquence pour alterner leur découpe."
        });
    if response.clicked() {
        if active {
            state.reset();
        } else if let Some(composition_id) = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| composition.composition_id.clone())
        {
            state.begin(&workspace.composition.project_id, &composition_id);
        }
        ctx.request_repaint();
    }
}

fn synchronize_assembly_context(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) -> Option<bool> {
    let Some(composition_id) = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.composition_id.clone())
    else {
        editor_ui.video_ab_assembly.reset();
        return None;
    };
    let project_id = workspace.composition.project_id.clone();
    editor_ui
        .video_ab_assembly
        .reset_if_context_changed(&project_id, &composition_id);

    let share_mode = workspace.composition.timeline_share_selection().enabled();
    if editor_ui.video_ab_assembly.active && share_mode {
        editor_ui.video_ab_assembly.reset();
        workspace.composition.notice =
            Some("La sélection A/B a été quittée avant d’ouvrir la sélection de passages.".into());
        ctx.request_repaint();
    }

    Some(share_mode)
}

pub(super) fn select_timeline_clip(
    state: &mut VideoAbAssemblyUiState,
    workspace: &mut StudioWorkspace,
    clip_id: &str,
) {
    if !state.active {
        return;
    }
    if !workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| composition.clip_exists(clip_id))
    {
        state.message = Some("Ce clip n’existe plus dans la composition.".into());
        return;
    }

    if state.clip_a_id.as_deref() == Some(clip_id) {
        state.clip_a_id = None;
        state.message = None;
        return;
    }
    if state.clip_b_id.as_deref() == Some(clip_id) {
        state.clip_b_id = None;
        state.message = None;
        return;
    }

    if state.clip_a_id.is_none() {
        state.clip_a_id = Some(clip_id.to_owned());
    } else if state.clip_b_id.is_none() {
        state.clip_b_id = Some(clip_id.to_owned());
    } else {
        state.clip_b_id = Some(clip_id.to_owned());
    }

    workspace.composition.select_timeline_clip(clip_id);
    state.message = None;
}

/// Panneau d’inspection complet dédié au mode Assemblage A/B dans la colonne droite.
pub(super) fn draw_inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if synchronize_assembly_context(ctx, workspace, editor_ui).is_none() {
        return;
    }
    let state = &mut editor_ui.video_ab_assembly;
    let (summary_a, summary_b, eligibility, incomplete_reason) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            state.reset();
            return;
        };
        let summary_a = state
            .clip_a_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let summary_b = state
            .clip_b_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let eligibility = state
            .clip_a_id
            .as_deref()
            .zip(state.clip_b_id.as_deref())
            .map(|(clip_a, clip_b)| {
                composition.preview_video_ab_assembly_with_options(
                    clip_a,
                    clip_b,
                    state.to_options(),
                )
            });
        let incomplete_reason = if summary_a.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("A doit être une occurrence vidéo.")
        } else if summary_b.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("B doit être une occurrence vidéo.")
        } else if state.clip_a_id.is_none() || state.clip_b_id.is_none() {
            Some("Choisis deux clips vidéo voisins dans la timeline.")
        } else {
            None
        };
        (summary_a, summary_b, eligibility, incomplete_reason)
    };
    let eligible_preview = eligibility.as_ref().and_then(|result| result.as_ref().ok());
    let eligibility_error = eligibility
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .map(String::as_str);

    // ── En-tête / Badge d'état ───────────────────────────────────────────────────
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, LINE()))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("ASSEMBLAGE A/B")
                        .strong()
                        .size(12.0)
                        .color(ACCENT()),
                );
                let (badge_text, badge_color, badge_bg) = if eligible_preview.is_some() {
                    ("PRÊT", SUCCESS(), theme::STATUS_SUCCESS_BG())
                } else if state.clip_a_id.is_some() || state.clip_b_id.is_some() {
                    (
                        "EN COURS",
                        theme::WARNING(),
                        theme::STATUS_WARNING_BG(),
                    )
                } else {
                    ("SÉLECTION", MUTED(), theme::STATUS_NEUTRAL_BG())
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::new()
                        .fill(badge_bg)
                        .stroke(egui::Stroke::new(1.0, badge_color))
                        .corner_radius(egui::CornerRadius::same(3))
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(badge_text)
                                    .size(9.0)
                                    .strong()
                                    .color(badge_color),
                            );
                        });
                });
            });
            ui.add_space(3.0);
            ui.small(
                "Découpe et alterne deux plans voisins de la même séquence pour créer un montage rythmé sans changer la durée globale.",
            );
        });

    ui.add_space(8.0);

    // ── Section 1 : Sources vidéo A & B ───────────────────────────────────────────
    ui.label(
        egui::RichText::new("SOURCES VIDÉO")
            .strong()
            .size(10.5)
            .color(MUTED()),
    );
    ui.add_space(4.0);

    let card_w = ui.available_width().max(200.0);
    if draw_slot_card(ui, "A", summary_a.as_ref(), card_w) {
        state.clip_a_id = None;
        state.message = None;
    }
    ui.add_space(4.0);
    if draw_slot_card(ui, "B", summary_b.as_ref(), card_w) {
        state.clip_b_id = None;
        state.message = None;
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                state.clip_a_id.is_some() && state.clip_b_id.is_some(),
                egui::Button::new("⇄ Inverser A et B"),
            )
            .on_hover_text("Échanger les rôles A et B sans déplacer la paire sur la timeline.")
            .clicked()
        {
            std::mem::swap(&mut state.clip_a_id, &mut state.clip_b_id);
            state.message = None;
        }
    });

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);

    // ── Section 2 : Modèle d’alternance ──────────────────────────────────────────
    ui.label(
        egui::RichText::new("MODÈLE D’ALTERNANCE")
            .strong()
            .size(10.5)
            .color(MUTED()),
    );
    ui.add_space(4.0);

    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(state.pattern == VideoAbPatternUi::Regular, "⏱ Régulier")
            .on_hover_text("Alternance symétrique à tempo constant (durée égale entre A et B).")
            .clicked()
        {
            state.pattern = VideoAbPatternUi::Regular;
        }
        if ui
            .selectable_label(
                state.pattern == VideoAbPatternUi::Asymmetric,
                "⚖ Asymétrique",
            )
            .on_hover_text(
                "A dominant (sujet/interview) avec brèves coupes de B (illustration B-roll).",
            )
            .clicked()
        {
            state.pattern = VideoAbPatternUi::Asymmetric;
        }
        if ui
            .selectable_label(state.pattern == VideoAbPatternUi::Crescendo, "📈 Crescendo")
            .on_hover_text("Accélération progressive des découpes (montée en tension dramatique).")
            .clicked()
        {
            state.pattern = VideoAbPatternUi::Crescendo;
        }
    });

    ui.add_space(3.0);
    let pattern_desc = match state.pattern {
        VideoAbPatternUi::Regular => "Découpe régulière : blocs de durée identique pour A et B.",
        VideoAbPatternUi::Asymmetric => {
            "Découpe contrastée : conserve A plus longtemps tout en insérant de courts plans de B."
        }
        VideoAbPatternUi::Crescendo => {
            "Tension dramatique : les segments raccourcissent progressivement jusqu'à 0.5 s."
        }
    };
    ui.label(egui::RichText::new(pattern_desc).size(10.0).color(MUTED()));

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);

    // ── Section 3 : Rythme & Cadence ─────────────────────────────────────────────
    ui.label(
        egui::RichText::new("RYTHME & DURÉES")
            .strong()
            .size(10.5)
            .color(MUTED()),
    );
    ui.add_space(4.0);

    match state.pattern {
        VideoAbPatternUi::Regular => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Durée du bloc :").size(11.0).color(TEXT()));
                ui.add(
                    egui::Slider::new(&mut state.duration_a_seconds, 0.5..=8.0)
                        .step_by(0.5)
                        .suffix(" s"),
                );
            });
            state.duration_b_seconds = state.duration_a_seconds;
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.small("Presets :");
                if ui.small_button("1.5 s (Rapide)").clicked() {
                    state.duration_a_seconds = 1.5;
                    state.duration_b_seconds = 1.5;
                }
                if ui.small_button("3.0 s (Standard)").clicked() {
                    state.duration_a_seconds = 3.0;
                    state.duration_b_seconds = 3.0;
                }
                if ui.small_button("5.0 s (Posé)").clicked() {
                    state.duration_a_seconds = 5.0;
                    state.duration_b_seconds = 5.0;
                }
            });
        }
        VideoAbPatternUi::Asymmetric => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Durée A (sujet) :").size(11.0).color(ACCENT()));
                ui.add(
                    egui::Slider::new(&mut state.duration_a_seconds, 1.0..=8.0)
                        .step_by(0.5)
                        .suffix(" s"),
                );
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Durée B (coupe) :").size(11.0).color(B_ACCENT()));
                ui.add(
                    egui::Slider::new(&mut state.duration_b_seconds, 0.5..=5.0)
                        .step_by(0.5)
                        .suffix(" s"),
                );
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.small("Ratios :");
                if ui.small_button("A 3s / B 1.5s").clicked() {
                    state.duration_a_seconds = 3.0;
                    state.duration_b_seconds = 1.5;
                }
                if ui.small_button("A 4s / B 1.0s").clicked() {
                    state.duration_a_seconds = 4.0;
                    state.duration_b_seconds = 1.0;
                }
                if ui.small_button("A 5s / B 2.0s").clicked() {
                    state.duration_a_seconds = 5.0;
                    state.duration_b_seconds = 2.0;
                }
            });
        }
        VideoAbPatternUi::Crescendo => {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Départ crescendo :").size(11.0).color(TEXT()));
                ui.add(
                    egui::Slider::new(&mut state.duration_a_seconds, 2.0..=6.0)
                        .step_by(0.5)
                        .suffix(" s"),
                );
            });
            state.duration_b_seconds = state.duration_a_seconds;
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.small("Départ :");
                if ui.small_button("3.0 s").clicked() {
                    state.duration_a_seconds = 3.0;
                    state.duration_b_seconds = 3.0;
                }
                if ui.small_button("4.0 s").clicked() {
                    state.duration_a_seconds = 4.0;
                    state.duration_b_seconds = 4.0;
                }
                if ui.small_button("5.0 s").clicked() {
                    state.duration_a_seconds = 5.0;
                    state.duration_b_seconds = 5.0;
                }
            });
        }
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);

    // ── Section 4 : Gestion Audio ────────────────────────────────────────────────
    ui.label(
        egui::RichText::new("GESTION AUDIO")
            .strong()
            .size(10.5)
            .color(MUTED()),
    );
    ui.add_space(4.0);

    ui.radio_value(&mut state.audio_mode, VideoAbAudioModeUi::Mute, "🔇 Muet (recommandé)");
    ui.label(
        egui::RichText::new("   Préserve les pistes voix-off et musique de la timeline.")
            .size(9.5)
            .color(MUTED()),
    );
    ui.add_space(2.0);

    ui.radio_value(
        &mut state.audio_mode,
        VideoAbAudioModeUi::KeepAudioA,
        "🎙 Voix A continue",
    );
    ui.label(
        egui::RichText::new("   Seul A conserve son audio sous l’alternance.")
            .size(9.5)
            .color(MUTED()),
    );
    ui.add_space(2.0);

    ui.radio_value(
        &mut state.audio_mode,
        VideoAbAudioModeUi::Alternate,
        "🔊 Alterner audio & vidéo",
    );
    ui.label(
        egui::RichText::new("   Chaque segment A ou B joue son propre audio d’origine.")
            .size(9.5)
            .color(MUTED()),
    );

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);

    // ── Section 5 : Prévisualisation visuelle de l'alternance (Frise) ──────────────
    ui.label(
        egui::RichText::new("APERÇU DU DÉCOUPAGE")
            .strong()
            .size(10.5)
            .color(MUTED()),
    );
    ui.add_space(4.0);

    if let Some(preview) = eligible_preview {
        ui.label(
            egui::RichText::new(format!(
                "{} segments · {:.2} s au total",
                preview.segment_count,
                preview.duration_us as f64 / 1_000_000.0,
            ))
            .strong()
            .size(11.0)
            .color(SUCCESS()),
        );
        ui.add_space(4.0);

        draw_preview_strip(ui, preview);
    } else {
        let hint = eligibility_error
            .or(incomplete_reason)
            .unwrap_or("Sélectionne A et B pour afficher l'aperçu.");
        ui.label(egui::RichText::new(hint).size(10.5).color(ERROR()));
    }

    ui.add_space(10.0);

    // ── Section 6 : Actions ──────────────────────────────────────────────────────
    let create_btn = ui
        .add_enabled(
            eligible_preview.is_some(),
            egui::Button::new(
                egui::RichText::new("Créer l’alternance")
                    .strong()
                    .color(theme::ON_ACCENT()),
            )
            .fill(ACCENT())
            .min_size(egui::vec2(ui.available_width(), 32.0)),
        )
        .on_hover_text(
            eligibility_error
                .or(incomplete_reason)
                .unwrap_or("Remplacer la paire de clips par l’alternance calculée."),
        );
    if create_btn.clicked()
        && let (Some(clip_a_id), Some(clip_b_id)) =
            (state.clip_a_id.as_deref(), state.clip_b_id.as_deref())
    {
        if workspace
            .composition
            .assemble_video_ab_with_options(clip_a_id, clip_b_id, state.to_options())
        {
            workspace.is_playing = false;
            state.reset();
            ctx.request_repaint();
        } else {
            state.message = workspace.composition.error.clone();
            ctx.request_repaint();
        }
    }

    ui.add_space(4.0);
    if ui
        .add_sized(
            egui::vec2(ui.available_width(), 24.0),
            egui::Button::new("Quitter le mode A/B"),
        )
        .clicked()
    {
        state.reset();
        ctx.request_repaint();
    }
}

/// Dessine une frise miniature schématique montrant l'agencement des segments A et B.
fn draw_preview_strip(ui: &mut egui::Ui, preview: &VideoAbAssemblyPreview) {
    let height = 24.0;
    let width = ui.available_width().max(160.0);
    let (rect, _response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, egui::CornerRadius::same(3), theme::PANEL_RAISED());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, LINE()),
        egui::StrokeKind::Inside,
    );

    if preview.duration_us <= 0 || preview.segments.is_empty() {
        return;
    }

    let total_us = preview.duration_us as f32;
    let mut current_x = rect.left();

    for (i, segment) in preview.segments.iter().enumerate() {
        let seg_w = (segment.duration_us as f32 / total_us * rect.width()).max(2.0);
        let seg_rect = egui::Rect::from_min_max(
            egui::pos2(current_x, rect.top()),
            egui::pos2((current_x + seg_w).min(rect.right()), rect.bottom()),
        );
        let is_a = segment.source == VideoAbSource::A;
        let fill = if is_a { A_FILL() } else { B_FILL() };
        let stroke_color = if is_a { ACCENT() } else { B_ACCENT() };

        painter.rect_filled(seg_rect, egui::CornerRadius::ZERO, fill);
        painter.rect_stroke(
            seg_rect,
            egui::CornerRadius::ZERO,
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );

        if seg_w >= 16.0 {
            let label = if is_a { "A" } else { "B" };
            painter.text(
                seg_rect.center(),
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(10.0),
                stroke_color,
            );
        }

        current_x += seg_w;
        if i + 1 == preview.segments.len() {
            break;
        }
    }
}

fn draw_active_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut VideoAbAssemblyUiState,
) {
    let (summary_a, summary_b, eligibility, incomplete_reason) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            state.reset();
            return;
        };
        let summary_a = state
            .clip_a_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let summary_b = state
            .clip_b_id
            .as_deref()
            .map(|clip_id| clip_summary(composition, clip_id));
        let eligibility = state
            .clip_a_id
            .as_deref()
            .zip(state.clip_b_id.as_deref())
            .map(|(clip_a, clip_b)| {
                composition.preview_video_ab_assembly_with_options(
                    clip_a,
                    clip_b,
                    state.to_options(),
                )
            });
        let incomplete_reason = if summary_a.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("A doit être une occurrence vidéo.")
        } else if summary_b.as_ref().is_some_and(|summary| !summary.is_video) {
            Some("B doit être une occurrence vidéo.")
        } else if state.clip_a_id.is_none() || state.clip_b_id.is_none() {
            Some("Choisis A, puis le clip suivant B dans la timeline.")
        } else {
            None
        };
        (summary_a, summary_b, eligibility, incomplete_reason)
    };
    let eligible_preview = eligibility.as_ref().and_then(|result| result.as_ref().ok());
    let eligibility_error = eligibility
        .as_ref()
        .and_then(|result| result.as_ref().err())
        .map(String::as_str);

    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, LINE()))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("ASSEMBLER A/B")
                        .strong()
                        .size(10.5)
                        .color(ACCENT()),
                );
                if draw_slot_card(ui, "A", summary_a.as_ref(), 180.0) {
                    state.clip_a_id = None;
                    state.message = None;
                }
                if draw_slot_card(ui, "B", summary_b.as_ref(), 180.0) {
                    state.clip_b_id = None;
                    state.message = None;
                }
                draw_actions(
                    ui,
                    ctx,
                    workspace,
                    state,
                    eligible_preview,
                    eligibility_error,
                    incomplete_reason,
                );
            });
        });
}

fn draw_slot_card(
    ui: &mut egui::Ui,
    role: &str,
    summary: Option<&ClipSummary>,
    width: f32,
) -> bool {
    let is_a = role == "A";
    let accent = if is_a { ACCENT() } else { B_ACCENT() };
    let fill = if is_a { A_FILL() } else { B_FILL() };
    let mut remove = false;
    ui.allocate_ui_with_layout(
        egui::vec2(width, 48.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, accent))
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    ui.set_width((width - 16.0).max(180.0));
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(role).strong().color(accent));
                        if let Some(summary) = summary {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&summary.title).strong().color(TEXT()),
                                )
                                .truncate(),
                            );
                            if ui
                                .small_button("×")
                                .on_hover_text(format!("Retirer {role}"))
                                .clicked()
                            {
                                remove = true;
                            }
                        } else {
                            ui.label(egui::RichText::new("Choisir dans la timeline").color(MUTED()));
                        }
                    });
                    if let Some(summary) = summary {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&summary.details).size(9.5).color(MUTED()),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.small("Clique sur un clip vidéo.");
                    }
                });
        },
    );
    remove
}

fn draw_actions(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    state: &mut VideoAbAssemblyUiState,
    preview: Option<&VideoAbAssemblyPreview>,
    eligibility_error: Option<&str>,
    incomplete_reason: Option<&str>,
) {
    if ui
        .add_enabled(
            state.clip_a_id.is_some() && state.clip_b_id.is_some(),
            egui::Button::new("⇄ Inverser"),
        )
        .on_hover_text("Échanger les rôles A et B sans déplacer la paire.")
        .clicked()
    {
        std::mem::swap(&mut state.clip_a_id, &mut state.clip_b_id);
        state.message = None;
    }

    let status = if let Some(preview) = preview {
        format!(
            "{} seg. · {:.2} s",
            preview.segment_count,
            preview.duration_us as f64 / 1_000_000.0,
        )
    } else {
        eligibility_error
            .or(incomplete_reason)
            .unwrap_or("Cette paire ne peut pas être assemblée.")
            .to_owned()
    };
    let status = state.message.as_deref().unwrap_or(&status);
    let status_color = if preview.is_some() {
        SUCCESS()
    } else if eligibility_error.is_some() || incomplete_reason.is_some() {
        ERROR()
    } else {
        MUTED()
    };
    ui.add(egui::Label::new(egui::RichText::new(status).size(10.0).color(status_color)).truncate());

    let create = ui
        .add_enabled(
            preview.is_some(),
            egui::Button::new(
                egui::RichText::new("Créer l’alternance")
                    .strong()
                    .color(theme::ON_ACCENT()),
            )
            .fill(ACCENT()),
        )
        .on_hover_text(
            eligibility_error
                .or(incomplete_reason)
                .unwrap_or("Remplacer la paire choisie par l’alternance A/B."),
        );
    if create.clicked()
        && let (Some(clip_a_id), Some(clip_b_id)) =
            (state.clip_a_id.as_deref(), state.clip_b_id.as_deref())
    {
        if workspace
            .composition
            .assemble_video_ab_with_options(clip_a_id, clip_b_id, state.to_options())
        {
            workspace.is_playing = false;
            state.reset();
            ctx.request_repaint();
        } else {
            state.message = workspace.composition.error.clone();
            ctx.request_repaint();
        }
    }

    ui.label(egui::RichText::new("Réglages dans l’Inspecteur ➔").color(ACCENT()).size(10.0));

    if ui.button("Quitter").clicked() {
        state.reset();
        ctx.request_repaint();
    }
}

fn clip_summary(composition: &Composition, clip_id: &str) -> ClipSummary {
    if let Some(clip) = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        let name = composition
            .asset(&clip.asset_id)
            .map(|asset| asset.name.clone())
            .unwrap_or_else(|| "Média vidéo absent".into());
        let rate = composition.video_playback_rate(clip_id);
        let source_duration = scale_video_time_us(clip.duration_us, rate);
        let source_out = clip.source_in_us.saturating_add(source_duration);
        return ClipSummary {
            title: format!("Vidéo · {name}"),
            details: format!(
                "source {}–{} s · timeline {}–{} s · {:.2}×",
                format_us(clip.source_in_us),
                format_us(source_out),
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us)),
                rate,
            ),
            is_video: true,
        };
    }
    if let Some(clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: format!(
                "Image · {}",
                composition
                    .asset(&clip.asset_id)
                    .map_or("Média absent", |asset| asset.name.as_str())
            ),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    if let Some(clip) = composition
        .text_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: "Texte".into(),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    if let Some(clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
    {
        return ClipSummary {
            title: format!(
                "Audio · {}",
                composition
                    .asset(&clip.asset_id)
                    .map_or("Média absent", |asset| asset.name.as_str())
            ),
            details: format!(
                "timeline {}–{} s",
                format_us(clip.start_us),
                format_us(clip.start_us.saturating_add(clip.duration_us))
            ),
            is_video: false,
        };
    }
    ClipSummary {
        title: "Clip absent".into(),
        details: "Ce clip a quitté la composition.".into(),
        is_video: false,
    }
}

fn format_us(time_us: i64) -> String {
    format!("{:.3}", time_us as f64 / 1_000_000.0)
}
