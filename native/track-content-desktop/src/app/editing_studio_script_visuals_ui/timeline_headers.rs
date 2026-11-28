use super::super::editing_studio_theme::{CANVAS, RULER_HEIGHT as THEME_RULER_HEIGHT};
use super::egui;
use super::{ACCENT, PANEL, SEPARATOR, STATUS_SUCCESS, TEXT, TEXT_MUTED, WARNING};
use crate::editing_studio::ScriptVisualDocument;

pub(super) const RULER_HEIGHT: f32 = THEME_RULER_HEIGHT;
pub(super) const ROW_SCRIPT_HEIGHT: f32 = 64.0;
pub(super) const ROW_WAVEFORM_HEIGHT: f32 = 56.0;
pub(super) const ROW_VISUALS_HEIGHT: f32 = 98.0;

const MIN_SCRIPT_HEIGHT: f32 = 34.0;
const MIN_WAVEFORM_HEIGHT: f32 = 30.0;
const MIN_VISUALS_HEIGHT: f32 = 46.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScriptVisualsRowHeights {
    pub(super) script: f32,
    pub(super) waveform: f32,
    pub(super) visuals: f32,
}

impl ScriptVisualsRowHeights {
    pub(super) fn natural() -> Self {
        Self {
            script: ROW_SCRIPT_HEIGHT,
            waveform: ROW_WAVEFORM_HEIGHT,
            visuals: ROW_VISUALS_HEIGHT,
        }
    }

    pub(super) fn total(self) -> f32 {
        self.script + self.waveform + self.visuals
    }

    /// Adapte proportionnellement les trois pistes à la hauteur verticale
    /// disponible afin d'éviter toute coupure de `Visuels (V1)` ou de la barre
    /// de défilement horizontale.
    pub(super) fn fit(available_rows_height: f32) -> Self {
        let natural = Self::natural();
        let natural_total = natural.total();
        let min_total = MIN_SCRIPT_HEIGHT + MIN_WAVEFORM_HEIGHT + MIN_VISUALS_HEIGHT;
        let available = available_rows_height.max(min_total);
        if available >= natural_total {
            return natural;
        }
        let ratio = (available - min_total) / (natural_total - min_total).max(1.0);
        let script = (MIN_SCRIPT_HEIGHT + (ROW_SCRIPT_HEIGHT - MIN_SCRIPT_HEIGHT) * ratio).floor();
        let waveform =
            (MIN_WAVEFORM_HEIGHT + (ROW_WAVEFORM_HEIGHT - MIN_WAVEFORM_HEIGHT) * ratio).floor();
        let visuals = (available - script - waveform).max(MIN_VISUALS_HEIGHT);
        Self {
            script,
            waveform,
            visuals,
        }
    }
}

