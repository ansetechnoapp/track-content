use super::super::app_state::{ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState};
use super::super::editing_studio_theme::WORK_AREA_ACCENT;
use super::super::editing_studio_timeline_cursor::{
    TimelineClipHitTest, TimelineCursorContext, TimelineHoverZone, paint_clip_trim_feedback,
    paint_drag_delta_badge, paint_ruler_scrub_indicator, resolve_clip_cursor,
};
use super::egui;
use super::timeline;
use super::timeline_headers::{self, ScriptVisualsRowHeights};
use super::{
    ACCENT, CLIP_AUDIO_BODY, CLIP_TEXT_BODY, PANEL_RAISED, ROW_SELECTED, SEPARATOR,
    STATUS_SUCCESS, STATUS_WARNING_BG, ScriptVisualsUiState, TEXT, TEXT_MUTED,
    TIMELINE_HIGHLIGHT_BG, TIMELINE_HIGHLIGHT_TEXT, WARNING,
};
use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    Workspace as StudioWorkspace,
};

const MIN_SCALE: f32 = 0.01;
const MAX_SCALE: f32 = 360.0;

pub(super) fn draw_timeline_tracks(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
) {
    let mut scale = state.timeline_pixels_per_second.clamp(MIN_SCALE, MAX_SCALE);
    state.timeline_pixels_per_second = scale;
    let composition_duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, crate::editing_studio::Composition::duration_us);
    let end_us = timeline::timeline_end_us(document)
        .max(composition_duration_us)
        .max(10_000_000);

    // Gestes molette alignés sur Montage vidéo, Texte et Audio :
    // - Ctrl + molette / Maj + molette / pinch : zoom ancré sous le pointeur.
    // - Molette verticale simple : défilement horizontal (pas de scroll vertical).
    if ui.rect_contains_pointer(rect) {
        let (scroll, zoom_modifier, pointer, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl || input.modifiers.shift,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        let pinch_gesture = (zoom_delta - 1.0).abs() > f32::EPSILON;
        let pointer_zoom = scroll != egui::Vec2::ZERO && zoom_modifier;
        if pointer_zoom || pinch_gesture {
            let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                scroll.y
            } else {
                scroll.x
            };
            let factor = if pinch_gesture {
                zoom_delta
            } else {
                (scroll_amount * 0.01).exp()
            };
            let pointer_x = pointer.map_or(rect.left(), |pos| pos.x.clamp(rect.left(), rect.right()));
            let pointer_offset_x = (pointer_x - rect.left()).max(0.0);
            let old_scale = scale;
            let anchor_seconds =
                (state.timeline_last_scroll_x + pointer_offset_x) as f64 / old_scale as f64;
            let next_scale = (old_scale * factor).clamp(MIN_SCALE, MAX_SCALE);
            if (next_scale - old_scale).abs() > f32::EPSILON {
                scale = next_scale;
                state.timeline_pixels_per_second = next_scale;
                state.timeline_scroll_offset_override = Some(
                    (anchor_seconds * next_scale as f64 - pointer_offset_x as f64).max(0.0) as f32,
                );
            }
            ctx.input_mut(|input| {
                input.smooth_scroll_delta = egui::Vec2::ZERO;
                input.raw_scroll_delta = egui::Vec2::ZERO;
            });
            ctx.request_repaint();
        } else if scroll.y.abs() > scroll.x.abs() && scroll.y.abs() > f32::EPSILON {
            let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
            let content_width = (plot_width + 20.0).max(rect.width());
            let max_scroll = (content_width - rect.width()).max(0.0);
            if max_scroll > 0.0 {
                let next_scroll = (state.timeline_last_scroll_x - scroll.y).clamp(0.0, max_scroll);
                state.timeline_scroll_offset_override = Some(next_scroll);
                ctx.input_mut(|input| {
                    input.smooth_scroll_delta.y = 0.0;
                    input.raw_scroll_delta.y = 0.0;
                });
                ctx.request_repaint();
            }
        }
    }

    let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
    let content_width = (plot_width + 20.0).max(rect.width());
    let ruler_h = timeline_headers::ruler_height();
    let height = ruler_h + row_heights.total();

    let mut scroll_area = egui::ScrollArea::horizontal()
        .id_salt("script-visuals-new-timeline")
        .min_scrolled_width(0.0)
        .auto_shrink([false, false]);
    if let Some(offset) = state.timeline_scroll_offset_override.take() {
        scroll_area = scroll_area.horizontal_scroll_offset(offset.max(0.0));
    }
    let scroll_output = scroll_area.show_viewport(ui, |ui, viewport| {
        ui.set_min_width(content_width);
        let (canvas, canvas_resp) =
            ui.allocate_exact_size(egui::vec2(content_width, height), egui::Sense::click());
        let visible_start_sec = (viewport.min.x.max(0.0) as f64) / scale as f64;
        let visible_end_sec = (viewport.max.x.max(viewport.min.x) as f64) / scale as f64;
        let visible_ruler = egui::Rect::from_min_max(
            egui::pos2(rect.left(), canvas.top()),
            egui::pos2(rect.right(), canvas.top() + ruler_h),
        );

        // Ruler + marqueurs
        draw_ruler(
            ui,
            canvas,
            visible_ruler,
            scale,
            end_us,
            visible_start_sec,
            visible_end_sec,
            workspace,
            ctx,
        );
        // Script track
        draw_script_track(ui, canvas, row_heights, scale, document, state, workspace);
        // Waveform track
        draw_waveform_track(ui, canvas, row_heights, scale, document, workspace);
        // Visuals track
        draw_visuals_track(
            ui,
            canvas,
            row_heights,
            scale,
            document,
            state,
            workspace,
            ctx,
        );
        // Lignes verticales des marqueurs sur les pistes
        draw_marker_guides(
            ui,
            canvas,
            rect,
            scale,
            visible_start_sec,
            visible_end_sec,
            workspace,
        );
        // Playhead
        draw_playhead(ui, canvas, visible_ruler, scale, workspace.composition.playhead_us);

        // Clic dans le fond des pistes : déplace la tête de lecture (comme Montage vidéo).
        if canvas_resp.clicked()
            && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
            && pointer.y >= canvas.top() + ruler_h
        {
            timeline::seek_playhead(
                workspace,
                pointer_to_time_us(pointer.x, canvas.left(), scale, end_us),
            );
        }

        if let Some(pointer_pos) = ctx
            .input(|input| input.pointer.hover_pos())
            .filter(|pointer_pos| visible_ruler.contains(*pointer_pos))
        {
            let playhead_x = canvas.left()
                + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                    * scale as f64) as f32;
            if (pointer_pos.x - playhead_x).abs() > 6.0 {
                let time_seconds = (pointer_pos.x - canvas.left()).max(0.0) as f64 / scale as f64;
                paint_ruler_scrub_indicator(
                    ui,
                    &ui.painter(),
                    visible_ruler,
                    canvas,
                    pointer_pos,
                    time_seconds,
                );
            }
        }

        let released =
            ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary));
        if released {
            state.dragging_candidate_id = None;
            state.timeline_drag = None;
            state.timeline_drag_snapshot_pushed = false;
        }
    });
    state.timeline_last_scroll_x = scroll_output.state.offset.x.max(0.0);
}

