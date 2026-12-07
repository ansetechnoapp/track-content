#![allow(dead_code)]

use super::{
    app_state::{DesignTimelineTrimDrag, DesignTimelineUiState},
    egui,
    editing_studio_theme::*,
    editing_studio_timeline_cursor::paint_ruler_scrub_indicator,
    editing_studio_text_audio_ui::set_playhead,
};
use crate::editing_studio::{
    AudioClipKind, Composition, DesignBoard, DesignFrame, TextClip,
    Workspace as StudioWorkspace,
};

const LABEL_WIDTH: f32 = 92.0;
const RULER_HEIGHT: f32 = 24.0;
const FRAME_LANE_HEIGHT: f32 = 58.0;
const TEXT_LANE_HEIGHT: f32 = 26.0;
const AUDIO_LANE_HEIGHT: f32 = 42.0;
const OVERLAY_LANE_HEIGHT: f32 = 26.0;
const BASE_PIXELS_PER_SECOND: f32 = 96.0;
const MAX_CONTENT_WIDTH: f32 = 180_000.0;
const MIN_CLIP_DURATION_US: i64 = 10_000;

#[derive(Clone)]
struct FrameClipItem {
    clip_id: String,
    frame_id: Option<String>,
    revision_id: Option<String>,
    sequence: Option<u32>,
    asset_id: String,
    asset_path: Option<String>,
    start_us: i64,
    duration_us: i64,
}

#[derive(Clone)]
struct TextClipItem {
    text: String,
    start_us: i64,
    duration_us: i64,
}

#[derive(Clone)]
struct AudioClipItem {
    asset_id: String,
    asset_name: String,
    waveform_path: Option<String>,
    kind: AudioClipKind,
    source_in_us: i64,
    asset_duration_us: i64,
    start_us: i64,
    duration_us: i64,
}

#[derive(Clone)]
struct OverlayClipItem {
    clip_id: String,
    label: String,
    start_us: i64,
    duration_us: i64,
    color: egui::Color32,
}

struct TimelineItems {
    frames: Vec<FrameClipItem>,
    text: Vec<TextClipItem>,
    audio: Vec<AudioClipItem>,
    overlays: Vec<OverlayClipItem>,
    duration_us: i64,
}

fn timeline_items(composition: &Composition, board: Option<&DesignBoard>) -> TimelineItems {
    let mut frames = Vec::new();
    let mut overlays = Vec::new();
    for clip in &composition.image_clips {
        let asset_path = composition.asset(&clip.asset_id).map(|asset| asset.path.clone());
        if clip.track_id == "track-v1" {
            let design_frame = clip
                .design_frame_id
                .as_deref()
                .and_then(|frame_id| find_frame(board, frame_id));
            frames.push(FrameClipItem {
                clip_id: clip.clip_id.clone(),
                frame_id: clip.design_frame_id.clone(),
                revision_id: design_frame.map(|frame| frame.current.revision_id.clone()),
                sequence: design_frame.map(|frame| frame.sequence),
                asset_id: clip.asset_id.clone(),
                asset_path,
                start_us: clip.start_us,
                duration_us: clip.duration_us,
            });
        } else {
            overlays.push(OverlayClipItem {
                clip_id: clip.clip_id.clone(),
                label: composition
                    .asset(&clip.asset_id)
                    .map(|asset| asset.name.clone())
                    .unwrap_or_else(|| "Image".into()),
                start_us: clip.start_us,
                duration_us: clip.duration_us,
                color: CLIP_IMAGE_BODY(),
            });
        }
    }
    for clip in &composition.video_clips {
        overlays.push(OverlayClipItem {
            clip_id: clip.clip_id.clone(),
            label: composition
                .asset(&clip.asset_id)
                .map(|asset| asset.name.clone())
                .unwrap_or_else(|| "Vidéo".into()),
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            color: CLIP_VIDEO_BODY(),
        });
    }

    let mut text = composition
        .text_clips
        .iter()
        .map(text_item)
        .collect::<Vec<_>>();
    let mut audio = composition
        .audio_clips
        .iter()
        .map(|clip| {
            let asset = composition.asset(&clip.asset_id);
            AudioClipItem {
                asset_id: clip.asset_id.clone(),
                asset_name: asset
                    .map(|asset| asset.name.clone())
                    .unwrap_or_else(|| clip.kind.label().into()),
                waveform_path: asset.and_then(|asset| asset.waveform_path.clone()),
                kind: clip.kind,
                source_in_us: clip.source_in_us,
                asset_duration_us: asset.map_or(clip.duration_us, |asset| asset.duration_us),
                start_us: composition
                    .effective_audio_clip_start_us(&clip.clip_id, clip.start_us),
                duration_us: clip.duration_us,
            }
        })
        .collect::<Vec<_>>();

    frames.sort_by_key(|clip| (clip.start_us, clip.sequence.unwrap_or(u32::MAX)));
    text.sort_by_key(|clip| clip.start_us);
    audio.sort_by_key(|clip| clip.start_us);
    overlays.sort_by_key(|clip| clip.start_us);

    TimelineItems {
        frames,
        text,
        audio,
        overlays,
        duration_us: composition.duration_us().max(1),
    }
}