pub(super) fn draw_track_headers(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    document: &ScriptVisualDocument,
    _workspace: &crate::editing_studio::Workspace,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL());
    painter.line_segment(
        [rect.right_top(), rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    // Coin supérieur gauche aligné avec la règle unifiée.
    let ruler_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), RULER_HEIGHT));
    painter.rect_filled(ruler_rect, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [ruler_rect.left_bottom(), ruler_rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );

    // Piste 1 : Script / Passages.
    let mut y = ruler_rect.bottom();
    let script_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), row_heights.script),
    );
    painter.rect_filled(script_rect, egui::CornerRadius::ZERO, PANEL());
    painter.rect_filled(
        egui::Rect::from_min_size(script_rect.min, egui::vec2(4.0, script_rect.height())),
        egui::CornerRadius::ZERO,
        STATUS_SUCCESS(),
    );
    let script_title_y = script_rect.top() + (script_rect.height() * 0.30).clamp(11.0, 16.0);
    let script_sub_y = script_rect.top() + (script_rect.height() * 0.68).clamp(24.0, 36.0);
    painter.text(
        egui::pos2(script_rect.left() + 12.0, script_title_y),
        egui::Align2::LEFT_CENTER,
        "Script / Passages",
        egui::FontId::proportional(12.0),
        TEXT(),
    );
    if script_rect.height() >= 34.0 {
        painter.text(
            egui::pos2(script_rect.left() + 12.0, script_sub_y),
            egui::Align2::LEFT_CENTER,
            format!("· {} passages · Synchro mot", document.passages.len()),
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
    }
    painter.line_segment(
        [script_rect.left_bottom(), script_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    // Piste 2 : Voix · Waveform.
    y = script_rect.bottom();
    let voice_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), row_heights.waveform),
    );
    painter.rect_filled(voice_rect, egui::CornerRadius::ZERO, PANEL());
    painter.rect_filled(
        egui::Rect::from_min_size(voice_rect.min, egui::vec2(4.0, voice_rect.height())),
        egui::CornerRadius::ZERO,
        WARNING(),
    );
    let voice_title_y = voice_rect.top() + (voice_rect.height() * 0.30).clamp(10.0, 14.0);
    let voice_sub_y = voice_rect.top() + (voice_rect.height() * 0.68).clamp(22.0, 34.0);
    painter.text(
        egui::pos2(voice_rect.left() + 12.0, voice_title_y),
        egui::Align2::LEFT_CENTER,
        "Voix · Waveform",
        egui::FontId::proportional(12.0),
        TEXT(),
    );
    if voice_rect.height() >= 30.0 {
        let voice_subtitle = document.voice_reference.as_ref().map_or_else(
            || "· A1 · Repère des silences".to_owned(),
            |voice| format!("· A1 · {}", voice.label),
        );
        painter.with_clip_rect(voice_rect.shrink2(egui::vec2(6.0, 0.0))).text(
            egui::pos2(voice_rect.left() + 12.0, voice_sub_y),
            egui::Align2::LEFT_CENTER,
            voice_subtitle,
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
    }
    painter.line_segment(
        [voice_rect.left_bottom(), voice_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    // Piste 3 : Visuels V1.
    y = voice_rect.bottom();
    let visuals_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left(), y),
        egui::vec2(rect.width(), row_heights.visuals),
    );
    painter.rect_filled(visuals_rect, egui::CornerRadius::ZERO, PANEL());
    painter.rect_filled(
        egui::Rect::from_min_size(visuals_rect.min, egui::vec2(4.0, visuals_rect.height())),
        egui::CornerRadius::ZERO,
        ACCENT(),
    );
    let visuals_title_y = visuals_rect.top() + (visuals_rect.height() * 0.22).clamp(11.0, 16.0);
    let visuals_sub_y = visuals_rect.top() + (visuals_rect.height() * 0.50).clamp(26.0, 36.0);
    let visuals_hint_y = visuals_rect.top() + (visuals_rect.height() * 0.78).clamp(40.0, 56.0);
    painter.text(
        egui::pos2(visuals_rect.left() + 12.0, visuals_title_y),
        egui::Align2::LEFT_CENTER,
        "Visuels (V1)",
        egui::FontId::proportional(12.0),
        TEXT(),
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
        egui::pos2(visuals_rect.left() + 12.0, visuals_sub_y),
        egui::Align2::LEFT_CENTER,
        format!(
            "· {} placés · {} à illustrer",
            document.placements.len(),
            unillustrated
        ),
        egui::FontId::proportional(10.0),
        TEXT_MUTED(),
    );
    if visuals_rect.height() >= 54.0 {
        painter.text(
            egui::pos2(visuals_rect.left() + 12.0, visuals_hint_y),
            egui::Align2::LEFT_CENTER,
            "Glisser média depuis galerie",
            egui::FontId::proportional(9.0),
            ACCENT(),
        );
    }
    painter.line_segment(
        [visuals_rect.left_bottom(), visuals_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
}

// Expose ruler height for tracks module.
pub(super) const fn ruler_height() -> f32 {
    RULER_HEIGHT
}