#[allow(clippy::too_many_arguments)]
fn draw_ruler(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    visible_ruler: egui::Rect,
    scale: f32,
    end_us: i64,
    visible_start_sec: f64,
    visible_end_sec: f64,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let plot_left = canvas.left();
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    super::super::editing_studio_timeline_chassis::paint_unified_ruler_ticks(
        ui,
        ctx,
        visible_ruler,
        Some(canvas.bottom()),
        plot_left,
        scale as f64,
        visible_start_sec,
        visible_end_sec,
        fps,
    );
    if let Some(composition) = workspace.composition.active.as_ref() {
        let painter = ui.painter_at(visible_ruler);
        for marker in &composition.timeline_markers {
            let marker_seconds = marker.time_us.max(0) as f64 / 1_000_000.0;
            if marker_seconds < visible_start_sec - 1.0 || marker_seconds > visible_end_sec + 1.0 {
                continue;
            }
            let x = plot_left + (marker_seconds * scale as f64) as f32;
            if x < visible_ruler.left() - 6.0 || x > visible_ruler.right() + 6.0 {
                continue;
            }
            let color = if marker.label.starts_with("Révision") {
                WORK_AREA_ACCENT()
            } else {
                ACCENT()
            };
            let top = visible_ruler.bottom() - 10.0;
            let bottom = visible_ruler.bottom() - 1.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 4.0, top),
                    egui::pos2(x + 4.0, top),
                    egui::pos2(x + 4.0, bottom - 3.0),
                    egui::pos2(x, bottom),
                    egui::pos2(x - 4.0, bottom - 3.0),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
    let response = ui.interact(
        visible_ruler,
        egui::Id::new("script-visuals-timeline-ruler-playhead"),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer_pos) = response.hover_pos() {
        let playhead_x = plot_left
            + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
        response.clone().on_hover_cursor(if response.dragged() {
            egui::CursorIcon::Grabbing
        } else if over_playhead {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::PointingHand
        });
    }
    if response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if (response.clicked() || response.dragged())
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        timeline::seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, plot_left, scale, end_us),
        );
    }
}

