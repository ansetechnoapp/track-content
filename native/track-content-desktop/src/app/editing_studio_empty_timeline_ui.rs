use super::editing_studio_theme::*;
use eframe::egui;

const RULER_HEIGHT: f32 = 24.0;
const FRAME_REFERENCE_HEIGHT: f32 = 28.0;
const MIN_MAJOR_LABEL_SPACING: f32 = 72.0;
const MAJOR_LABEL_WIDTH: f32 = 36.0;
const MAJOR_STEPS_SECONDS: [f32; 9] = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0];

pub(super) struct EmptyTimelineTrack<'a> {
    pub(super) label: &'a str,
    pub(super) accent: egui::Color32,
    pub(super) height_weight: f32,
}

/// Peint la structure d'une timeline sans lire ni modifier l'état du montage.
pub(super) fn paint_empty_timeline(
    ui: &egui::Ui,
    rect: egui::Rect,
    header_width: f32,
    frame_reference: Option<&str>,
    tracks: &[EmptyTimelineTrack<'_>],
    pixels_per_second: f32,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL());

    let header_width = header_width.min((rect.width() * 0.45).max(0.0));
    let canvas_left = rect.left() + header_width;
    let canvas_width = (rect.right() - canvas_left).max(0.0);
    let ruler_height = RULER_HEIGHT.min(rect.height());
    let ruler_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), ruler_height));
    let ruler_header_rect = egui::Rect::from_min_size(
        ruler_rect.min,
        egui::vec2(header_width, ruler_rect.height()),
    );
    let ruler_canvas_rect = egui::Rect::from_min_size(
        egui::pos2(canvas_left, ruler_rect.top()),
        egui::vec2(canvas_width, ruler_rect.height()),
    );
    painter.rect_filled(ruler_header_rect, egui::CornerRadius::ZERO, PANEL_HEADER());
    painter.rect_filled(ruler_canvas_rect, egui::CornerRadius::ZERO, PANEL_HEADER());

    let mut content_top = ruler_rect.bottom();
    if let Some(label) = frame_reference.filter(|_| content_top < rect.bottom()) {
        let row_height = FRAME_REFERENCE_HEIGHT.min(rect.bottom() - content_top);
        let row_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left(), content_top),
            egui::vec2(rect.width(), row_height),
        );
        paint_track_row(ui, row_rect, header_width, label, ACCENT(), 0, true);
        content_top = row_rect.bottom();
    }

    let rows_height = (rect.bottom() - content_top).max(0.0);
    let total_weight = tracks
        .iter()
        .map(|track| track.height_weight.max(0.0))
        .sum::<f32>();
    if rows_height > 0.0 && total_weight > 0.0 {
        let mut row_top = content_top;
        for (index, track) in tracks.iter().enumerate() {
            let row_height = if index + 1 == tracks.len() {
                (rect.bottom() - row_top).max(0.0)
            } else {
                rows_height * track.height_weight.max(0.0) / total_weight
            };
            let row_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left(), row_top),
                egui::vec2(rect.width(), row_height),
            );
            paint_track_row(
                ui,
                row_rect,
                header_width,
                track.label,
                track.accent,
                index,
                false,
            );
            row_top = row_rect.bottom();
        }
    }

    paint_ruler(
        ui,
        rect,
        ruler_rect,
        canvas_left,
        pixels_per_second.max(1.0),
    );
}

