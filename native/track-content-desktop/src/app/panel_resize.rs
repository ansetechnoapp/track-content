use super::{editing_studio_theme, egui};

pub(super) const SPLITTER_WIDTH: f32 = 4.0;

const MEDIA_MIN_WIDTH: f32 = 280.0;
pub(super) const MEDIA_MAX_WIDTH: f32 = 720.0;
const INSPECTOR_MIN_WIDTH: f32 = 260.0;
pub(super) const INSPECTOR_MAX_WIDTH: f32 = 720.0;
const MONTAGE_PREVIEW_MIN_WIDTH: f32 = 220.0;
pub(super) const STUDIO_MEDIA_WIDTH_RATIO: f32 = 0.34;
pub(super) const STUDIO_INSPECTOR_WIDTH_RATIO: f32 = 0.31;

pub(super) struct MontagePanelWidths {
    pub media: f32,
    pub inspector: f32,
    pub preview: f32,
}

pub(super) fn resolve_montage_widths(
    available_width: f32,
    media_override: Option<f32>,
    inspector_override: Option<f32>,
) -> MontagePanelWidths {
    let splitters_width = SPLITTER_WIDTH * 2.0;
    let min_needed =
        MEDIA_MIN_WIDTH + INSPECTOR_MIN_WIDTH + MONTAGE_PREVIEW_MIN_WIDTH + splitters_width;
    if available_width < min_needed {
        let left_part = (available_width * STUDIO_MEDIA_WIDTH_RATIO).min(MEDIA_MAX_WIDTH);
        let inspector_part =
            (available_width * STUDIO_INSPECTOR_WIDTH_RATIO).min(INSPECTOR_MAX_WIDTH);
        let preview_part =
            (available_width - left_part - inspector_part - splitters_width).max(0.0);
        return MontagePanelWidths {
            media: left_part,
            inspector: inspector_part,
            preview: preview_part,
        };
    }

    let maximum_media =
        (available_width - INSPECTOR_MIN_WIDTH - splitters_width - MONTAGE_PREVIEW_MIN_WIDTH)
            .clamp(MEDIA_MIN_WIDTH, MEDIA_MAX_WIDTH);
    let automatic_media = (available_width * STUDIO_MEDIA_WIDTH_RATIO)
        .clamp(MEDIA_MIN_WIDTH, MEDIA_MAX_WIDTH)
        .min(maximum_media);
    let media = media_override
        .unwrap_or(automatic_media)
        .clamp(MEDIA_MIN_WIDTH, maximum_media);

    let maximum_inspector = (available_width - media - splitters_width - MONTAGE_PREVIEW_MIN_WIDTH)
        .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH);
    let automatic_inspector = (available_width * STUDIO_INSPECTOR_WIDTH_RATIO)
        .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
        .min(maximum_inspector);
    let inspector = inspector_override
        .unwrap_or(automatic_inspector)
        .clamp(INSPECTOR_MIN_WIDTH, maximum_inspector);

    let preview =
        (available_width - media - inspector - splitters_width).max(MONTAGE_PREVIEW_MIN_WIDTH);

    MontagePanelWidths {
        media,
        inspector,
        preview,
    }
}

pub(super) fn maximum_panel_width(
    available_width: f32,
    other_panel_width: f32,
    splitter_count: usize,
    preview_min_width: f32,
    panel_min_width: f32,
    panel_max_width: f32,
) -> f32 {
    (available_width
        - other_panel_width
        - SPLITTER_WIDTH * splitter_count as f32
        - preview_min_width)
        .clamp(panel_min_width, panel_max_width)
}

pub(super) fn maximum_media_width(available_width: f32, inspector_width: f32) -> f32 {
    (available_width - inspector_width - SPLITTER_WIDTH * 2.0 - MONTAGE_PREVIEW_MIN_WIDTH)
        .clamp(MEDIA_MIN_WIDTH, MEDIA_MAX_WIDTH)
}

pub(super) fn maximum_inspector_width(available_width: f32, media_width: f32) -> f32 {
    (available_width - media_width - SPLITTER_WIDTH * 2.0 - MONTAGE_PREVIEW_MIN_WIDTH)
        .clamp(INSPECTOR_MIN_WIDTH, INSPECTOR_MAX_WIDTH)
}

