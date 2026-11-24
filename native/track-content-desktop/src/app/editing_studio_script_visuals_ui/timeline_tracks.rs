use super::egui;
use super::super::app_state::{ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState};
use super::super::editing_studio_timeline_cursor::{
    TimelineClipHitTest, TimelineCursorContext, paint_clip_trim_feedback,
    TimelineHoverZone, paint_drag_delta_badge, paint_ruler_scrub_indicator, resolve_clip_cursor,
};
use super::{
    ACCENT, CLIP_AUDIO_BODY, CLIP_TEXT_BODY, PANEL_RAISED, ROW_SELECTED, SEPARATOR,
    ScriptVisualsUiState, STATUS_SUCCESS, STATUS_WARNING_BG, TEXT, TEXT_MUTED,
    TIMELINE_HIGHLIGHT_BG, TIMELINE_HIGHLIGHT_TEXT, WARNING,
};
use super::timeline;
use super::timeline_headers;
use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState, Workspace as StudioWorkspace,
};

const MIN_SCALE: f32 = 0.01;
const MAX_SCALE: f32 = 360.0;

pub(super) fn draw_timeline_tracks(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
) {
    let scale = state.timeline_pixels_per_second.clamp(MIN_SCALE, MAX_SCALE);
    state.timeline_pixels_per_second = scale;
    let composition_duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, crate::editing_studio::Composition::duration_us);
    let end_us = timeline::timeline_end_us(document)
        .max(composition_duration_us)
        .max(10_000_000);
    let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
    let content_width = (plot_width + 20.0).max(rect.width());
    let ruler_h = timeline_headers::ruler_height();
    let script_h = timeline_headers::row_script_height();
    let voice_h = timeline_headers::row_waveform_height();
    let visuals_h = timeline_headers::row_visuals_height();
    let height = ruler_h + script_h + voice_h + visuals_h + 8.0;

    let scroll_area_id = ui.make_persistent_id(egui::Id::new("script-visuals-new-timeline"));
    let mut scroll_area = egui::ScrollArea::horizontal()
        .id_salt("script-visuals-new-timeline")
        .auto_shrink([false, true]);
    if state.timeline_scroll_x > 0.0 {
        scroll_area = scroll_area.horizontal_scroll_offset(state.timeline_scroll_x);
    }
    scroll_area.show(ui, |ui| {
        ui.set_min_width(content_width);
        let (canvas, _) =
            ui.allocate_exact_size(egui::vec2(content_width, height), egui::Sense::hover());
        // Ruler
        draw_ruler(ui, canvas, scale, end_us, workspace, ctx);
        // Script track
        draw_script_track(ui, canvas, scale, document, state, workspace);
        // Waveform track
        draw_waveform_track(ui, canvas, scale, document, workspace);
        // Visuals track
        draw_visuals_track(ui, canvas, scale, document, state, workspace, ctx);
        // Playhead
        draw_playhead(ui, canvas, scale, workspace.composition.playhead_us);
        let ruler = egui::Rect::from_min_size(
            canvas.min,
            egui::vec2(canvas.width(), timeline_headers::ruler_height()),
        );
        if let Some(pointer_pos) = ctx
            .input(|input| input.pointer.hover_pos())
            .filter(|pointer_pos| ruler.contains(*pointer_pos))
        {
            let playhead_x = canvas.left()
                + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                    * scale as f64) as f32;
            if (pointer_pos.x - playhead_x).abs() > 6.0 {
                let time_seconds = (pointer_pos.x - canvas.left()).max(0.0) as f64 / scale as f64;
                paint_ruler_scrub_indicator(
                    ui,
                    &ui.painter(),
                    ruler,
                    canvas,
                    pointer_pos,
                    time_seconds,
                );
            }
        }

        // persist scroll
        let scroll_state = egui::containers::scroll_area::State::load(ctx, scroll_area_id);
        if let Some(s) = scroll_state {
            state.timeline_scroll_x = s.offset.x;
        }

        let released = ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary));
        if released {
            state.dragging_candidate_id = None;
            state.timeline_drag = None;
        }
    });
    let _ = rect;
}

