use super::egui;
use super::{TEXT_MUTED};
use crate::editing_studio::ScriptVisualDocument;

pub(super) const HEADER_WIDTH: f32 = 220.0;
pub(super) const RULER_HEIGHT: f32 = 26.0;
pub(super) const ROW_SCRIPT_HEIGHT: f32 = 64.0;
pub(super) const ROW_WAVEFORM_HEIGHT: f32 = 56.0;
pub(super) const ROW_VISUALS_HEIGHT: f32 = 98.0;

// Couleurs d'accent des pistes.
const ACCENT_SCRIPT: egui::Color32 = egui::Color32::from_rgb(67, 186, 149);
const ACCENT_VOICE: egui::Color32 = egui::Color32::from_rgb(250, 202, 72);
const ACCENT_VISUALS: egui::Color32 = egui::Color32::from_rgb(37, 203, 213);
const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(26, 32, 44);
const STRIP_BG: egui::Color32 = egui::Color32::from_rgb(20, 24, 32);
const BORDER_COLOR: egui::Color32 = egui::Color32::from_rgb(52, 62, 80);

pub(super) fn draw_track_headers(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    rect: egui::Rect,
    document: &ScriptVisualDocument,
    _workspace: &crate::editing_studio::Workspace,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL_BG);
    painter.line_segment(
        [rect.right_top(), rect.right_bottom()],
        egui::Stroke::new(1.0, BORDER_COLOR),
    );

    // En-tête de la règle.
    let ruler_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), RULER_HEIGHT));
    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, STRIP_BG);
    painter.text(
        ruler_rect.center(),
        egui::Align2::CENTER_CENTER,
        "PISTES DE SYNCHRO",
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );

    // Piste 1 : Script / Passages.
    let mut y = ruler_rect.bottom();
    let script_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), ROW_SCRIPT_HEIGHT),
    );
    painter.rect_filled(script_rect, egui::CornerRadius::ZERO, PANEL_BG);
    painter.rect_filled(
        egui::Rect::from_min_size(script_rect.min, egui::vec2(4.0, script_rect.height())),
        egui::CornerRadius::ZERO,
        ACCENT_SCRIPT,
    );
    painter.text(
        egui::pos2(script_rect.left() + 12.0, script_rect.top() + 16.0),
        egui::Align2::LEFT_CENTER,
        "Script / Passages",
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
    painter.text(
        egui::pos2(script_rect.left() + 12.0, script_rect.top() + 36.0),
        egui::Align2::LEFT_CENTER,
        format!("· {} passages · Synchro mot", document.passages.len()),
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );
    painter.line_segment(
        [script_rect.left_bottom(), script_rect.right_bottom()],
        egui::Stroke::new(1.0, BORDER_COLOR),
    );

    // Piste 2 : Voix · Waveform.
    y = script_rect.bottom();
    let voice_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), ROW_WAVEFORM_HEIGHT),
    );
    painter.rect_filled(voice_rect, egui::CornerRadius::ZERO, PANEL_BG);
    painter.rect_filled(
        egui::Rect::from_min_size(voice_rect.min, egui::vec2(4.0, voice_rect.height())),
        egui::CornerRadius::ZERO,
        ACCENT_VOICE,
    );
    painter.text(
        egui::pos2(voice_rect.left() + 12.0, voice_rect.top() + 14.0),
        egui::Align2::LEFT_CENTER,
        "Voix · Waveform",
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
    painter.text(
        egui::pos2(voice_rect.left() + 12.0, voice_rect.top() + 34.0),
        egui::Align2::LEFT_CENTER,
        "· A1 · Repère des silences",
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );
    painter.line_segment(
        [voice_rect.left_bottom(), voice_rect.right_bottom()],
        egui::Stroke::new(1.0, BORDER_COLOR),
    );

    // Piste 3 : Visuels V1.
    y = voice_rect.bottom();
    let visuals_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), ROW_VISUALS_HEIGHT),
    );
    painter.rect_filled(visuals_rect, egui::CornerRadius::ZERO, PANEL_BG);
    painter.rect_filled(
        egui::Rect::from_min_size(visuals_rect.min, egui::vec2(4.0, visuals_rect.height())),
        egui::CornerRadius::ZERO,
        ACCENT_VISUALS,
    );
    painter.text(
        egui::pos2(visuals_rect.left() + 12.0, visuals_rect.top() + 16.0),
        egui::Align2::LEFT_CENTER,
        "Visuels (V1)",
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
    let unillustrated = document
        .passages
        .iter()
        .filter(|p| p.start_us.is_some())
        .filter(|p| {
            !document.placements.iter().any(|pl| {
                pl.review_state != crate::editing_studio::ScriptVisualPlacementReviewState::Reserved
                    && pl.passage_ids.contains(&p.passage_id)
            })
        })
        .count();
    painter.text(
        egui::pos2(visuals_rect.left() + 12.0, visuals_rect.top() + 36.0),
        egui::Align2::LEFT_CENTER,
        format!("· {} placés · {} à illustrer", document.placements.len(), unillustrated),
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );
    painter.text(
        egui::pos2(visuals_rect.left() + 12.0, visuals_rect.top() + 56.0),
        egui::Align2::LEFT_CENTER,
        "Glisser média depuis galerie",
        egui::FontId::proportional(9.0),
        ACCENT_VISUALS,
    );
}

// Expose heights for tracks module.
pub(super) const fn ruler_height() -> f32 {
    RULER_HEIGHT
}
pub(super) const fn row_script_height() -> f32 {
    ROW_SCRIPT_HEIGHT
}
pub(super) const fn row_waveform_height() -> f32 {
    ROW_WAVEFORM_HEIGHT
}
pub(super) const fn row_visuals_height() -> f32 {
    ROW_VISUALS_HEIGHT
}