pub(super) const TEXT_AUDIO_SCRIPT_MIN_WIDTH: f32 = 240.0;
pub(super) const TEXT_AUDIO_SCRIPT_MAX_WIDTH: f32 = 720.0;
pub(super) const TEXT_AUDIO_SKILLS_MIN_WIDTH: f32 = 260.0;
pub(super) const TEXT_AUDIO_SKILLS_MAX_WIDTH: f32 = 720.0;
pub(super) const TEXT_AUDIO_INSPECTOR_MIN_WIDTH: f32 = 260.0;
pub(super) const TEXT_AUDIO_INSPECTOR_MAX_WIDTH: f32 = 720.0;
pub(super) const TEXT_AUDIO_PREVIEW_MIN_WIDTH: f32 = 220.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextAudioPanelWidths {
    pub script: f32,
    pub inspector: f32,
    pub preview: f32,
    pub columns_fit: bool,
}

pub(super) fn resolve_text_audio_widths(
    available_width: f32,
    wide_left_tab: bool,
    script_min_override: Option<f32>,
    script_override: Option<f32>,
    inspector_override: Option<f32>,
) -> TextAudioPanelWidths {
    // Les onglets « Skills » et « Texte » affichent des grilles de cartes : colonne gauche plus large.
    let script_min = script_min_override.unwrap_or(if wide_left_tab {
        TEXT_AUDIO_SKILLS_MIN_WIDTH
    } else {
        TEXT_AUDIO_SCRIPT_MIN_WIDTH
    });
    let script_max = if wide_left_tab {
        TEXT_AUDIO_SKILLS_MAX_WIDTH
    } else {
        TEXT_AUDIO_SCRIPT_MAX_WIDTH
    };
    let splitters_width = SPLITTER_WIDTH * 2.0;
    let min_total_needed = script_min
        + TEXT_AUDIO_INSPECTOR_MIN_WIDTH
        + TEXT_AUDIO_PREVIEW_MIN_WIDTH
        + splitters_width;
    let columns_fit = available_width >= min_total_needed;

    if !columns_fit {
        return TextAudioPanelWidths {
            script: available_width.min(script_max),
            inspector: available_width.min(TEXT_AUDIO_INSPECTOR_MAX_WIDTH),
            preview: available_width,
            columns_fit: false,
        };
    }

    let maximum_script = maximum_panel_width(
        available_width,
        TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
        2,
        TEXT_AUDIO_PREVIEW_MIN_WIDTH,
        script_min,
        script_max,
    );
    let automatic_script = if wide_left_tab {
        (available_width * STUDIO_MEDIA_WIDTH_RATIO)
            .clamp(script_min, script_max)
            .min(maximum_script)
    } else {
        (available_width * STUDIO_MEDIA_WIDTH_RATIO)
            .clamp(script_min, script_max)
            .min(maximum_script)
    };
    let script = script_override
        .unwrap_or(automatic_script)
        .clamp(script_min, maximum_script);

    let maximum_inspector = maximum_panel_width(
        available_width,
        script,
        2,
        TEXT_AUDIO_PREVIEW_MIN_WIDTH,
        TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
        TEXT_AUDIO_INSPECTOR_MAX_WIDTH,
    );
    let automatic_inspector = (available_width * STUDIO_INSPECTOR_WIDTH_RATIO)
        .clamp(
            TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
            TEXT_AUDIO_INSPECTOR_MAX_WIDTH,
        )
        .min(maximum_inspector);
    let inspector = inspector_override
        .unwrap_or(automatic_inspector)
        .clamp(TEXT_AUDIO_INSPECTOR_MIN_WIDTH, maximum_inspector);

    let preview =
        (available_width - script - inspector - splitters_width).max(TEXT_AUDIO_PREVIEW_MIN_WIDTH);

    TextAudioPanelWidths {
        script,
        inspector,
        preview,
        columns_fit: true,
    }
}