fn text_item(clip: &TextClip) -> TextClipItem {
    TextClipItem {
        text: clip.text.clone(),
        start_us: clip.start_us,
        duration_us: clip.duration_us,
    }
}

fn find_frame<'a>(board: Option<&'a DesignBoard>, frame_id: &str) -> Option<&'a DesignFrame> {
    board?
        .scenes
        .iter()
        .flat_map(|scene| &scene.frames)
        .find(|frame| frame.frame_id == frame_id)
}

pub(super) fn design_timeline_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    timeline_state: &mut DesignTimelineUiState,
    height: f32,
) {
    if timeline_state.project_id != workspace.project_id {
        let zoom = timeline_state.zoom;
        *timeline_state = Default::default();
        timeline_state.project_id = workspace.project_id.clone();
        timeline_state.zoom = if zoom > 0.0 { zoom } else { 1.0 };
    }
    if timeline_state.zoom <= 0.0 {
        timeline_state.zoom = 1.0;
    }

    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(4))
        .show(ui, |ui| {
            ui.set_min_size(egui::vec2(ui.available_width(), (height - 8.0).max(0.0)));

            let board = workspace
                .design
                .board
                .as_ref()
                .filter(|board| board.project_id == workspace.project_id);
            let items = workspace
                .composition
                .active
                .as_ref()
                .map(|composition| timeline_items(composition, board));
            let has_overlays = items
                .as_ref()
                .is_some_and(|items| !items.overlays.is_empty());
            let content_height = RULER_HEIGHT
                + FRAME_LANE_HEIGHT
                + TEXT_LANE_HEIGHT
                + AUDIO_LANE_HEIGHT
                + if has_overlays { OVERLAY_LANE_HEIGHT } else { 0.0 };

            let mut scroll_area = egui::ScrollArea::horizontal()
                .id_salt(("unified-composition-timeline", workspace.project_id.clone()))
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(offset) = timeline_state
                .horizontal_scroll_offset_override
                .take()
            {
                scroll_area = scroll_area.horizontal_scroll_offset(offset);
            }

            scroll_area.show(ui, |timeline_ui| {
                let viewport_width = timeline_ui.available_width().max(1.0);
                let content_duration_us = items.as_ref().map_or(10_000_000, |items| {
                    items.duration_us.max(10_000_000)
                });
                let max_zoom = max_zoom_for_duration(content_duration_us);
                timeline_state.zoom =
                    timeline_state.zoom.clamp(0.0001, max_zoom.max(0.0001));
                let pixels_per_second = BASE_PIXELS_PER_SECOND * timeline_state.zoom;
                let time_width = ((content_duration_us as f64 / 1_000_000.0)
                    * pixels_per_second as f64)
                    .min(MAX_CONTENT_WIDTH as f64) as f32;
                let content_width = (LABEL_WIDTH + time_width).max(viewport_width);
                let (canvas_rect, _) = timeline_ui.allocate_exact_size(
                    egui::vec2(content_width, content_height),
                    egui::Sense::hover(),
                );
                draw_timeline_canvas(
                    timeline_ui,
                    ctx,
                    workspace,
                    timeline_state,
                    items.as_ref(),
                    canvas_rect,
                    content_duration_us,
                    pixels_per_second,
                    has_overlays,
                );

                let zoom_hotspot = egui::Rect::from_min_max(
                    egui::pos2(canvas_rect.left() + LABEL_WIDTH, canvas_rect.top()),
                    canvas_rect.right_bottom(),
                );
                let wheel_delta = timeline_ui.input(|input| {
                    if input.modifiers.ctrl
                        && input
                            .pointer
                            .hover_pos()
                            .is_some_and(|pointer| zoom_hotspot.contains(pointer))
                    {
                        input.raw_scroll_delta.y
                    } else {
                        0.0
                    }
                });
                if wheel_delta != 0.0
                    && let Some(pointer) = timeline_ui.input(|input| input.pointer.hover_pos())
                {
                    let old_zoom = timeline_state.zoom;
                    let new_zoom = (old_zoom * 1.12_f32.powf(wheel_delta / 80.0))
                        .clamp(0.0001, max_zoom.max(0.0001));
                    if (new_zoom - old_zoom).abs() > f32::EPSILON {
                        let time_under_pointer = ((pointer.x
                            - canvas_rect.left()
                            - LABEL_WIDTH)
                            .max(0.0)
                            / pixels_per_second.max(0.001))
                            .min(content_duration_us as f32 / 1_000_000.0);
                        let new_pixels_per_second = BASE_PIXELS_PER_SECOND * new_zoom;
                        let viewport_left = timeline_ui.clip_rect().left();
                        timeline_state.horizontal_scroll_offset_override = Some(
                            (viewport_left + LABEL_WIDTH + time_under_pointer * new_pixels_per_second
                                - pointer.x)
                                .max(0.0),
                        );
                        timeline_state.zoom = new_zoom;
                        ctx.input_mut(|input| {
                            input.raw_scroll_delta.y = 0.0;
                            input.smooth_scroll_delta.y = 0.0;
                        });
                        ctx.request_repaint();
                    }
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn draw_timeline_canvas(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    timeline_state: &mut DesignTimelineUiState,
    items: Option<&TimelineItems>,
    canvas_rect: egui::Rect,
    duration_us: i64,
    pixels_per_second: f32,
    has_overlays: bool,
) {
    let painter = ui.painter_at(canvas_rect);
    painter.rect_filled(canvas_rect, egui::CornerRadius::same(3), CANVAS());
    let labels = [
        ("TIMELINE", RULER_HEIGHT),
        ("V1  Frames", FRAME_LANE_HEIGHT),
        ("T1  Texte", TEXT_LANE_HEIGHT),
        ("A1  Audio", AUDIO_LANE_HEIGHT),
    ];
    let mut y = canvas_rect.top();
    for (index, (label, row_height)) in labels.into_iter().enumerate() {
        let row = egui::Rect::from_min_size(
            egui::pos2(canvas_rect.left(), y),
            egui::vec2(canvas_rect.width(), row_height),
        );
        let left = egui::Rect::from_min_size(
            row.min,
            egui::vec2(LABEL_WIDTH, row_height),
        );
        painter.rect_filled(left, egui::CornerRadius::ZERO, STRIP());
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
        if index == 0 {
            draw_header_controls(ui, &painter, left, timeline_state, duration_us);
            draw_ruler(
                &painter,
                row,
                duration_us,
                pixels_per_second,
                ui.clip_rect(),
            );
        } else {
            painter.text(
                egui::pos2(left.left() + 6.0, left.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(TEXT_TINY),
                if index == 1 { ACCENT() } else { TEXT_MUTED() },
            );
        }
        y += row_height;
    }

    let frame_row = egui::Rect::from_min_size(
        egui::pos2(canvas_rect.left(), canvas_rect.top() + RULER_HEIGHT),
        egui::vec2(canvas_rect.width(), FRAME_LANE_HEIGHT),
    );
    let text_row = egui::Rect::from_min_size(
        egui::pos2(frame_row.left(), frame_row.bottom()),
        egui::vec2(canvas_rect.width(), TEXT_LANE_HEIGHT),
    );
    let audio_row = egui::Rect::from_min_size(
        egui::pos2(text_row.left(), text_row.bottom()),
        egui::vec2(canvas_rect.width(), AUDIO_LANE_HEIGHT),
    );
    let overlays_row = egui::Rect::from_min_size(
        egui::pos2(audio_row.left(), audio_row.bottom()),
        egui::vec2(canvas_rect.width(), if has_overlays { OVERLAY_LANE_HEIGHT } else { 0.0 }),
    );

    painter.rect_filled(
        timeline_time_rect(frame_row, LABEL_WIDTH),
        egui::CornerRadius::ZERO,
        GUTTER(),
    );
    painter.rect_filled(
        timeline_time_rect(text_row, LABEL_WIDTH),
        egui::CornerRadius::ZERO,
        PANEL(),
    );
    painter.rect_filled(
        timeline_time_rect(audio_row, LABEL_WIDTH),
        egui::CornerRadius::ZERO,
        GUTTER(),
    );
    if has_overlays {
        painter.rect_filled(
            timeline_time_rect(overlays_row, LABEL_WIDTH),
            egui::CornerRadius::ZERO,
            PANEL(),
        );
        painter.rect_filled(
            egui::Rect::from_min_size(
                overlays_row.min,
                egui::vec2(LABEL_WIDTH, OVERLAY_LANE_HEIGHT),
            ),
            egui::CornerRadius::ZERO,
            STRIP(),
        );
        painter.text(
            egui::pos2(overlays_row.left() + 6.0, overlays_row.center().y),
            egui::Align2::LEFT_CENTER,
            "V2  Incrustations",
            egui::FontId::proportional(TEXT_TINY),
            TEXT_MUTED(),
        );
        painter.line_segment(
            [overlays_row.left_bottom(), overlays_row.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }

    if let Some(items) = items {
        draw_frame_clips(
            ui,
            ctx,
            workspace,
            timeline_state,
            &painter,
            frame_row,
            &items.frames,
            pixels_per_second,
        );
        draw_text_clips(&painter, text_row, &items.text, pixels_per_second);
        draw_audio_clips(
            ui,
            ctx,
            workspace,
            &painter,
            audio_row,
            &items.audio,
            pixels_per_second,
        );
        if has_overlays {
            draw_overlay_clips(
                ui,
                workspace,
                &painter,
                overlays_row,
                &items.overlays,
                pixels_per_second,
            );
        }

        if items.frames.is_empty()
            && items.text.is_empty()
            && items.audio.is_empty()
            && items.overlays.is_empty()
        {
            painter.text(
                egui::pos2(
                    (frame_row.left() + LABEL_WIDTH + frame_row.right()) * 0.5,
                    (frame_row.top() + audio_row.bottom()) * 0.5,
                ),
                egui::Align2::CENTER_CENTER,
                "Aucun clip dans cette composition",
                egui::FontId::proportional(TEXT_SMALL),
                TEXT_MUTED(),
            );
        }
    } else {
        painter.text(
            egui::pos2(
                (frame_row.left() + LABEL_WIDTH + frame_row.right()) * 0.5,
                (frame_row.top() + audio_row.bottom()) * 0.5,
            ),
            egui::Align2::CENTER_CENTER,
            "Chargement de la composition…",
            egui::FontId::proportional(TEXT_SMALL),
            TEXT_MUTED(),
        );
    }

    draw_shared_playhead(
        ui,
        workspace,
        timeline_state,
        &painter,
        canvas_rect,
        duration_us,
        pixels_per_second,
        has_overlays,
    );
}

fn draw_header_controls(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    header: egui::Rect,
    timeline_state: &mut DesignTimelineUiState,
    duration_us: i64,
) {
    painter.text(
        egui::pos2(header.left() + 5.0, header.top() + 5.0),
        egui::Align2::LEFT_TOP,
        "TIMELINE",
        egui::FontId::proportional(TEXT_TINY),
        TEXT_MUTED(),
    );
    let y = header.top() + 14.0;
    let buttons = [
        (egui::Rect::from_min_size(egui::pos2(header.left() + 3.0, y), egui::vec2(18.0, 16.0)), "−"),
        (egui::Rect::from_min_size(egui::pos2(header.left() + 23.0, y), egui::vec2(44.0, 16.0)), "Ajuster"),
        (egui::Rect::from_min_size(egui::pos2(header.left() + 69.0, y), egui::vec2(18.0, 16.0)), "+"),
    ];
    for (index, (rect, label)) in buttons.into_iter().enumerate() {
        let response = ui.interact(rect, ui.id().with(("timeline-zoom", index)), egui::Sense::click());
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(3),
            if response.hovered() { HOVER() } else { PANEL() },
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(if index == 1 { TEXT_TINY } else { TEXT_SMALL }),
            TEXT(),
        );
        if response.clicked() {
            match index {
                0 => {
                    let max_zoom = max_zoom_for_duration(duration_us);
                    timeline_state.zoom =
                        (timeline_state.zoom / 1.25)
                            .clamp(0.0001, max_zoom.max(0.0001));
                }
                1 => {
                    let visible_width = ui.clip_rect().width() - LABEL_WIDTH;
                    let duration_seconds = (duration_us.max(1) as f64 / 1_000_000.0) as f32;
                    timeline_state.zoom =
                        (visible_width / duration_seconds.max(0.001) / BASE_PIXELS_PER_SECOND)
                            .clamp(0.0001, max_zoom_for_duration(duration_us).max(0.0001));
                    timeline_state.horizontal_scroll_offset_override = Some(0.0);
                }
                _ => {
                    let max_zoom = max_zoom_for_duration(duration_us);
                    timeline_state.zoom =
                        (timeline_state.zoom * 1.25)
                            .clamp(0.0001, max_zoom.max(0.0001));
                }
            }
        }
    }
}

fn timeline_time_rect(row: egui::Rect, label_width: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(row.left() + label_width, row.top()),
        row.right_bottom(),
    )
}

fn max_zoom_for_duration(duration_us: i64) -> f32 {
    (MAX_CONTENT_WIDTH - LABEL_WIDTH)
        / ((duration_us.max(1) as f64 / 1_000_000.0) as f32 * BASE_PIXELS_PER_SECOND).max(1.0)
}

fn draw_ruler(
    painter: &egui::Painter,
    ruler: egui::Rect,
    duration_us: i64,
    pixels_per_second: f32,
    visible_rect: egui::Rect,
) {
    let time_rect = egui::Rect::from_min_max(
        egui::pos2(ruler.left() + LABEL_WIDTH, ruler.top()),
        ruler.right_bottom(),
    );
    painter.rect_filled(time_rect, egui::CornerRadius::ZERO, PANEL());
    let seconds = duration_us.max(1) as f32 / 1_000_000.0;
    let step = ruler_step(pixels_per_second);
    let visible_left = visible_rect.left().max(time_rect.left());
    let visible_right = visible_rect.right().min(time_rect.right());
    if visible_left > visible_right {
        return;
    }
    let first_tick = (((visible_left - time_rect.left()).max(0.0)
        / pixels_per_second.max(0.001))
        / step)
        .floor()
        .max(0.0) as u32;
    let last_tick = (((visible_right - time_rect.left()).max(0.0)
        / pixels_per_second.max(0.001))
        / step)
        .ceil()
        .min((seconds / step).ceil()) as u32;
    for index in first_tick..=last_tick {
        let time = index as f32 * step;
        let x = time_rect.left() + time * pixels_per_second;
        if x > time_rect.right() {
            break;
        }
        painter.line_segment(
            [egui::pos2(x, ruler.bottom() - 7.0), egui::pos2(x, ruler.bottom())],
            egui::Stroke::new(1.0, TEXT_MUTED()),
        );
        if index == 0 || (x + 45.0 <= time_rect.right()) {
            painter.text(
                egui::pos2(x + 3.0, ruler.top() + 2.0),
                egui::Align2::LEFT_TOP,
                format_short_time(time),
                egui::FontId::proportional(TEXT_TINY),
                TEXT_MUTED(),
            );
        }
        painter.line_segment(
            [egui::pos2(x, ruler.bottom()), egui::pos2(x, ruler.bottom() + 2.0)],
            egui::Stroke::new(1.0, GRID()),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_frame_clips(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    timeline_state: &mut DesignTimelineUiState,
    painter: &egui::Painter,
    row: egui::Rect,
    clips: &[FrameClipItem],
    pixels_per_second: f32,
) {
    let trim_preview = timeline_state.trim_drag.clone();
    let trim_delta = trim_preview.as_ref().map_or(0, |drag| {
        drag.preview_duration_us
            .saturating_sub(drag.original_duration_us)
    });
    let track_locked = workspace
        .composition
        .active
        .as_ref()
        .is_none_or(|composition| composition.track_is_locked("track-v1"));
    let can_edit = !workspace.composition.read_only() && !track_locked;

    for item in clips {
        let mut start_us = item.start_us;
        let mut duration_us = item.duration_us;
        if let Some(drag) = &trim_preview {
            if drag.clip_id == item.clip_id {
                duration_us = drag.preview_duration_us;
                if !drag.right_edge {
                    start_us = drag
                        .original_start_us
                        .saturating_add(drag.original_duration_us)
                        .saturating_sub(drag.preview_duration_us);
                }
            } else if drag.right_edge
                && item.start_us
                    >= drag.original_start_us.saturating_add(drag.original_duration_us)
            {
                start_us = item.start_us.saturating_add(trim_delta).max(0);
            } else if !drag.right_edge
                && item.start_us.saturating_add(item.duration_us) == drag.original_start_us
            {
                duration_us = item.duration_us.saturating_add(-trim_delta).max(MIN_CLIP_DURATION_US);
            }
        }
        let clip_rect = clip_rect_for_time(row, start_us, duration_us, pixels_per_second, LABEL_WIDTH);
        if clip_rect.width() <= 0.0 || !clip_rect.intersects(ui.clip_rect()) {
            continue;
        }
        let selected = workspace.composition.is_clip_selected(&item.clip_id)
            || item.frame_id.as_deref().is_some_and(|frame_id| {
                workspace
                    .design
                    .board
                    .as_ref()
                    .filter(|board| board.project_id == workspace.project_id)
                    .and_then(|board| find_frame(Some(board), frame_id))
                    .is_some_and(|frame| {
                        workspace.design.selected_revision_id == frame.current.revision_id
                    })
            });
        painter.rect_filled(clip_rect, egui::CornerRadius::same(3), CLIP_IMAGE_BODY());

        if let Some(revision_id) = &item.revision_id {
            let texture_key = (revision_id.clone(), 320);
            if !workspace.design.texture_cache.contains_key(&texture_key) {
                workspace.queue_design_texture(revision_id, 320);
            }
            if let Some(texture) = workspace.design.texture_cache.get(&texture_key) {
                let thumb_rect = clip_rect.shrink2(egui::vec2(2.0, 2.0));
                painter.image(
                    texture.id(),
                    thumb_rect,
                    crop_uv(texture.size(), thumb_rect.width() / thumb_rect.height().max(1.0)),
                    egui::Color32::WHITE,
                );
            }
        } else if !item.asset_id.is_empty()
            && let Some(path) = &item.asset_path
        {
            workspace
                .composition
                .request_image_preview(&item.asset_id, path, ctx);
            if let Some(texture) = workspace.composition.video_preview_texture(&item.asset_id) {
                let thumb_rect = clip_rect.shrink2(egui::vec2(2.0, 2.0));
                painter.image(
                    texture.id(),
                    thumb_rect,
                    crop_uv(texture.size(), thumb_rect.width() / thumb_rect.height().max(1.0)),
                    egui::Color32::WHITE,
                );
            }
        }

        let badge = item
            .sequence
            .map_or_else(|| "Image".to_owned(), |sequence| format!("F{sequence:02}"));
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(clip_rect.left() + 3.0, clip_rect.top() + 3.0),
            egui::vec2((badge.len() as f32 * 6.0 + 8.0).min(clip_rect.width() - 6.0).max(0.0), 14.0),
        );
        if badge_rect.width() > 8.0 {
            painter.rect_filled(
                badge_rect,
                egui::CornerRadius::same(3),
                egui::Color32::from_black_alpha(175),
            );
            painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                badge,
                egui::FontId::proportional(TEXT_TINY),
                egui::Color32::WHITE,
            );
        }
        if clip_rect.width() >= 44.0 {
            painter.text(
                egui::pos2(clip_rect.left() + 4.0, clip_rect.bottom() - 4.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{:.2}s", duration_us.max(0) as f64 / 1_000_000.0),
                egui::FontId::proportional(TEXT_TINY),
                egui::Color32::WHITE,
            );
        }

        let response = ui.interact(
            clip_rect,
            ui.id().with(("composition-frame-clip", &item.clip_id)),
            egui::Sense::click(),
        );
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if selected {
            painter.rect_stroke(
                clip_rect,
                egui::CornerRadius::same(3),
                egui::Stroke::new(1.5, ACCENT()),
                egui::StrokeKind::Inside,
            );
        }
        if response.clicked() {
            workspace.composition.select_clip(Some(item.clip_id.clone()));
            set_playhead(workspace, item.start_us);
            if let Some(revision_id) = &item.revision_id {
                workspace.select_design_revision(revision_id);
            }
        }

        if selected && can_edit && clip_rect.width() >= 22.0 {
            for (right_edge, handle_x) in [
                (false, clip_rect.left()),
                (true, clip_rect.right() - 6.0),
            ] {
                let handle_rect = egui::Rect::from_min_size(
                    egui::pos2(handle_x, clip_rect.top() + 3.0),
                    egui::vec2(6.0, clip_rect.height() - 6.0),
                );
                let cursor = if right_edge {
                    egui::CursorIcon::ResizeWest
                } else {
                    egui::CursorIcon::ResizeEast
                };
                let handle = ui
                    .interact(
                    handle_rect,
                    ui.id().with(("composition-frame-trim", &item.clip_id, right_edge)),
                    egui::Sense::drag(),
                    )
                    .on_hover_cursor(cursor);
                if handle.dragged() {
                    ctx.set_cursor_icon(cursor);
                }
                painter.rect_filled(
                    handle_rect,
                    egui::CornerRadius::same(2),
                    if handle.hovered() || handle.dragged() { ACCENT() } else { egui::Color32::from_white_alpha(180) },
                );
                if handle.drag_started()
                    && let Some(pointer) = handle.interact_pointer_pos()
                {
                    timeline_state.trim_drag = Some(DesignTimelineTrimDrag {
                        clip_id: item.clip_id.clone(),
                        right_edge,
                        original_start_us: item.start_us,
                        original_duration_us: item.duration_us,
                        preview_duration_us: item.duration_us,
                        pointer_origin_x: pointer.x,
                    });
                }
                if handle.dragged()
                    && let Some(pointer) = handle.interact_pointer_pos()
                    && let Some(drag) = timeline_state
                        .trim_drag
                        .as_mut()
                        .filter(|drag| drag.clip_id == item.clip_id)
                {
                    let delta_us = ((pointer.x - drag.pointer_origin_x) as f64
                        / pixels_per_second.max(0.001) as f64
                        * 1_000_000.0)
                        .round() as i64;
                    let duration_delta_us = if drag.right_edge {
                        delta_us
                    } else {
                        -delta_us
                    };
                    drag.preview_duration_us = drag.original_duration_us
                        .saturating_add(duration_delta_us)
                        .max(MIN_CLIP_DURATION_US);
                    ctx.request_repaint();
                }
                if handle.drag_stopped()
                    && let Some(drag) = timeline_state.trim_drag.take()
                {
                    if drag.right_edge {
                        workspace.composition.trim_design_clip_with_ripple(
                            &drag.clip_id,
                            drag.preview_duration_us,
                        );
                    } else {
                        let next_start_us = drag
                            .original_start_us
                            .saturating_add(drag.original_duration_us)
                            .saturating_sub(drag.preview_duration_us);
                        workspace.composition.trim_design_clip_start_with_roll(
                            &drag.clip_id,
                            next_start_us,
                        );
                    }
                    ctx.request_repaint();
                }
            }
        }
    }
}

fn draw_text_clips(
    painter: &egui::Painter,
    row: egui::Rect,
    clips: &[TextClipItem],
    pixels_per_second: f32,
) {
    for item in clips {
        let rect = clip_rect_for_time(row, item.start_us, item.duration_us, pixels_per_second, LABEL_WIDTH)
            .shrink2(egui::vec2(1.0, 2.0));
        if rect.width() <= 0.0 {
            continue;
        }
        painter.rect_filled(rect, egui::CornerRadius::same(3), CLIP_TEXT_BODY());
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &item.text,
            egui::FontId::proportional(TEXT_TINY),
            TEXT(),
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(0.5, CLIP_TEXT_HEAD()),
            egui::StrokeKind::Inside,
        );
    }
}

fn draw_audio_clips(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    painter: &egui::Painter,
    row: egui::Rect,
    clips: &[AudioClipItem],
    pixels_per_second: f32,
) {
    for item in clips {
        let rect = clip_rect_for_time(row, item.start_us, item.duration_us, pixels_per_second, LABEL_WIDTH)
            .shrink2(egui::vec2(1.0, 2.0));
        if rect.width() <= 0.0 {
            continue;
        }
        let fill = match item.kind {
            AudioClipKind::Voiceover => PARTITION_VOICE_BODY(),
            AudioClipKind::Music => CLIP_AUDIO_BODY(),
            AudioClipKind::Effect => CLIP_AUDIO_BODY(),
        };
        painter.rect_filled(rect, egui::CornerRadius::same(3), fill);
        if rect.intersects(ui.clip_rect())
            && let Some(path) = &item.waveform_path
        {
            workspace
                .composition
                .request_waveform_preview(&item.asset_id, path, ctx);
        }
        if let Some(texture) = workspace.composition.waveform_texture(&item.asset_id) {
            let source_start = item.source_in_us.max(0) as f32
                / item.asset_duration_us.max(1) as f32;
            let source_end = (item.source_in_us.saturating_add(item.duration_us)).max(0) as f32
                / item.asset_duration_us.max(1) as f32;
            let uv = egui::Rect::from_min_max(
                egui::pos2(source_start.clamp(0.0, 1.0), 0.0),
                egui::pos2(source_end.clamp(source_start, 1.0), 1.0),
            );
            painter.image(
                texture.id(),
                rect,
                uv,
                egui::Color32::WHITE,
            );
        }
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.top() + 2.0),
            egui::Align2::LEFT_TOP,
            &item.asset_name,
            egui::FontId::proportional(TEXT_TINY),
            TEXT(),
        );
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(0.5, CLIP_AUDIO_HEAD()),
            egui::StrokeKind::Inside,
        );
    }
}

fn draw_overlay_clips(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    painter: &egui::Painter,
    row: egui::Rect,
    clips: &[OverlayClipItem],
    pixels_per_second: f32,
) {
    for item in clips {
        let rect = clip_rect_for_time(row, item.start_us, item.duration_us, pixels_per_second, LABEL_WIDTH)
            .shrink2(egui::vec2(1.0, 2.0));
        if rect.width() <= 0.0 {
            continue;
        }
        painter.rect_filled(rect, egui::CornerRadius::same(3), item.color);
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &item.label,
            egui::FontId::proportional(TEXT_TINY),
            TEXT(),
        );
        let response = ui.interact(
            rect,
            ui.id().with(("composition-overlay-clip", &item.clip_id)),
            egui::Sense::click(),
        );
        if response.clicked() {
            workspace.composition.select_clip(Some(item.clip_id.clone()));
            set_playhead(workspace, item.start_us);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_shared_playhead(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    timeline_state: &mut DesignTimelineUiState,
    painter: &egui::Painter,
    canvas_rect: egui::Rect,
    duration_us: i64,
    pixels_per_second: f32,
    has_overlays: bool,
) {
    let rows_bottom = canvas_rect.top()
        + RULER_HEIGHT
        + FRAME_LANE_HEIGHT
        + TEXT_LANE_HEIGHT
        + AUDIO_LANE_HEIGHT
        + if has_overlays { OVERLAY_LANE_HEIGHT } else { 0.0 };
    let ruler = egui::Rect::from_min_size(
        canvas_rect.min,
        egui::vec2(canvas_rect.width(), RULER_HEIGHT),
    );
    let scrub = ui.interact(
        egui::Rect::from_min_max(
            egui::pos2(ruler.left() + LABEL_WIDTH, ruler.top()),
            ruler.right_bottom(),
        ),
        ui.id().with("unified-composition-playhead-scrub"),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer_pos) = scrub.hover_pos() {
        let playhead_x = canvas_rect.left()
            + LABEL_WIDTH
            + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                * pixels_per_second as f64) as f32;
        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
        scrub.clone().on_hover_cursor(if scrub.dragged() {
            egui::CursorIcon::Grabbing
        } else if over_playhead {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::PointingHand
        });
    }
    if scrub.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if (scrub.clicked() || scrub.dragged())
        && let Some(pointer) = scrub.interact_pointer_pos()
    {
        let time_us = ((pointer.x - canvas_rect.left() - LABEL_WIDTH).max(0.0)
            / pixels_per_second.max(0.001)
            * 1_000_000.0) as i64;
        let playhead_us = time_us.clamp(0, duration_us.max(0));
        set_playhead(workspace, playhead_us);
        let revision_id = revision_at_time(
            workspace.composition.active.as_ref(),
            workspace.design.board.as_ref(),
            playhead_us,
        );
        if scrub.dragged() {
            timeline_state.scrub_preview_revision_id = revision_id.clone();
        }
        if let Some(revision_id) = revision_id
            .filter(|revision_id| revision_id != &workspace.design.selected_revision_id)
        {
            workspace.select_design_revision_from_timeline(&revision_id);
            ui.ctx().request_repaint();
        }
    }
    if scrub.drag_stopped() || scrub.clicked() {
        timeline_state.scrub_preview_revision_id = None;
    }

    let playhead_us = workspace.composition.playhead_us.clamp(0, duration_us.max(0));
    let x = canvas_rect.left()
        + LABEL_WIDTH
        + playhead_us as f32 / 1_000_000.0 * pixels_per_second;
    if x >= canvas_rect.left() + LABEL_WIDTH && x <= canvas_rect.right() {
        painter.line_segment(
            [egui::pos2(x, canvas_rect.top()), egui::pos2(x, rows_bottom)],
            egui::Stroke::new(1.5, ACCENT()),
        );
        let badge_width = 64.0;
        let badge = egui::Rect::from_min_size(
            egui::pos2((x - badge_width * 0.5).clamp(canvas_rect.left() + LABEL_WIDTH, canvas_rect.right() - badge_width), canvas_rect.top()),
            egui::vec2(badge_width, 15.0),
        );
        painter.rect_filled(badge, egui::CornerRadius::same(3), ACCENT());
        painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            format_timecode(playhead_us),
            egui::FontId::monospace(TEXT_TINY),
            ON_ACCENT(),
        );
    }
    if let Some(pointer_pos) = scrub.hover_pos() {
        let over_playhead = (pointer_pos.x - x).abs() <= 6.0;
        if !over_playhead {
            let time_seconds = (pointer_pos.x - canvas_rect.left() - LABEL_WIDTH).max(0.0)
                as f64
                / pixels_per_second.max(0.001) as f64;
            paint_ruler_scrub_indicator(
                ui,
                painter,
                ruler,
                canvas_rect,
                pointer_pos,
                time_seconds,
            );
        }
    }
}

fn revision_at_time(
    composition: Option<&Composition>,
    board: Option<&DesignBoard>,
    time_us: i64,
) -> Option<String> {
    let active = composition?;
    active
        .image_clips
        .iter()
        .find(|clip| {
            clip.track_id == "track-v1"
                && time_us >= clip.start_us
                && time_us < clip.start_us.saturating_add(clip.duration_us)
        })
        .and_then(|clip| clip.design_frame_id.as_deref())
        .and_then(|frame_id| find_frame(board, frame_id))
        .map(|frame| frame.current.revision_id.clone())
}

fn clip_rect_for_time(
    row: egui::Rect,
    start_us: i64,
    duration_us: i64,
    pixels_per_second: f32,
    label_width: f32,
) -> egui::Rect {
    let x = row.left() + label_width + start_us.max(0) as f32 / 1_000_000.0 * pixels_per_second;
    let width = duration_us.max(0) as f32 / 1_000_000.0 * pixels_per_second;
    egui::Rect::from_min_size(
        egui::pos2(x, row.top() + 1.0),
        egui::vec2(width.max(2.0), (row.height() - 2.0).max(0.0)),
    )
}

fn ruler_step(pixels_per_second: f32) -> f32 {
    [
        0.25_f32,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
        15.0,
        30.0,
        60.0,
        120.0,
        300.0,
        600.0,
        1_800.0,
        3_600.0,
        7_200.0,
    ]
        .into_iter()
        .find(|step| step * pixels_per_second >= 54.0)
        .unwrap_or(7_200.0)
}

fn format_short_time(seconds: f32) -> String {
    if seconds < 60.0 {
        format!("{seconds:.1}s")
    } else {
        let total_seconds = seconds.round() as u64;
        format!("{:02}:{:02}", total_seconds / 60, total_seconds % 60)
    }
}

fn format_timecode(time_us: i64) -> String {
    let milliseconds = time_us.max(0) / 1_000;
    let hours = milliseconds / 3_600_000;
    let minutes = milliseconds / 60_000 % 60;
    let seconds = milliseconds / 1_000 % 60;
    let millis = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

fn crop_uv(texture_size: [usize; 2], target_aspect: f32) -> egui::Rect {
    let source_width = texture_size[0].max(1) as f32;
    let source_height = texture_size[1].max(1) as f32;
    let source_aspect = source_width / source_height;
    let target_aspect = target_aspect.max(0.01);
    if source_aspect > target_aspect {
        let visible_width = target_aspect / source_aspect;
        let inset = (1.0 - visible_width) * 0.5;
        egui::Rect::from_min_max(egui::pos2(inset, 0.0), egui::pos2(1.0 - inset, 1.0))
    } else {
        let visible_height = source_aspect / target_aspect;
        let inset = (1.0 - visible_height) * 0.5;
        egui::Rect::from_min_max(egui::pos2(0.0, inset), egui::pos2(1.0, 1.0 - inset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        AudioAnchor, AudioAnchorKind, AudioClip, AudioTreatment, CompositionAsset,
        CompositionAssetKind,
    };

    fn audio_asset(asset_id: &str) -> CompositionAsset {
        CompositionAsset {
            asset_id: asset_id.into(),
            kind: CompositionAssetKind::Audio,
            name: format!("{asset_id}.wav"),
            path: format!("media/{asset_id}.wav"),
            sha256: "a".repeat(64),
            duration_us: 10_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    fn audio_clip(clip_id: &str, asset_id: &str, kind: AudioClipKind, start_us: i64) -> AudioClip {
        AudioClip {
            clip_id: clip_id.into(),
            asset_id: asset_id.into(),
            track_id: "track-1".into(),
            kind,
            start_us,
            source_in_us: 0,
            duration_us: 1_000_000,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        }
    }

    #[test]
    fn audio_projection_uses_effective_anchor_time_and_sorts_by_it() {
        let mut composition = Composition::blank("project-1", "Montage principal");
        composition.assets = vec![audio_asset("voice-asset"), audio_asset("music-asset")];
        composition.audio_clips = vec![
            audio_clip("voice-clip", "voice-asset", AudioClipKind::Voiceover, 0),
            audio_clip("music-clip", "music-asset", AudioClipKind::Music, 1_000_000),
        ];
        composition.text_audio.audio.push(AudioTreatment {
            clip_id: "voice-clip".into(),
            envelope: Vec::new(),
            anchor: Some(AudioAnchor {
                kind: AudioAnchorKind::Time,
                passage_id: None,
                token_id: None,
                event: None,
                time_us: Some(3_000_000),
                offset_us: 250_000,
            }),
            ducking: None,
            muted: false,
            solo: false,
            locked: false,
        });

        let timeline = timeline_items(&composition, None);
        assert_eq!(timeline.audio[0].asset_id, "music-asset");
        assert_eq!(timeline.audio[0].start_us, 1_000_000);
        assert_eq!(timeline.audio[1].asset_id, "voice-asset");
        assert_eq!(timeline.audio[1].start_us, 3_250_000);
    }
}