fn draw_ruler(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scale: f32,
    end_us: i64,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let painter = ui.painter_at(rect);
    let plot_left = rect.left();
    let ruler_h = timeline_headers::ruler_height();
    let ruler = egui::Rect::from_min_max(
        egui::pos2(plot_left, rect.top()),
        egui::pos2(rect.right(), rect.top() + ruler_h),
    );
    let step: usize = if scale > 180.0 {
        1
    } else if scale > 90.0 {
        2
    } else if scale > 42.0 {
        4
    } else if scale > 20.0 {
        8
    } else if scale > 10.0 {
        15
    } else if scale > 5.0 {
        30
    } else if scale > 2.0 {
        60
    } else if scale > 1.0 {
        120
    } else if scale > 0.5 {
        300
    } else if scale > 0.1 {
        600
    } else {
        3_600
    };
    for second in (0..=end_us / 1_000_000).step_by(step) {
        let x = plot_left + second as f32 * scale;
        painter.line_segment(
            [egui::pos2(x, rect.top() + ruler_h - 5.0), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
        painter.text(
            egui::pos2(x + 3.0, rect.top() + 9.0),
            egui::Align2::LEFT_CENTER,
            super::format_time(second),
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
    }
    let response = ui.interact(ruler, egui::Id::new("script-visuals-timeline-ruler-playhead"), egui::Sense::click_and_drag());
    if let Some(pointer_pos) = response.hover_pos() {
        let playhead_x = plot_left
            + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                * scale as f64) as f32;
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

fn draw_script_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scale: f32,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + timeline_headers::ruler_height();
    let h = timeline_headers::row_script_height();
    let row = egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(rect.width(), h - 3.0));
    painter.rect_filled(row, 4.0, PANEL_RAISED());
    for (index, passage) in document.passages.iter().enumerate() {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else { continue; };
        let segment = time_rect(rect, scale, start, end, top + 3.0, h - 8.0);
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
            super::fit_timeline_label(&painter, &passage.text, segment.width() - 10.0, egui::FontId::proportional(10.0), if is_active { TIMELINE_HIGHLIGHT_TEXT() } else { TEXT() }),
            egui::FontId::proportional(10.0),
            if is_active { TIMELINE_HIGHLIGHT_TEXT() } else { TEXT() },
        );
        if let Some(cue) = passage.word_cues.iter().find(|cue| {
            cue.start_us.zip(cue.end_us).is_some_and(|(cs, ce)| {
                workspace.composition.playhead_us >= cs && workspace.composition.playhead_us < ce
            })
        }) {
            if let (Some(cs), Some(ce)) = (cue.start_us, cue.end_us) {
                let cue_rect = time_rect(rect, scale, cs, ce, segment.top(), segment.height());
                painter.rect_filled(cue_rect.shrink(1.0), 2.0, TIMELINE_HIGHLIGHT_BG());
                painter.rect_stroke(cue_rect, 2.0, egui::Stroke::new(1.0, WARNING()), egui::StrokeKind::Inside);
            }
        }
        let response = ui.interact(segment, egui::Id::new(("script-visuals-passage-block", &passage.passage_id)), egui::Sense::click())
            .on_hover_text(format!("{}\n{}", passage.text, format_time_range(start, end)));
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
    }
    if let Some(voice) = &document.voice_reference {
        let stripe = time_rect(rect, scale, voice.start_us, voice.end_us, top + h - 12.0, 6.0);
        painter.rect_filled(stripe, 2.0, STATUS_SUCCESS());
    }
}

fn draw_waveform_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scale: f32,
    document: &ScriptVisualDocument,
    workspace: &StudioWorkspace,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + timeline_headers::ruler_height() + timeline_headers::row_script_height();
    let h = timeline_headers::row_waveform_height();
    let row = egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(rect.width(), h - 3.0));
    painter.rect_filled(row, 4.0, PANEL_RAISED());
    // Synthetic waveform based on passages.
    let playhead = workspace.composition.playhead_us;
    for passage in &document.passages {
        if let (Some(start), Some(end)) = (passage.start_us, passage.end_us) {
            let seg = time_rect(rect, scale, start, end, top + 4.0, h - 8.0);
            let mut x = seg.left();
            while x < seg.right() {
                let amp = ((x * 0.37).sin().abs() * 0.6 + 0.2) * (h as f32 * 0.4);
                painter.line_segment(
                    [egui::pos2(x, seg.center().y - amp), egui::pos2(x, seg.center().y + amp)],
                    egui::Stroke::new(1.0, STATUS_SUCCESS()),
                );
                x += 3.0;
            }
        }
    }
    // silence line if no passages
    if document.passages.iter().all(|p| p.start_us.is_none()) {
        painter.line_segment(
            [egui::pos2(rect.left(), top + h / 2.0), egui::pos2(rect.right(), top + h / 2.0)],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }
    let _ = playhead;
}