pub(super) const SCRIPT_VISUALS_GALLERY_MIN_WIDTH: f32 = 300.0;
pub(super) const SCRIPT_VISUALS_GALLERY_MAX_WIDTH: f32 = 820.0;
pub(super) const SCRIPT_VISUALS_PREVIEW_MIN_WIDTH: f32 = 260.0;
pub(super) const SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH: f32 = 300.0;
pub(super) const SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH: f32 = 640.0;
pub(super) const SCRIPT_VISUALS_GALLERY_WIDTH_RATIO: f32 = 0.36;
pub(super) const SCRIPT_VISUALS_INSPECTOR_WIDTH_RATIO: f32 = 0.30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ScriptVisualsPanelWidths {
    pub gallery: f32,
    pub preview: f32,
    pub inspector: f32,
    pub columns_fit: bool,
}

/// Répartit la largeur utile de la vue **Visuels** en trois colonnes :
/// Galerie | Lecteur vidéo | Inspecteur. Les valeurs de repli suivent le modèle de
/// [`resolve_text_audio_widths`] : sous la largeur minimale totale, les colonnes ne
/// tiennent pas et l'appelant bascule sur un sélecteur compact.
pub(super) fn resolve_script_visuals_widths(
    available_width: f32,
    gallery_override: Option<f32>,
    inspector_override: Option<f32>,
) -> ScriptVisualsPanelWidths {
    let splitters_width = SPLITTER_WIDTH * 2.0;
    let min_total_needed = SCRIPT_VISUALS_GALLERY_MIN_WIDTH
        + SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH
        + SCRIPT_VISUALS_PREVIEW_MIN_WIDTH
        + splitters_width;
    let columns_fit = available_width >= min_total_needed;

    if !columns_fit {
        return ScriptVisualsPanelWidths {
            gallery: available_width.min(SCRIPT_VISUALS_GALLERY_MAX_WIDTH),
            preview: available_width,
            inspector: available_width.min(SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH),
            columns_fit: false,
        };
    }

    let maximum_gallery = maximum_panel_width(
        available_width,
        SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH,
        2,
        SCRIPT_VISUALS_PREVIEW_MIN_WIDTH,
        SCRIPT_VISUALS_GALLERY_MIN_WIDTH,
        SCRIPT_VISUALS_GALLERY_MAX_WIDTH,
    );
    let automatic_gallery = (available_width * SCRIPT_VISUALS_GALLERY_WIDTH_RATIO)
        .clamp(SCRIPT_VISUALS_GALLERY_MIN_WIDTH, SCRIPT_VISUALS_GALLERY_MAX_WIDTH)
        .min(maximum_gallery);
    let gallery = gallery_override
        .unwrap_or(automatic_gallery)
        .clamp(SCRIPT_VISUALS_GALLERY_MIN_WIDTH, maximum_gallery);

    let maximum_inspector = maximum_panel_width(
        available_width,
        gallery,
        2,
        SCRIPT_VISUALS_PREVIEW_MIN_WIDTH,
        SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH,
        SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH,
    );
    let automatic_inspector = (available_width * SCRIPT_VISUALS_INSPECTOR_WIDTH_RATIO)
        .clamp(
            SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH,
            SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH,
        )
        .min(maximum_inspector);
    let inspector = inspector_override
        .unwrap_or(automatic_inspector)
        .clamp(SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH, maximum_inspector);

    let preview = (available_width - gallery - inspector - splitters_width)
        .max(SCRIPT_VISUALS_PREVIEW_MIN_WIDTH);

    ScriptVisualsPanelWidths {
        gallery,
        preview,
        inspector,
        columns_fit: true,
    }
}

pub(super) fn vertical_panel_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: &'static str,
    accessible_name: &'static str,
    tooltip: &'static str,
) -> Option<f32> {
    let (_, rect) = ui.allocate_space(egui::vec2(SPLITTER_WIDTH, ui.available_height()));
    let hit_rect = rect.expand2(egui::vec2(3.0, 0.0));
    let response = ui
        .interact(hit_rect, ui.id().with(id), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, accessible_name));
    let response = response.on_hover_text(tooltip);

    let active = response.hovered() || response.dragged();
    if response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }

    let center_x = rect.center().x;
    if active {
        let grip_color = if response.dragged() {
            editing_studio_theme::ACCENT_HOVER()
        } else {
            editing_studio_theme::ACCENT()
        };
        let line_rect = egui::Rect::from_x_y_ranges(
            (center_x - 1.0)..=(center_x + 1.0),
            (rect.top() + 4.0)..=(rect.bottom() - 4.0),
        );
        ui.painter()
            .rect_filled(line_rect, egui::CornerRadius::same(1), grip_color);
    } else {
        ui.painter().line_segment(
            [
                egui::pos2(center_x, rect.top()),
                egui::pos2(center_x, rect.bottom()),
            ],
            egui::Stroke::new(1.0, editing_studio_theme::SEPARATOR()),
        );
    }

    response
        .dragged()
        .then(|| ctx.input(|input| input.pointer.delta().x))
}

