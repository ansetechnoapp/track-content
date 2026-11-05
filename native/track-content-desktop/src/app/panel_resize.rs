use super::{editing_studio_theme, egui};

pub(super) const SPLITTER_WIDTH: f32 = 16.0;

const MEDIA_MIN_WIDTH: f32 = 320.0;
const MEDIA_MAX_WIDTH: f32 = 560.0;
const INSPECTOR_MIN_WIDTH: f32 = 260.0;
const INSPECTOR_MAX_WIDTH: f32 = 560.0;
const MONTAGE_PREVIEW_MIN_WIDTH: f32 = 220.0;

pub(super) struct MontagePanelWidths {
    pub media: f32,
    pub inspector: f32,
}

pub(super) fn resolve_montage_widths(
    available_width: f32,
    media_override: Option<f32>,
    inspector_override: Option<f32>,
) -> MontagePanelWidths {
    let maximum_media = maximum_media_width(available_width, INSPECTOR_MIN_WIDTH);
    let automatic_media = (available_width * 0.42)
        .clamp(MEDIA_MIN_WIDTH, 420.0)
        .min(maximum_media);
    let media = media_override
        .unwrap_or(automatic_media)
        .clamp(MEDIA_MIN_WIDTH, maximum_media);

    let maximum_inspector = maximum_inspector_width(available_width, media);
    let automatic_inspector = (available_width * 0.30)
        .clamp(300.0, INSPECTOR_MAX_WIDTH)
        .min(maximum_inspector);
    let inspector = inspector_override
        .unwrap_or(automatic_inspector)
        .clamp(INSPECTOR_MIN_WIDTH, maximum_inspector);

    MontagePanelWidths { media, inspector }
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
        .min(panel_max_width)
        .max(panel_min_width)
}

pub(super) fn maximum_media_width(available_width: f32, inspector_width: f32) -> f32 {
    maximum_panel_width(
        available_width,
        inspector_width,
        2,
        MONTAGE_PREVIEW_MIN_WIDTH,
        MEDIA_MIN_WIDTH,
        MEDIA_MAX_WIDTH,
    )
}

pub(super) fn maximum_inspector_width(available_width: f32, media_width: f32) -> f32 {
    maximum_panel_width(
        available_width,
        media_width,
        2,
        MONTAGE_PREVIEW_MIN_WIDTH,
        INSPECTOR_MIN_WIDTH,
        INSPECTOR_MAX_WIDTH,
    )
}

pub(super) fn vertical_panel_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    id: &'static str,
    accessible_name: &'static str,
    tooltip: &'static str,
) -> Option<f32> {
    let (_, rect) = ui.allocate_space(egui::vec2(SPLITTER_WIDTH, ui.available_height()));
    let response = ui
        .interact(rect, ui.id().with(id), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, accessible_name));
    let response = response.on_hover_text(tooltip);

    let active = response.hovered() || response.dragged();
    let grip_color = if active {
        editing_studio_theme::ACCENT
    } else {
        editing_studio_theme::TEXT_DISABLED
    };
    let center = response.rect.center();
    let painter = ui.painter();
    for offset in [-3.0, 3.0] {
        painter.line_segment(
            [
                egui::pos2(center.x + offset, center.y - 10.0),
                egui::pos2(center.x + offset, center.y + 10.0),
            ],
            egui::Stroke::new(1.5, grip_color),
        );
    }

    response
        .dragged()
        .then(|| ctx.input(|input| input.pointer.delta().x))
}