fn draw_visuals_track(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scale: f32,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + timeline_headers::ruler_height() + timeline_headers::row_script_height() + timeline_headers::row_waveform_height();
    let h = timeline_headers::row_visuals_height();
    let row = egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(rect.width(), h - 3.0));
    painter.rect_filled(row, 4.0, PANEL_RAISED());

    // Drop slots for passages not covered.
    let active_placements: Vec<ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|p| p.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect();
    let passages = document.passages.clone();
    for passage in &passages {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else { continue; };
        if active_placements.iter().any(|pl| pl.passage_ids.contains(&passage.passage_id)) {
            continue;
        }
        let target = time_rect(rect, scale, start, end, top + 4.0, h - 12.0);
        timeline::hatch_rect(&painter, target, egui::Color32::from_rgb(122, 134, 151));
        painter.text(target.center(), egui::Align2::CENTER_CENTER, "À illustrer · déposer", egui::FontId::proportional(9.0), TEXT_MUTED());
        let response = ui.interact(target, egui::Id::new(("drop", &passage.passage_id)), egui::Sense::click());
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| target.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::add_candidate_to_passage(document, state, &cid, &passage.passage_id, start, end, workspace);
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
        let segment = time_rect(rect, scale, placement.start_us, placement.end_us, top + 4.0, h - 12.0);
        let selected = state.selected_placement_id.as_deref() == Some(placement.placement_id.as_str());
        let active = workspace.composition.playhead_us >= placement.start_us && workspace.composition.playhead_us < placement.end_us;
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
                && matches!(candidate.kind, crate::editing_studio::VisualCandidateKind::Image | crate::editing_studio::VisualCandidateKind::Video)
                && !candidate.media_path.is_empty()
            {
                state.gallery.queue_preview(key, candidate.kind, &state.project_id, state.external_revision_generation.wrapping_add(state.candidate_import_generation));
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            if let Some(texture) = texture {
                painter.image(texture.id(), segment.shrink(3.0), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            } else {
                painter.text(segment.center(), egui::Align2::CENTER_CENTER, &candidate.title, egui::FontId::proportional(9.0), if selected { super::ON_ACCENT() } else if active { TIMELINE_HIGHLIGHT_TEXT() } else { TEXT() });
            }
        }
        if placement.review_state == ScriptVisualPlacementReviewState::Proposed || placement.timing_needs_review {
            painter.rect_stroke(segment, 4.0, egui::Stroke::new(1.0, WARNING()), egui::StrokeKind::Inside);
        }
        // trim handles
        for x in [segment.left() + 4.0, segment.right() - 4.0] {
            painter.line_segment([egui::pos2(x, segment.top() + 8.0), egui::pos2(x, segment.bottom() - 8.0)], egui::Stroke::new(2.0, egui::Color32::WHITE));
        }
        let candidate_title = document.candidate(&placement.candidate_id).map_or("Visuel", |c| c.title.as_str());
        let response = ui.interact(segment, egui::Id::new(("placement", &placement.placement_id)), egui::Sense::click_and_drag())
            .on_hover_text(format!("{}\n{}", candidate_title, format_time_range(placement.start_us, placement.end_us)));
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
            if let Some(c) = document.candidate(&placement.candidate_id) { state.selected_candidate_id = Some(c.candidate_id.clone()); }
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
            state.selected_placement_id = Some(placement.placement_id.clone());
        }
        if response.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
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
            if let Some(drag) = state.timeline_drag.as_ref().filter(|d| d.placement_id == placement.placement_id).cloned() {
                if let Some(total) = response.total_drag_delta() {
                    let delta_us = (total.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                    timeline::apply_drag(document, state, &drag, delta_us, scale, workspace.composition.playhead_us);
                }
            }
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| segment.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::replace_placement_candidate(document, state, &placement.placement_id, &cid);
            }
        }
    }
}

fn draw_playhead(ui: &mut egui::Ui, rect: egui::Rect, scale: f32, playhead_us: i64) {
    let x = rect.left() + (playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    ui.painter().line_segment(
        [egui::pos2(x, rect.top() + 2.0), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(2.0, TIMELINE_HIGHLIGHT_BG()),
    );
    ui.painter().circle_filled(egui::pos2(x, rect.top() + 3.0), 5.0, TIMELINE_HIGHLIGHT_BG());
}

fn time_rect(rect: egui::Rect, scale: f32, start_us: i64, end_us: i64, top: f32, height: f32) -> egui::Rect {
    let left = rect.left() + (start_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let right = rect.left() + (end_us.max(start_us + 1) as f64 / 1_000_000.0 * scale as f64) as f32;
    egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right.max(left + 3.0), top + height))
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

// Expose helpers from timeline module.
// timeline module must provide these pub(super) functions.
// hatch_rect is in timeline; expose a wrapper.
// We'll call timeline::hatch_rect_pub via timeline module.