pub(super) fn horizontal_panel_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: &'static str,
    accessible_name: &'static str,
    tooltip: &'static str,
) -> Option<f32> {
    let (_, rect) = ui.allocate_space(egui::vec2(ui.available_width(), SPLITTER_WIDTH));
    let hit_rect = rect.expand2(egui::vec2(0.0, 3.0));
    let response = ui
        .interact(hit_rect, ui.id().with(id), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, accessible_name)
    });
    let response = response.on_hover_text(tooltip);
    if response.clicked() {
        response.request_focus();
    }

    let active = response.hovered() || response.dragged() || response.has_focus();
    let keyboard_delta = if response.has_focus() {
        ctx.input(|input| {
            if input.key_pressed(egui::Key::ArrowDown) {
                8.0
            } else if input.key_pressed(egui::Key::ArrowUp) {
                -8.0
            } else {
                0.0
            }
        })
    } else {
        0.0
    };

    if response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    let center_y = rect.center().y;
    if active {
        let grip_color = if response.dragged() || response.has_focus() {
            editing_studio_theme::ACCENT_HOVER()
        } else {
            editing_studio_theme::ACCENT()
        };
        let line_rect = egui::Rect::from_x_y_ranges(
            (rect.left() + 4.0)..=(rect.right() - 4.0),
            (center_y - 1.0)..=(center_y + 1.0),
        );
        ui.painter()
            .rect_filled(line_rect, egui::CornerRadius::same(1), grip_color);
    } else {
        ui.painter().line_segment(
            [
                egui::pos2(rect.left(), center_y),
                egui::pos2(rect.right(), center_y),
            ],
            egui::Stroke::new(1.0, editing_studio_theme::SEPARATOR()),
        );
    }

    if keyboard_delta != 0.0 {
        Some(keyboard_delta)
    } else {
        response
            .dragged()
            .then(|| ctx.input(|input| input.pointer.delta().y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_audio_widths_budget_and_containment() {
        // Standard resolutions
        for width in [800.0, 1024.0, 1280.0, 1600.0, 1920.0, 2560.0] {
            let widths = resolve_text_audio_widths(width, true, None, None, None);
            assert!(
                widths.columns_fit,
                "Should fit 3 columns on width {}",
                width
            );
            assert!(
                widths.preview >= TEXT_AUDIO_PREVIEW_MIN_WIDTH,
                "Preview on width {} was {} < minimum {}",
                width,
                widths.preview,
                TEXT_AUDIO_PREVIEW_MIN_WIDTH
            );
            assert!(
                widths.script <= TEXT_AUDIO_SKILLS_MAX_WIDTH,
                "Skills width on {} was {} > maximum {}",
                width,
                widths.script,
                TEXT_AUDIO_SKILLS_MAX_WIDTH
            );
            let total = widths.script + widths.preview + widths.inspector + SPLITTER_WIDTH * 2.0;
            assert!(
                (total - width).abs() <= 0.01,
                "Width sum mismatch on {}: sum={} vs available={}",
                width,
                total,
                width
            );
        }
    }

    #[test]
    fn text_audio_widths_narrow_viewport_disables_three_columns() {
        let narrow = 700.0;
        let widths = resolve_text_audio_widths(narrow, true, None, None, None);
        assert!(
            !widths.columns_fit,
            "700px should trigger compact/stacked mode"
        );
    }

    #[test]
    fn text_audio_widths_with_large_overrides_protects_preview() {
        let width = 1024.0;
        // User attempts to drag script to 900px
        let widths = resolve_text_audio_widths(width, true, None, Some(900.0), None);
        assert!(widths.columns_fit);
        assert!(widths.preview >= TEXT_AUDIO_PREVIEW_MIN_WIDTH);
        assert!(widths.script <= TEXT_AUDIO_SKILLS_MAX_WIDTH);
        let total = widths.script + widths.preview + widths.inspector + SPLITTER_WIDTH * 2.0;
        assert!((total - width).abs() <= 0.01);
    }

    #[test]
    fn script_visuals_widths_fit_large_and_compact_windows() {
        // 1920 × 1080 avec sidebar : ~1680 px utiles.
        let wide = resolve_script_visuals_widths(1680.0, None, None);
        assert!(wide.columns_fit);
        assert!((wide.gallery - 604.8).abs() < 0.1);
        assert!((wide.inspector - 504.0).abs() < 0.1);
        assert!(wide.preview >= SCRIPT_VISUALS_PREVIEW_MIN_WIDTH);
        let total = wide.gallery + wide.preview + wide.inspector + SPLITTER_WIDTH * 2.0;
        assert!((total - 1680.0).abs() <= 0.01);

        // 1280 × 820 avec sidebar : ~1050 px utiles.
        let compact = resolve_script_visuals_widths(1050.0, None, None);
        assert!(compact.columns_fit);
        assert!((compact.gallery - 378.0).abs() < 0.1);
        assert!((compact.inspector - 315.0).abs() < 0.1);
        let total = compact.gallery + compact.preview + compact.inspector + SPLITTER_WIDTH * 2.0;
        assert!((total - 1050.0).abs() <= 0.01);
    }

    #[test]
    fn script_visuals_widths_narrow_viewport_disables_three_columns() {
        let widths = resolve_script_visuals_widths(700.0, None, None);
        assert!(!widths.columns_fit);
    }

    #[test]
    fn script_visuals_widths_clamp_extreme_overrides() {
        let width = 1050.0;
        let widths = resolve_script_visuals_widths(width, Some(1200.0), Some(1200.0));
        assert!(widths.columns_fit);
        assert!(widths.gallery <= SCRIPT_VISUALS_GALLERY_MAX_WIDTH);
        assert!(widths.inspector <= SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH);
        assert!(widths.preview >= SCRIPT_VISUALS_PREVIEW_MIN_WIDTH);
        let total = widths.gallery + widths.preview + widths.inspector + SPLITTER_WIDTH * 2.0;
        assert!((total - width).abs() <= 0.01);

        let widths = resolve_script_visuals_widths(1050.0, Some(0.0), Some(0.0));
        assert!(widths.gallery >= SCRIPT_VISUALS_GALLERY_MIN_WIDTH);
        assert!(widths.inspector >= SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH);
        assert!(widths.preview >= SCRIPT_VISUALS_PREVIEW_MIN_WIDTH);
    }

    #[test]
    fn montage_widths_budget_and_containment() {
        for width in [800.0, 1024.0, 1280.0, 1600.0, 1920.0, 2560.0] {
            let widths = resolve_montage_widths(width, None, None);
            assert!(
                widths.preview >= MONTAGE_PREVIEW_MIN_WIDTH,
                "Preview on width {} was {} < minimum {}",
                width,
                widths.preview,
                MONTAGE_PREVIEW_MIN_WIDTH
            );
            assert!(
                widths.media <= MEDIA_MAX_WIDTH,
                "Media on {} was {} > maximum {}",
                width,
                widths.media,
                MEDIA_MAX_WIDTH
            );
            let total = widths.media + widths.preview + widths.inspector + SPLITTER_WIDTH * 2.0;
            assert!(
                (total - width).abs() <= 0.01,
                "Width sum mismatch on {}: sum={} vs available={}",
                width,
                total,
                width
            );
        }
    }

    #[test]
    fn montage_widths_with_large_overrides_protects_preview() {
        let width = 1024.0;
        let widths = resolve_montage_widths(width, Some(900.0), None);
        assert!(widths.preview >= MONTAGE_PREVIEW_MIN_WIDTH);
        assert!(widths.media <= MEDIA_MAX_WIDTH);
        let total = widths.media + widths.preview + widths.inspector + SPLITTER_WIDTH * 2.0;
        assert!((total - width).abs() <= 0.01);
    }
}