fn draw_marker_guides(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    viewport_rect: egui::Rect,
    scale: f32,
    visible_start_sec: f64,
    visible_end_sec: f64,
    workspace: &StudioWorkspace,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    if composition.timeline_markers.is_empty() {
        return;
    }
    let ruler_h = timeline_headers::ruler_height();
    let tracks_rect = egui::Rect::from_min_max(
        egui::pos2(viewport_rect.left(), canvas.top() + ruler_h),
        egui::pos2(viewport_rect.right(), canvas.bottom()),
    );
    let painter = ui.painter_at(tracks_rect);
    for marker in &composition.timeline_markers {
        let marker_seconds = marker.time_us.max(0) as f64 / 1_000_000.0;
        if marker_seconds < visible_start_sec - 1.0 || marker_seconds > visible_end_sec + 1.0 {
            continue;
        }
        let x = canvas.left() + (marker_seconds * scale as f64) as f32;
        if x < tracks_rect.left() - 2.0 || x > tracks_rect.right() + 2.0 {
            continue;
        }
        let color = if marker.label.starts_with("Révision") {
            WORK_AREA_ACCENT()
        } else {
            ACCENT()
        };
        painter.line_segment(
            [
                egui::pos2(x, tracks_rect.top()),
                egui::pos2(x, tracks_rect.bottom()),
            ],
            egui::Stroke::new(1.0, color.gamma_multiply(0.45)),
        );
    }
}