fn paint_track_row(
    ui: &egui::Ui,
    row_rect: egui::Rect,
    header_width: f32,
    label: &str,
    accent: egui::Color32,
    index: usize,
    reference: bool,
) {
    if row_rect.height() <= 0.0 {
        return;
    }

    let header_rect =
        egui::Rect::from_min_size(row_rect.min, egui::vec2(header_width, row_rect.height()));
    let canvas_rect = egui::Rect::from_min_size(
        egui::pos2(row_rect.left() + header_width, row_rect.top()),
        egui::vec2(
            (row_rect.width() - header_width).max(0.0),
            row_rect.height(),
        ),
    );
    let header_fill = if reference || index % 2 == 0 {
        PANEL()
    } else {
        GUTTER()
    };
    let canvas_fill = if index % 2 == 0 { CANVAS() } else { PANEL() };
    let painter = ui.painter_at(row_rect);
    painter.rect_filled(header_rect, egui::CornerRadius::ZERO, header_fill);
    painter.rect_filled(canvas_rect, egui::CornerRadius::ZERO, canvas_fill);
    if !reference {
        painter.rect_filled(
            egui::Rect::from_min_size(header_rect.min, egui::vec2(3.0, header_rect.height())),
            egui::CornerRadius::ZERO,
            accent,
        );
    }

    let font = egui::FontId::proportional(11.0);
    let text_color = if reference { ACCENT() } else { TEXT_MUTED() };
    painter.text(
        egui::pos2(header_rect.left() + 12.0, header_rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );
    painter.line_segment(
        [row_rect.left_bottom(), row_rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );
}

fn paint_ruler(
    ui: &egui::Ui,
    timeline_rect: egui::Rect,
    ruler_rect: egui::Rect,
    canvas_left: f32,
    pixels_per_second: f32,
) {
    if ruler_rect.height() <= 0.0 || canvas_left >= timeline_rect.right() {
        return;
    }

    let canvas_width = timeline_rect.right() - canvas_left;
    let major_step = MAJOR_STEPS_SECONDS
        .into_iter()
        .find(|step| step * pixels_per_second >= MIN_MAJOR_LABEL_SPACING)
        .unwrap_or(MAJOR_STEPS_SECONDS[MAJOR_STEPS_SECONDS.len() - 1]);
    let minor_step = major_step / 5.0;
    let last_tick = ((canvas_width / pixels_per_second) / minor_step).floor() as usize;
    let ticks_per_major = (major_step / minor_step).round().max(1.0) as usize;
    let painter = ui.painter_at(timeline_rect);

    for tick_index in 0..=last_tick.min(50_000) {
        let second = tick_index as f32 * minor_step;
        let x = canvas_left + second * pixels_per_second;
        let is_major = tick_index % ticks_per_major == 0;
        let tick_height = if is_major { 8.0 } else { 4.0 };
        painter.line_segment(
            [
                egui::pos2(x, ruler_rect.bottom() - tick_height),
                egui::pos2(x, ruler_rect.bottom()),
            ],
            egui::Stroke::new(1.0, TEXT_DISABLED()),
        );
        if is_major {
            paint_grid_line(&painter, x, ruler_rect.bottom(), timeline_rect.bottom());
            if x + 4.0 + MAJOR_LABEL_WIDTH <= timeline_rect.right() {
                let total_seconds = second.round() as u64;
                painter.text(
                    egui::pos2(x + 4.0, ruler_rect.top() + 4.0),
                    egui::Align2::LEFT_TOP,
                    format!("{:02}:{:02}", total_seconds / 60, total_seconds % 60),
                    egui::FontId::proportional(10.0),
                    TEXT_MUTED(),
                );
            }
        }
    }

    let playhead = egui::pos2(canvas_left, ruler_rect.top());
    painter.add(egui::Shape::convex_polygon(
        vec![
            playhead,
            egui::pos2(playhead.x - 5.0, playhead.y),
            egui::pos2(playhead.x, playhead.y + 6.0),
            egui::pos2(playhead.x + 5.0, playhead.y),
        ],
        ACCENT(),
        egui::Stroke::NONE,
    ));
    painter.line_segment(
        [
            egui::pos2(canvas_left, ruler_rect.top() + 5.0),
            egui::pos2(canvas_left, timeline_rect.bottom()),
        ],
        egui::Stroke::new(1.0, ACCENT()),
    );
}

fn paint_grid_line(painter: &egui::Painter, x: f32, top: f32, bottom: f32) {
    painter.line_segment(
        [egui::pos2(x, top), egui::pos2(x, bottom)],
        egui::Stroke::new(0.5, GRID()),
    );
}