fn draw_script_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    scale: f32,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + timeline_headers::ruler_height();
    let h = row_heights.script;
    let row = egui::Rect::from_min_size(
        egui::pos2(rect.left(), top),
        egui::vec2(rect.width(), (h - 3.0).max(8.0)),
    );
    painter.rect_filled(row, 4.0, PANEL_RAISED());
    for (index, passage) in document.passages.iter().enumerate() {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        let segment = time_rect(rect, scale, start, end, top + 3.0, (h - 8.0).max(10.0));
        let playhead_us = workspace.composition.playhead_us;
        let is_active = playhead_us >= start && playhead_us < end;
        let color = if state.selected_passage_id.as_deref() == Some(passage.passage_id.as_str()) {
            ROW_SELECTED()
        } else if is_active {
            STATUS_WARNING_BG()
        } else if index % 2 == 0 {
            CLIP_AUDIO_BODY()
        } else {
            CLIP_TEXT_BODY()
        };
        painter.rect_filled(segment, 4.0, color);
        painter.text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            super::fit_timeline_label(
                &painter,
                &passage.text,
                segment.width() - 10.0,
                egui::FontId::proportional(10.0),
                if is_active {
                    TIMELINE_HIGHLIGHT_TEXT()
                } else {
                    TEXT()
                },
            ),
            egui::FontId::proportional(10.0),
            if is_active {
                TIMELINE_HIGHLIGHT_TEXT()
            } else {
                TEXT()
            },
        );
        if let Some(cue) = passage.word_cues.iter().find(|cue| {
            cue.start_us.zip(cue.end_us).is_some_and(|(cs, ce)| {
                workspace.composition.playhead_us >= cs && workspace.composition.playhead_us < ce
            })
        }) {
            if let (Some(cs), Some(ce)) = (cue.start_us, cue.end_us) {
                let cue_rect = time_rect(rect, scale, cs, ce, segment.top(), segment.height());
                painter.rect_filled(cue_rect.shrink(1.0), 2.0, TIMELINE_HIGHLIGHT_BG());
                painter.rect_stroke(
                    cue_rect,
                    2.0,
                    egui::Stroke::new(1.0, WARNING()),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let response = ui
            .interact(
                segment,
                egui::Id::new(("script-visuals-passage-block", &passage.passage_id)),
                egui::Sense::click(),
            )
            .on_hover_text(format!("{}\n{}", passage.text, format_time_range(start, end)));
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
    }
    if let Some(voice) = &document.voice_reference {
        let stripe = time_rect(rect, scale, voice.start_us, voice.end_us, top + h - 9.0, 4.0);
        painter.rect_filled(stripe, 2.0, STATUS_SUCCESS().gamma_multiply(0.75));
    }
}

fn draw_waveform_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    scale: f32,
    document: &ScriptVisualDocument,
    workspace: &StudioWorkspace,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + timeline_headers::ruler_height() + row_heights.script;
    let h = row_heights.waveform;
    let row = egui::Rect::from_min_size(
        egui::pos2(rect.left(), top),
        egui::vec2(rect.width(), (h - 3.0).max(8.0)),
    );
    painter.rect_filled(row, 4.0, PANEL_RAISED());
    let _playhead = workspace.composition.playhead_us;
    if let Some(voice) = &document.voice_reference {
        let voice_rect = time_rect(rect, scale, voice.start_us, voice.end_us, top + 4.0, (h - 10.0).max(8.0));
        painter.rect_filled(
            voice_rect,
            3.0,
            CLIP_AUDIO_BODY().gamma_multiply(0.55),
        );
        painter.rect_stroke(
            voice_rect,
            3.0,
            egui::Stroke::new(1.0, WARNING().gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
    }
    // Synthetic waveform based on timed passages.
    for passage in &document.passages {
        if let (Some(start), Some(end)) = (passage.start_us, passage.end_us) {
            let seg = time_rect(rect, scale, start, end, top + 4.0, (h - 8.0).max(8.0));
            let mut x = seg.left();
            while x < seg.right() {
                let amp = ((x * 0.37).sin().abs() * 0.6 + 0.2) * (h * 0.35);
                painter.line_segment(
                    [
                        egui::pos2(x, seg.center().y - amp),
                        egui::pos2(x, seg.center().y + amp),
                    ],
                    egui::Stroke::new(1.0, STATUS_SUCCESS()),
                );
                x += 3.0;
            }
        }
    }
    // Silence baseline when neither timed passages nor voice reference exist.
    if document.voice_reference.is_none() && document.passages.iter().all(|p| p.start_us.is_none())
    {
        painter.line_segment(
            [
                egui::pos2(rect.left(), top + h / 2.0),
                egui::pos2(rect.right(), top + h / 2.0),
            ],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_visuals_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    scale: f32,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let painter = ui.painter_at(rect);
    let top =
        rect.top() + timeline_headers::ruler_height() + row_heights.script + row_heights.waveform;
    let h = row_heights.visuals;
    let row = egui::Rect::from_min_size(
        egui::pos2(rect.left(), top),
        egui::vec2(rect.width(), (h - 3.0).max(12.0)),
    );
    painter.rect_filled(row, 4.0, PANEL_RAISED());

    // Drop slots for passages not covered.
    let active_placements: Vec<ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|p| p.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect();
    let passages = document.passages.clone();
    let clip_h = (h - 12.0).max(16.0);
    for passage in &passages {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        if active_placements
            .iter()
            .any(|pl| pl.passage_ids.contains(&passage.passage_id))
        {
            continue;
        }
        let target = time_rect(rect, scale, start, end, top + 4.0, clip_h);
        timeline::hatch_rect(&painter, target, egui::Color32::from_rgb(122, 134, 151));
        painter.text(
            target.center(),
            egui::Align2::CENTER_CENTER,
            "À illustrer · déposer",
            egui::FontId::proportional(9.0),
            TEXT_MUTED(),
        );
        let response = ui.interact(
            target,
            egui::Id::new(("drop", &passage.passage_id)),
            egui::Sense::click(),
        );
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| target.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::add_candidate_to_passage(
                    document,
                    state,
                    &cid,
                    &passage.passage_id,
                    start,
                    end,
                    workspace,
                );
            }
        }
    }

    // Placements.
    let placements: Vec<ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|p| p.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect();
    for placement in placements {
        let segment = time_rect(rect, scale, placement.start_us, placement.end_us, top + 4.0, clip_h);
        let selected =
            state.selected_placement_id.as_deref() == Some(placement.placement_id.as_str());
        let active = workspace.composition.playhead_us >= placement.start_us
            && workspace.composition.playhead_us < placement.end_us;
        let color = if selected {
            ACCENT()
        } else if active {
            STATUS_WARNING_BG()
        } else {
            CLIP_AUDIO_BODY()
        };
        painter.rect_filled(segment, 4.0, color);
        if let Some(candidate) = document.candidate(&placement.candidate_id) {
            let key = super::gallery::preview_key(candidate);
            let texture = state.gallery.thumbnail(&key);
            if texture.is_none()
                && matches!(
                    candidate.kind,
                    crate::editing_studio::VisualCandidateKind::Image
                        | crate::editing_studio::VisualCandidateKind::Video
                )
                && !candidate.media_path.is_empty()
            {
                state.gallery.queue_preview(
                    key,
                    candidate.kind,
                    &state.project_id,
                    state
                        .external_revision_generation
                        .wrapping_add(state.candidate_import_generation),
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            if let Some(texture) = texture {
                painter.image(
                    texture.id(),
                    segment.shrink(3.0),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(
                    segment.center(),
                    egui::Align2::CENTER_CENTER,
                    &candidate.title,
                    egui::FontId::proportional(9.0),
                    if selected {
                        super::ON_ACCENT()
                    } else if active {
                        TIMELINE_HIGHLIGHT_TEXT()
                    } else {
                        TEXT()
                    },
                );
            }
        }
        if placement.review_state == ScriptVisualPlacementReviewState::Proposed
            || placement.timing_needs_review
        {
            painter.rect_stroke(
                segment,
                4.0,
                egui::Stroke::new(1.0, WARNING()),
                egui::StrokeKind::Inside,
            );
        }
        // trim handles
        for x in [segment.left() + 4.0, segment.right() - 4.0] {
            painter.line_segment(
                [
                    egui::pos2(x, segment.top() + 8.0),
                    egui::pos2(x, segment.bottom() - 8.0),
                ],
                egui::Stroke::new(2.0, egui::Color32::WHITE),
            );
        }
        let candidate_title = document
            .candidate(&placement.candidate_id)
            .map_or("Visuel", |c| c.title.as_str());
        let response = ui
            .interact(
                segment,
                egui::Id::new(("placement", &placement.placement_id)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text(format!(
                "{}\n{}",
                candidate_title,
                format_time_range(placement.start_us, placement.end_us)
            ));
        let (cursor, hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect: segment,
            pointer_pos: response.hover_pos(),
            handle_max_width: 10.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: false,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        response.clone().on_hover_cursor(cursor);
        if response.hovered() {
            paint_clip_trim_feedback(&painter, segment, hover_zone, ACCENT());
        }
        if response.clicked() {
            state.selected_placement_id = Some(placement.placement_id.clone());
            if let Some(c) = document.candidate(&placement.candidate_id) {
                state.selected_candidate_id = Some(c.candidate_id.clone());
            }
            timeline::seek_playhead(workspace, placement.start_us);
        }
        if response.drag_started() {
            let press_origin = ctx
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
                clip_rect: segment,
                pointer_pos: press_origin,
                handle_max_width: 10.0,
                can_trim_start: true,
                can_trim_end: true,
                is_locked: false,
                is_read_only: false,
                context: TimelineCursorContext::Normal,
            });
            let mode = match zone {
                TimelineHoverZone::TrimStart => ScriptVisualTimelineDragMode::TrimStart,
                TimelineHoverZone::TrimEnd => ScriptVisualTimelineDragMode::TrimEnd,
                _ => ScriptVisualTimelineDragMode::Move,
            };
            state.timeline_drag = Some(ScriptVisualTimelineDragState {
                placement_id: placement.placement_id.clone(),
                original_start_us: placement.start_us,
                original_end_us: placement.end_us,
                original_source_in_us: placement.source_in_us,
                mode,
            });
            state.timeline_drag_snapshot_pushed = false;
            state.selected_placement_id = Some(placement.placement_id.clone());
        }
        if response.dragged() {
            if let Some(drag) = state
                .timeline_drag
                .as_ref()
                .filter(|d| d.placement_id == placement.placement_id)
                .cloned()
            {
                ctx.set_cursor_icon(match drag.mode {
                    ScriptVisualTimelineDragMode::Move => egui::CursorIcon::Grabbing,
                    ScriptVisualTimelineDragMode::TrimStart
                    | ScriptVisualTimelineDragMode::TrimEnd => egui::CursorIcon::ResizeHorizontal,
                });
                if let (Some(pointer_pos), Some(delta)) = (
                    response.interact_pointer_pos(),
                    response.total_drag_delta(),
                ) {
                    paint_drag_delta_badge(
                        &ui.painter(),
                        pointer_pos,
                        delta.x as f64 / scale.max(0.01) as f64,
                        false,
                    );
                }
                if let Some(total) = response.total_drag_delta() {
                    let delta_us = (total.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                    timeline::apply_drag(
                        document,
                        state,
                        &drag,
                        delta_us,
                        scale,
                        workspace.composition.playhead_us,
                    );
                }
            }
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| segment.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::replace_placement_candidate(
                    document,
                    state,
                    &placement.placement_id,
                    &cid,
                );
            }
        }
    }
}

fn draw_playhead(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    visible_ruler: egui::Rect,
    scale: f32,
    playhead_us: i64,
) {
    let x = canvas.left() + (playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let visible_canvas = egui::Rect::from_min_max(
        egui::pos2(visible_ruler.left(), canvas.top()),
        egui::pos2(visible_ruler.right(), canvas.bottom()),
    );
    super::super::editing_studio_timeline_chassis::paint_unified_playhead(
        &ui.painter_at(visible_canvas),
        visible_ruler,
        canvas.bottom(),
        x,
    );
}

fn time_rect(
    rect: egui::Rect,
    scale: f32,
    start_us: i64,
    end_us: i64,
    top: f32,
    height: f32,
) -> egui::Rect {
    let left = rect.left() + (start_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let right = rect.left() + (end_us.max(start_us + 1) as f64 / 1_000_000.0 * scale as f64) as f32;
    egui::Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(right.max(left + 3.0), top + height),
    )
}

fn format_time_range(start_us: i64, end_us: i64) -> String {
    format!(
        "Début {} · Fin {} · Durée {}",
        format_timecode_us(start_us),
        format_timecode_us(end_us),
        format_timecode_us(end_us.saturating_sub(start_us).max(0))
    )
}

fn format_timecode_us(time_us: i64) -> String {
    let time_us = time_us.max(0);
    let milliseconds = (time_us % 1_000_000) / 1_000;
    format!("{}.{milliseconds:03}", super::format_time(time_us / 1_000_000))
}

fn pointer_to_time_us(x: f32, plot_left: f32, scale: f32, end_us: i64) -> i64 {
    (((x - plot_left).max(0.0) as f64 / scale.max(MIN_SCALE) as f64) * 1_000_000.0)
        .round()
        .clamp(0.0, end_us.max(0) as f64) as i64
}
