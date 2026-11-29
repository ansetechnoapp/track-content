use super::egui;
use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    VisualTimingBasis, Workspace as StudioWorkspace, snap_script_visual_time_to_frame,
};

use super::super::app_state::{
    EditingStudioUiState, ScriptPassageTimelineDragState, ScriptVisualTimelineDragMode,
    ScriptVisualTimelineDragState,
};
use super::super::editing_studio_theme::{
    UNIFIED_HEADER_COMPACT_BREAKPOINT, unified_header_width,
};
use super::super::editing_studio_timeline_chassis::draw_panel_shell;
use super::{ACCENT, PANEL_RAISED, SEPARATOR, ScriptVisualsUiState, TEXT_DISABLED};

#[cfg(test)]
const LABEL_WIDTH: f32 = 104.0;
const SNAP_DISTANCE_PX: f32 = 8.0;
const MIN_DURATION_US: i64 = 1;
pub(super) const MIN_TIMELINE_PIXELS_PER_SECOND: f32 = 0.01;
#[cfg(test)]
pub(super) const MAX_TIMELINE_PIXELS_PER_SECOND: f32 = 360.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    editor_ui: &mut EditingStudioUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
    max_timeline_height: f32,
    project_title: &str,
) -> Option<egui::Rect> {
    let timeline_width = super::super::editing_studio_editor_ui::studio_content_width(ui, ctx);
    // Splitter horizontal.
    let (splitter_rect, splitter_resp) = ui.allocate_exact_size(
        egui::vec2(timeline_width, 8.0),
        egui::Sense::click_and_drag(),
    );
    splitter_resp
        .clone()
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Faire glisser pour redimensionner la timeline");
    if splitter_resp.dragged() {
        let delta = splitter_resp.drag_delta().y;
        let max_h = max_timeline_height.max(190.0);
        state.timeline_height = (state.timeline_height - delta).clamp(190.0, max_h);
        ctx.request_repaint();
    }
    let y = splitter_rect.center().y;
    ui.painter().line_segment(
        [
            egui::pos2(splitter_rect.left(), y),
            egui::pos2(splitter_rect.right(), y),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let grip = if splitter_resp.dragged() || splitter_resp.hovered() {
        ACCENT()
    } else {
        TEXT_DISABLED()
    };
    ui.painter().rect_filled(
        egui::Rect::from_center_size(splitter_rect.center(), egui::vec2(48.0, 3.0)),
        egui::CornerRadius::same(2),
        grip,
    );

    let timeline_resp = ui.allocate_rect(
        egui::Rect::from_min_size(
            ui.cursor().min,
            egui::vec2(timeline_width, state.timeline_height),
        ),
        egui::Sense::hover(),
    );
    let timeline_rect = timeline_resp.rect;
    let compact = timeline_rect.width() < UNIFIED_HEADER_COMPACT_BREAKPOINT;
    let content_rect = draw_panel_shell(ui, ctx, workspace, timeline_rect, compact, true);
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("script-visuals-unified-timeline-shell")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));

    let headers_w =
        unified_header_width(content_rect.width()).min((content_rect.width() * 0.45).max(0.0));
    let canvas_w = (content_rect.width() - headers_w).max(200.0);
    let end_us = timeline_end_us(document)
        .max(
            workspace
                .composition
                .active
                .as_ref()
                .map_or(0, crate::editing_studio::Composition::duration_us),
        )
        .max(10_000_000);
    super::timeline_toolbar::draw_timeline_toolbar(
        &mut panel_ui,
        ctx,
        state,
        document,
        workspace,
        end_us,
        canvas_w,
    );
    panel_ui.add_space(4.0);

    let body_size = panel_ui.available_size();
    let (body_rect, _) = panel_ui.allocate_exact_size(body_size, egui::Sense::hover());
    let headers_rect =
        egui::Rect::from_min_size(body_rect.min, egui::vec2(headers_w, body_rect.height()));
    let canvas_rect = egui::Rect::from_min_size(
        egui::pos2(headers_rect.right(), body_rect.top()),
        egui::vec2((body_rect.width() - headers_w).max(200.0), body_rect.height()),
    );

    let scale = state
        .timeline_pixels_per_second
        .clamp(MIN_TIMELINE_PIXELS_PER_SECOND, 360.0);
    let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
    let content_width = (plot_width + 20.0).max(canvas_rect.width());
    let scrollbar_reserve = if content_width > canvas_rect.width() + 1.0 {
        panel_ui.spacing().scroll.allocated_width().max(12.0)
    } else {
        0.0
    };
    let available_rows_height = (body_rect.height()
        - super::timeline_headers::ruler_height()
        - scrollbar_reserve)
        .max(0.0);
    let expanded = super::timeline_headers::is_preparation_expanded(state, document);
    let row_heights =
        super::timeline_headers::ScriptVisualsRowHeights::fit_with_expanded(available_rows_height, expanded);

    let mut headers_ui = panel_ui.new_child(
        egui::UiBuilder::new()
            .id_salt("script-visuals-unified-headers")
            .max_rect(headers_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    headers_ui.set_clip_rect(panel_ui.clip_rect().intersect(headers_rect));
    super::timeline_headers::draw_track_headers(
        &mut headers_ui,
        ctx,
        headers_rect,
        row_heights,
        state,
        document,
        workspace,
        available_rows_height,
    );

    let mut canvas_ui = panel_ui.new_child(
        egui::UiBuilder::new()
            .id_salt("script-visuals-unified-canvas")
            .max_rect(canvas_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    canvas_ui.set_clip_rect(panel_ui.clip_rect().intersect(canvas_rect));
    super::timeline_tracks::draw_timeline_tracks(
        &mut canvas_ui,
        ctx,
        canvas_rect,
        row_heights,
        state,
        editor_ui,
        document,
        workspace,
        available_rows_height,
        project_title,
    );
    super::super::editing_studio_composition_ui::track_controls::rename_dialog(
        ctx,
        &mut workspace.composition,
        false,
    );

    None
}

pub(super) fn apply_drag(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    drag: &ScriptVisualTimelineDragState,
    delta_us: i64,
    scale: f32,
    playhead_us: i64,
) {
    let Some(index) = document
        .placements
        .iter()
        .position(|placement| placement.placement_id == drag.placement_id)
    else {
        return;
    };
    let placement = document.placements[index].clone();
    let candidate = document.candidate(&placement.candidate_id).cloned();
    let (fps_num, fps_den) = timeline_fps(state);
    let frame_us = ((1_000_000_i64 * fps_den as i64 + fps_num as i64 - 1) / fps_num.max(1) as i64)
        .max(MIN_DURATION_US);
    let (passage_start, passage_end) = placement_bounds(document, &placement);
    let source_end = candidate.as_ref().and_then(|candidate| {
        (candidate.kind == crate::editing_studio::VisualCandidateKind::Video)
            .then_some(candidate.media_duration_us)
    });
    let max_duration = source_end
        .map(|duration| duration.saturating_sub(drag.original_source_in_us))
        .unwrap_or(i64::MAX);
    let targets = if state.timeline_snapping {
        snap_targets(document, &placement, playhead_us)
    } else {
        Vec::new()
    };
    let mut start = drag.original_start_us;
    let mut end = drag.original_end_us;
    let mut source_in = drag.original_source_in_us;
    match drag.mode {
        ScriptVisualTimelineDragMode::Move => {
            let proposed_start = drag.original_start_us.saturating_add(delta_us);
            let proposed_end = drag.original_end_us.saturating_add(delta_us);
            let (start_adjusted, start_snapped) =
                snap_near_targets_with_hit(proposed_start, &targets, scale, fps_num, fps_den);
            let (end_adjusted, end_snapped) =
                snap_near_targets_with_hit(proposed_end, &targets, scale, fps_num, fps_den);
            let from_start = start_adjusted.saturating_sub(drag.original_start_us);
            let from_end = end_adjusted.saturating_sub(drag.original_end_us);
            let shift = match (start_snapped, end_snapped) {
                (true, false) => from_start,
                (false, true) => from_end,
                _ => {
                    if from_start.abs_diff(delta_us) <= from_end.abs_diff(delta_us) {
                        from_start
                    } else {
                        from_end
                    }
                }
            };
            let duration = drag.original_end_us.saturating_sub(drag.original_start_us);
            start = drag
                .original_start_us
                .saturating_add(shift)
                .max(passage_start);
            end = start.saturating_add(duration);
            if end > passage_end {
                end = passage_end;
                start = end.saturating_sub(duration).max(passage_start);
            }
        }
        ScriptVisualTimelineDragMode::TrimStart => {
            let proposed = drag.original_start_us.saturating_add(delta_us);
            start = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .clamp(passage_start, drag.original_end_us.saturating_sub(frame_us));
            source_in = drag
                .original_source_in_us
                .saturating_add(start.saturating_sub(drag.original_start_us));
            if source_in < 0 {
                start = start.saturating_sub(source_in).max(passage_start);
                source_in = 0;
            }
        }
        ScriptVisualTimelineDragMode::TrimEnd => {
            let proposed = drag.original_end_us.saturating_add(delta_us);
            end = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .clamp(drag.original_start_us.saturating_add(frame_us), passage_end);
        }
    }
    if end.saturating_sub(start) > max_duration {
        match drag.mode {
            ScriptVisualTimelineDragMode::Move => {
                end = start.saturating_add(max_duration);
            }
            ScriptVisualTimelineDragMode::TrimStart => {
                start = end.saturating_sub(max_duration).max(passage_start);
                source_in = drag
                    .original_source_in_us
                    .saturating_add(start.saturating_sub(drag.original_start_us));
            }
            ScriptVisualTimelineDragMode::TrimEnd => {
                end = start.saturating_add(max_duration);
            }
        }
    }
    if end <= start {
        return;
    }
    let updated = &document.placements[index];
    if updated.start_us != start || updated.end_us != end || updated.source_in_us != source_in {
        if !state.timeline_drag_snapshot_pushed {
            super::push_undo_snapshot(state, document);
            state.timeline_drag_snapshot_pushed = true;
        }
        let updated = &mut document.placements[index];
        updated.start_us = start;
        updated.end_us = end;
        updated.source_in_us = source_in.max(0);
        updated.timing_basis = VisualTimingBasis::Manual;
        updated.timing_needs_review = false;
        super::mark_dirty(state);
    }
}

pub(super) fn apply_passage_drag(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    drag: &ScriptPassageTimelineDragState,
    delta_us: i64,
    scale: f32,
    playhead_us: i64,
) {
    let Some(index) = document
        .passages
        .iter()
        .position(|passage| passage.passage_id == drag.passage_id)
    else {
        return;
    };
    let (fps_num, fps_den) = timeline_fps(state);
    let frame_us = ((1_000_000_i64 * fps_den as i64 + fps_num as i64 - 1) / fps_num.max(1) as i64)
        .max(MIN_DURATION_US);
    let targets = if state.timeline_snapping {
        let mut t = vec![0, playhead_us.max(0)];
        for other in &document.passages {
            if other.passage_id != drag.passage_id
                && let (Some(s), Some(e)) = (other.start_us, other.end_us)
            {
                t.push(s);
                t.push(e);
            }
        }
        t.sort_unstable();
        t.dedup();
        t
    } else {
        Vec::new()
    };

    let mut start = drag.original_start_us;
    let mut end = drag.original_end_us;
    match drag.mode {
        ScriptVisualTimelineDragMode::Move => {
            let duration = (drag.original_end_us - drag.original_start_us).max(frame_us);
            let proposed_start = drag.original_start_us.saturating_add(delta_us);
            let proposed_end = drag.original_end_us.saturating_add(delta_us);
            let (start_adj, start_hit) =
                snap_near_targets_with_hit(proposed_start, &targets, scale, fps_num, fps_den);
            let (end_adj, end_hit) =
                snap_near_targets_with_hit(proposed_end, &targets, scale, fps_num, fps_den);
            let from_start = start_adj.saturating_sub(drag.original_start_us);
            let from_end = end_adj.saturating_sub(drag.original_end_us);
            let shift = match (start_hit, end_hit) {
                (true, false) => from_start,
                (false, true) => from_end,
                _ => {
                    if from_start.abs_diff(delta_us) <= from_end.abs_diff(delta_us) {
                        from_start
                    } else {
                        from_end
                    }
                }
            };
            start = drag.original_start_us.saturating_add(shift).max(0);
            end = start.saturating_add(duration);
        }
        ScriptVisualTimelineDragMode::TrimStart => {
            let proposed = drag.original_start_us.saturating_add(delta_us);
            start = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .clamp(0, drag.original_end_us.saturating_sub(frame_us));
        }
        ScriptVisualTimelineDragMode::TrimEnd => {
            let proposed = drag.original_end_us.saturating_add(delta_us);
            end = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .max(drag.original_start_us.saturating_add(frame_us));
        }
    }
    if end <= start {
        return;
    }
    let current = &document.passages[index];
    if current.start_us != Some(start) || current.end_us != Some(end) {
        if !state.timeline_drag_snapshot_pushed {
            super::push_undo_snapshot(state, document);
            state.timeline_drag_snapshot_pushed = true;
        }
        let updated = &mut document.passages[index];
        updated.start_us = Some(start);
        updated.end_us = Some(end);
        super::mark_dirty(state);
    }
}

fn snap_targets(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    playhead_us: i64,
) -> Vec<i64> {
    let mut targets = vec![0, playhead_us.max(0)];
    for passage in &document.passages {
        if let (Some(start), Some(end)) = (passage.start_us, passage.end_us) {
            targets.push(start);
            targets.push(end);
        }
    }
    for other in &document.placements {
        if other.placement_id != placement.placement_id
            && other.review_state != ScriptVisualPlacementReviewState::Reserved
        {
            targets.push(other.start_us);
            targets.push(other.end_us);
        }
    }
    targets.sort_unstable();
    targets.dedup();
    targets
}

fn snap_near_targets_with_hit(
    time_us: i64,
    targets: &[i64],
    scale: f32,
    fps_num: u32,
    fps_den: u32,
) -> (i64, bool) {
    let frame = snap_script_visual_time_to_frame(time_us.max(0), fps_num, fps_den).max(0);
    let threshold_us = (SNAP_DISTANCE_PX as f64 / scale.max(MIN_TIMELINE_PIXELS_PER_SECOND) as f64
        * 1_000_000.0)
        .round() as i64;
    match targets
        .iter()
        .map(|target| snap_script_visual_time_to_frame((*target).max(0), fps_num, fps_den).max(0))
        .filter(|target| target.abs_diff(frame) <= threshold_us as u64)
        .min_by_key(|target| target.abs_diff(frame))
    {
        Some(target) => (target, true),
        None => (frame, false),
    }
}

fn snap_near_targets(time_us: i64, targets: &[i64], scale: f32, fps_num: u32, fps_den: u32) -> i64 {
    snap_near_targets_with_hit(time_us, targets, scale, fps_num, fps_den).0
}

fn placement_bounds(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
) -> (i64, i64) {
    let bounds = placement
        .passage_ids
        .iter()
        .filter_map(|id| document.passage(id))
        .filter_map(|passage| Some((passage.start_us?, passage.end_us?)))
        .fold(None, |bounds: Option<(i64, i64)>, next| {
            Some(match bounds {
                Some((start, end)) => (start.min(next.0), end.max(next.1)),
                None => next,
            })
        });
    bounds.unwrap_or((0, timeline_end_us(document).max(21_600_000_000)))
}

fn timeline_fps(state: &ScriptVisualsUiState) -> (u32, u32) {
    state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id)
        .map(|composition| {
            crate::editing_studio::composition_frame_rate(composition.fps_num, composition.fps_den)
        })
        .unwrap_or((30, 1))
}

pub(super) fn replace_placement_candidate(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    placement_id: &str,
    candidate_id: &str,
) {
    let _ = super::ensure_candidate_in_document(document, state, candidate_id);
    let before_snapshot = document.clone();
    let original_end_us = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .map(|placement| placement.end_us);
    if crate::editing_studio::apply_script_visual_edit(
        document,
        &crate::editing_studio::ScriptVisualEdit::ReplacePlacementCandidate {
            placement_id: placement_id.to_owned(),
            candidate_id: candidate_id.to_owned(),
        },
        None,
    )
    .is_err()
    {
        return;
    }
    super::push_undo_snapshot(state, &before_snapshot);
    let shortened = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .and_then(|placement| original_end_us.map(|orig| placement.end_us < orig))
        .unwrap_or(false);
    state.selected_placement_id = Some(placement_id.to_owned());
    state.selected_candidate_id = Some(candidate_id.to_owned());
    state.notice = Some(if shortened {
        "Visuel remplacé. L’ancienne proposition reste une alternative; le créneau a été raccourci à la durée disponible du nouveau clip. Vérifie le minutage avant validation.".into()
    } else {
        "Visuel remplacé. L’ancienne proposition reste une alternative; vérifie le minutage avant validation.".into()
    });
    super::mark_dirty(state);
}

pub(super) fn add_candidate_to_passage(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    candidate_id: &str,
    passage_id: &str,
    start_us: i64,
    end_us: i64,
    workspace: &mut StudioWorkspace,
) {
    let _ = super::ensure_candidate_in_document(document, state, candidate_id);
    let before_snapshot = document.clone();
    if crate::editing_studio::apply_script_visual_edit(
        document,
        &crate::editing_studio::ScriptVisualEdit::CreatePlacementFromPassage {
            candidate_id: candidate_id.to_owned(),
            passage_id: passage_id.to_owned(),
            start_us: Some(start_us),
            end_us: Some(end_us),
        },
        None,
    )
    .is_err()
    {
        return;
    }
    super::push_undo_snapshot(state, &before_snapshot);
    if let Some(placement) = document.placements.last() {
        state.selected_placement_id = Some(placement.placement_id.clone());
    }
    state.selected_candidate_id = Some(candidate_id.to_owned());
    seek_playhead(workspace, start_us);
    super::mark_dirty(state);
}

pub(super) fn add_candidate_free(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    candidate_id: &str,
    start_us: i64,
    workspace: &mut StudioWorkspace,
) {
    let _ = super::ensure_candidate_in_document(document, state, candidate_id);
    let before_snapshot = document.clone();
    if crate::editing_studio::apply_script_visual_edit(
        document,
        &crate::editing_studio::ScriptVisualEdit::CreateFreePlacement {
            candidate_id: candidate_id.to_owned(),
            start_us: start_us.max(0),
            end_us: None,
        },
        None,
    )
    .is_err()
    {
        return;
    }
    super::push_undo_snapshot(state, &before_snapshot);
    if let Some(placement) = document.placements.last() {
        state.selected_placement_id = Some(placement.placement_id.clone());
    }
    state.selected_candidate_id = Some(candidate_id.to_owned());
    seek_playhead(workspace, start_us.max(0));
    super::mark_dirty(state);
}

pub(super) fn seek_playhead(workspace: &mut StudioWorkspace, playhead_us: i64) {
    workspace.composition.set_playhead_us(playhead_us);
    let seconds = workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
    workspace.current_time_seconds = seconds;
    if let Err(error) = workspace.player.command("seek", Some(seconds)) {
        workspace.player_error = Some(error);
    }
}

pub(super) fn hatch_rect(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    painter.rect_filled(rect, 4.0, PANEL_RAISED());
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
    let spacing = 10.0;
    let mut offset = -rect.height();
    while offset < rect.width() {
        let start_x = rect.left() + offset.max(0.0);
        let start_y = rect.bottom() - (-offset).max(0.0);
        let end_x = (rect.left() + offset + rect.height()).min(rect.right());
        let end_y = start_y - (end_x - start_x);
        painter.line_segment(
            [egui::pos2(start_x, start_y), egui::pos2(end_x, end_y)],
            egui::Stroke::new(0.7, color.gamma_multiply(0.28)),
        );
        offset += spacing;
    }
}

#[cfg(test)]
fn format_time_range(start_us: i64, end_us: i64) -> String {
    let duration_us = end_us.saturating_sub(start_us).max(0);
    format!(
        "Début {} · Fin {} · Durée {}",
        format_timecode_us(start_us),
        format_timecode_us(end_us),
        format_timecode_us(duration_us)
    )
}

#[cfg(test)]
fn format_timecode_us(time_us: i64) -> String {
    let time_us = time_us.max(0);
    let milliseconds = (time_us % 1_000_000) / 1_000;
    format!(
        "{}.{milliseconds:03}",
        super::format_time(time_us / 1_000_000)
    )
}

#[cfg(test)]
fn pointer_to_time_us(x: f32, plot_left: f32, scale: f32, end_us: i64) -> i64 {
    (((x - plot_left).max(0.0) as f64 / scale.max(MIN_TIMELINE_PIXELS_PER_SECOND) as f64)
        * 1_000_000.0)
        .round()
        .clamp(0.0, end_us.max(0) as f64) as i64
}

pub(super) fn timeline_end_us(document: &ScriptVisualDocument) -> i64 {
    let passages = document
        .passages
        .iter()
        .filter_map(|passage| passage.end_us)
        .max()
        .unwrap_or(0);
    let placements = document
        .placements
        .iter()
        .filter(|placement| placement.review_state != ScriptVisualPlacementReviewState::Reserved)
        .map(|placement| placement.end_us)
        .max()
        .unwrap_or(0);
    passages.max(placements).saturating_add(2_000_000)
}

#[cfg(test)]
fn fit_scale_for(end_us: i64, width: f32) -> f32 {
    ((width.max(100.0) - LABEL_WIDTH - 20.0) / (end_us.max(10_000_000) as f32 / 1_000_000.0)).clamp(
        MIN_TIMELINE_PIXELS_PER_SECOND,
        MAX_TIMELINE_PIXELS_PER_SECOND,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        apply_drag, fit_scale_for, format_time_range, format_timecode_us, pointer_to_time_us,
        replace_placement_candidate, seek_playhead, snap_near_targets,
    };
    use crate::app::app_state::{
        ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState, ScriptVisualsUiState,
    };
    use crate::editing_studio::{
        Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
        ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
        ScriptVisualRecommendationRole, TextAlignment, TextClip, VisualCandidateKind,
        VisualDecision, VisualTimingBasis, Workspace as StudioWorkspace,
    };

    fn drag_fixture(
        kind: VisualCandidateKind,
        media_duration_us: i64,
    ) -> (ScriptVisualDocument, ScriptVisualsUiState) {
        let mut document = ScriptVisualDocument::new("project-a");
        document.passages.push(ScriptVisualPassage {
            passage_id: "passage-a".into(),
            start_char: 0,
            end_char: 8,
            text: "Un matin".into(),
            meaning: String::new(),
            intent: String::new(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: Default::default(),
            target_medium: Default::default(),
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(1_000_000),
            end_us: Some(5_000_000),
            timing_basis: Some(VisualTimingBasis::Manual),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
        });
        document.candidates.push(ScriptVisualCandidate {
            candidate_id: "candidate-a".into(),
            kind,
            title: "Plan de test".into(),
            description: String::new(),
            rationale: None,
            origin: ScriptVisualOrigin::Agent,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec!["passage-a".into()],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            linked_clip_id: None,
        });
        document.placements.push(ScriptVisualPlacement {
            placement_id: "placement-a".into(),
            candidate_id: "candidate-a".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["passage-a".into()],
            start_us: 2_000_000,
            end_us: 3_000_000,
            timing_basis: VisualTimingBasis::Manual,
            source_in_us: 0,
            timing_needs_review: false,
        });
        (document, ScriptVisualsUiState::default())
    }

    fn drag(mode: ScriptVisualTimelineDragMode) -> ScriptVisualTimelineDragState {
        ScriptVisualTimelineDragState {
            placement_id: "placement-a".into(),
            original_start_us: 2_000_000,
            original_end_us: 3_000_000,
            original_source_in_us: 0,
            mode,
        }
    }

    #[test]
    fn pointer_time_uses_local_scale_and_stays_inside_document() {
        assert_eq!(pointer_to_time_us(200.0, 100.0, 50.0, 3_000_000), 2_000_000);
        assert_eq!(pointer_to_time_us(900.0, 100.0, 50.0, 3_000_000), 3_000_000);
    }

    #[test]
    fn pointer_time_respects_fractional_zoom_and_clamps_invalid_scale() {
        assert_eq!(
            pointer_to_time_us(150.0, 100.0, 0.5, 200_000_000),
            100_000_000
        );
        let clamped_scale_seconds =
            (50.0_f64 / f64::from(super::MIN_TIMELINE_PIXELS_PER_SECOND)) * 1_000_000.0;
        assert_eq!(
            pointer_to_time_us(150.0, 100.0, 0.0, 20_000_000_000),
            clamped_scale_seconds.round() as i64
        );
    }

    #[test]
    fn fit_scale_tracks_duration_and_respects_zoom_bounds() {
        assert!((fit_scale_for(10_000_000, 1_200.0) - 107.6).abs() < 0.01);
        assert!((fit_scale_for(600_000_000, 1_200.0) - 1.7933333).abs() < 0.01);
        assert_eq!(
            fit_scale_for(i64::MAX, 1_200.0),
            super::MIN_TIMELINE_PIXELS_PER_SECOND
        );
        assert_eq!(
            fit_scale_for(10_000_000, 1_000_000.0),
            super::MAX_TIMELINE_PIXELS_PER_SECOND
        );
    }

    #[test]
    fn timeline_timecodes_show_milliseconds_and_saturate_negative_values() {
        assert_eq!(format_timecode_us(4_200_000), "00:04.200");
        assert_eq!(format_timecode_us(3_600_999_999), "01:00:00.999");
        assert_eq!(format_timecode_us(-1), "00:00.000");
        assert_eq!(
            format_time_range(4_200_000, 7_700_000),
            "Début 00:04.200 · Fin 00:07.700 · Durée 00:03.500"
        );
    }

    #[test]
    fn seek_playhead_uses_the_composition_clock_and_clamps_to_its_duration() {
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project-a", "Shared clock");
        composition.text_clips.push(TextClip {
            clip_id: "ten-second-title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 10_000_000,
            text: "Test".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        workspace.composition.active = Some(composition);

        seek_playhead(&mut workspace, 12_000_000);

        assert_eq!(workspace.composition.playhead_us, 10_000_000);
        assert_eq!(workspace.current_time_seconds, 10.0);
    }

    #[test]
    fn trim_stays_inside_passage_and_keeps_at_least_one_frame() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        apply_drag(
            &mut document,
            &mut state,
            &drag(ScriptVisualTimelineDragMode::TrimEnd),
            20_000_000,
            1_000.0,
            0,
        );
        let placement = &document.placements[0];
        assert_eq!(placement.end_us, 5_000_000);
        assert!(placement.end_us - placement.start_us >= 33_334);

        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let trim_start = drag(ScriptVisualTimelineDragMode::TrimStart);
        apply_drag(
            &mut document,
            &mut state,
            &trim_start,
            20_000_000,
            1_000.0,
            0,
        );
        let placement = &document.placements[0];
        assert_eq!(placement.end_us, 3_000_000);
        assert!(placement.end_us - placement.start_us >= 33_334);
        assert!(placement.start_us >= 1_000_000);
    }

    #[test]
    fn video_trim_cannot_extend_beyond_remaining_source_duration() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Video, 500_000);
        document.placements[0].source_in_us = 200_000;
        let mut trim = drag(ScriptVisualTimelineDragMode::TrimEnd);
        trim.original_source_in_us = 200_000;
        apply_drag(&mut document, &mut state, &trim, 1_000_000, 1_000.0, 0);

        let placement = &document.placements[0];
        assert!(placement.end_us - placement.start_us <= 300_000);
        assert!(placement.end_us > placement.start_us);
        assert!(placement.source_in_us >= 0);
    }

    #[test]
    fn swapping_visual_keeps_slot_and_preserves_previous_candidate_as_alternative() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let mut replacement = document.candidates[0].clone();
        replacement.candidate_id = "candidate-b".into();
        replacement.title = "Alternative choisie".into();
        document.candidates.push(replacement);

        replace_placement_candidate(&mut document, &mut state, "placement-a", "candidate-b");

        let placement = &document.placements[0];
        assert_eq!(placement.candidate_id, "candidate-b");
        assert_eq!(
            (placement.start_us, placement.end_us),
            (2_000_000, 3_000_000)
        );
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
        assert!(placement.timing_needs_review);
        assert_eq!(
            document.candidates[0].recommendation_role,
            ScriptVisualRecommendationRole::Alternative
        );
        assert_eq!(state.selected_candidate_id.as_deref(), Some("candidate-b"));
        assert!(
            state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("reste une alternative"))
        );
        assert!(state.dirty);
    }

    #[test]
    fn swapping_to_short_video_explains_the_trimmed_slot() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        document.placements[0].end_us = 4_000_000;
        let mut replacement = document.candidates[0].clone();
        replacement.candidate_id = "candidate-video".into();
        replacement.kind = VisualCandidateKind::Video;
        replacement.media_duration_us = 500_000;
        document.candidates.push(replacement);

        replace_placement_candidate(&mut document, &mut state, "placement-a", "candidate-video");

        assert_eq!(document.placements[0].end_us, 2_500_000);
        assert!(
            state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("raccourci"))
        );
        assert!(document.placements[0].timing_needs_review);
    }

    #[test]
    fn snap_uses_rational_frame_grid_then_nearby_timeline_boundary() {
        let snapped = snap_near_targets(1_020_000, &[1_050_000], 30.0, 30_000, 1_001);
        assert_eq!(snapped, 1_034_367);
        assert_eq!(
            crate::editing_studio::snap_script_visual_time_to_frame(snapped, 30_000, 1_001),
            snapped
        );
    }

    #[test]
    fn disabling_timeline_snapping_ignores_playhead_and_passage_targets() {
        // Playhead at 2.15s is within 8px of proposed start 2.08s at 72px/s (~111ms threshold).
        let (mut doc_snap_on, mut state_on) = drag_fixture(VisualCandidateKind::Image, 0);
        state_on.timeline_snapping = true;
        apply_drag(
            &mut doc_snap_on,
            &mut state_on,
            &drag(ScriptVisualTimelineDragMode::Move),
            80_000,
            72.0,
            2_150_000,
        );
        let (mut doc_snap_off, mut state_off) = drag_fixture(VisualCandidateKind::Image, 0);
        state_off.timeline_snapping = false;
        apply_drag(
            &mut doc_snap_off,
            &mut state_off,
            &drag(ScriptVisualTimelineDragMode::Move),
            80_000,
            72.0,
            2_150_000,
        );
        assert_eq!(
            doc_snap_on.placements[0].start_us, 2_166_667,
            "with snapping enabled, move should snap to playhead frame"
        );
        assert_eq!(
            doc_snap_off.placements[0].start_us, 2_066_667,
            "with snapping disabled, move should stay near proposed position without magnetic snap"
        );
    }

    #[test]
    fn zoom_tooltip_reports_100_percent_at_default_scale() {
        assert_eq!(
            super::super::timeline_toolbar::zoom_percent_tooltip(72.0),
            "Zoom timeline · 100%"
        );
        assert_eq!(
            super::super::timeline_toolbar::zoom_percent_tooltip(144.0),
            "Zoom timeline · 200%"
        );
    }

    #[test]
    fn row_heights_fit_inside_default_and_compact_timeline_without_clipping() {
        let compact = super::super::timeline_headers::ScriptVisualsRowHeights::fit(165.0);
        assert!(
            compact.total() <= 165.0 + 1.0,
            "rows total ({}) must fit inside 165px viewport",
            compact.total()
        );
        assert!(compact.script >= 26.0 && compact.waveform >= 22.0 && compact.visuals >= 36.0);

        let natural = super::super::timeline_headers::ScriptVisualsRowHeights::natural();
        let roomy = super::super::timeline_headers::ScriptVisualsRowHeights::fit(260.0);
        assert_eq!(roomy.script, natural.script);
        assert_eq!(roomy.waveform, natural.waveform);
        assert_eq!(roomy.visuals, natural.visuals);
        assert_eq!(roomy.composition, 260.0 - natural.top_total());
        assert_eq!(roomy.total(), 260.0);
    }

    #[test]
    fn document_undo_and_redo_cover_split_and_delete_on_visuals_timeline() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        state.selected_placement_id = Some("placement-a".into());

        assert!(super::super::timeline_toolbar::split_selected_placement(
            &mut document,
            &mut state,
            2_500_000
        ));
        assert_eq!(document.placements.len(), 2);
        assert_eq!(state.undo_stack.len(), 1);

        assert!(super::super::undo_document(&mut state, &mut document));
        assert_eq!(document.placements.len(), 1);
        assert_eq!(document.placements[0].end_us, 3_000_000);
        assert_eq!(state.redo_stack.len(), 1);

        assert!(super::super::redo_document(&mut state, &mut document));
        assert_eq!(document.placements.len(), 2);

        state.selected_placement_id = Some(document.placements[0].placement_id.clone());
        assert!(super::super::timeline_toolbar::delete_selected_placement(
            &mut document,
            &mut state
        ));
        assert_eq!(document.placements.len(), 1);
        assert!(super::super::undo_document(&mut state, &mut document));
        assert_eq!(document.placements.len(), 2);
    }

    #[test]
    fn timeline_horizontal_scroll_stays_stable_without_ping_pong_across_frames() {
        let ctx = super::egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project-a", "Chronologie 01");
        composition.text_clips.push(TextClip {
            clip_id: "long-clip".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 120_000_000,
            text: "Longue narration".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        workspace.composition.active = Some(composition);
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        state.timeline_pixels_per_second = 72.0;
        // Simulate a one-shot programmatic scroll to 500px (e.g. after wheel/zoom).
        state.timeline_scroll_offset_override = Some(500.0);

        let screen = super::egui::Rect::from_min_size(
            super::egui::Pos2::ZERO,
            super::egui::vec2(1280.0, 320.0),
        );
        let mut editor_ui = super::EditingStudioUiState::default();
        let mut observed_offsets = Vec::new();
        for _ in 0..6 {
            let _ = ctx.run(
                super::egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    super::egui::CentralPanel::default()
                        .frame(super::egui::Frame::NONE)
                        .show(ctx, |ui| {
                            let _ = super::render(
                                ui,
                                &mut state,
                                &mut editor_ui,
                                &mut document,
                                &mut workspace,
                                ctx,
                                480.0,
                                "Projet",
                            );
                        });
                },
            );
            observed_offsets.push(state.timeline_last_scroll_x);
        }
        assert!(
            state.timeline_scroll_offset_override.is_none(),
            "one-shot override must be consumed on first frame"
        );
        for window in observed_offsets.windows(2) {
            assert!(
                (window[0] - window[1]).abs() < 0.5,
                "horizontal scroll must never oscillate across repaints: {:?}",
                observed_offsets
            );
        }
        assert!(
            (observed_offsets[0] - 500.0).abs() < 1.0,
            "scroll offset should settle at requested 500px, got {:?}",
            observed_offsets
        );
    }

    #[test]
    fn visuals_timeline_differentiates_active_chronology_clips_across_tabs() {
        let ctx = super::egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project-a".into();
        let mut comp_1 = Composition::blank("project-a", "Chronologie 01");
        comp_1.assets.push(crate::editing_studio::CompositionAsset {
            asset_id: "asset-v".into(),
            kind: crate::editing_studio::CompositionAssetKind::Video,
            name: "Plan Lac Annecy".into(),
            path: "lac.mp4".into(),
            sha256: "a".repeat(64),
            duration_us: 5_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        comp_1.video_clips.push(crate::editing_studio::VideoClip {
            clip_id: "clip-v1".into(),
            asset_id: "asset-v".into(),
            track_id: "track-1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 5_000_000,
        });
        let comp_2 = Composition::blank("project-a", "Chronologie 02");
        workspace.composition.compositions = vec![comp_1.clone(), comp_2.clone()];

        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let screen = super::egui::Rect::from_min_size(
            super::egui::Pos2::ZERO,
            super::egui::vec2(1280.0, 320.0),
        );

        let collect_texts = |output: &super::egui::FullOutput| {
            let mut out = Vec::new();
            fn walk(shape: &super::egui::epaint::Shape, out: &mut Vec<String>) {
                match shape {
                    super::egui::epaint::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                    super::egui::epaint::Shape::Vec(items) => {
                        for item in items {
                            walk(item, out);
                        }
                    }
                    _ => {}
                }
            }
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut out);
            }
            out
        };

        let mut editor_ui = super::EditingStudioUiState::default();
        workspace.composition.active = Some(comp_1);
        let out_1 = ctx.run(
            super::egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                super::egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = super::render(
                        ui,
                        &mut state,
                        &mut editor_ui,
                        &mut document,
                        &mut workspace,
                        ctx,
                        480.0,
                        "Projet",
                    );
                });
            },
        );
        let texts_1 = collect_texts(&out_1);
        assert!(texts_1.iter().any(|t| t.contains("Montage · Chronologie 01")));
        assert!(texts_1.iter().any(|t| t.contains("1 clip(s) sur cet onglet")));
        assert!(texts_1.iter().any(|t| t.contains("Plan Lac Annecy")));

        workspace.composition.active = Some(comp_2);
        let out_2 = ctx.run(
            super::egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                super::egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = super::render(
                        ui,
                        &mut state,
                        &mut editor_ui,
                        &mut document,
                        &mut workspace,
                        ctx,
                        480.0,
                        "Projet",
                    );
                });
            },
        );
        let texts_2 = collect_texts(&out_2);
        assert!(texts_2.iter().any(|t| t.contains("Montage · Chronologie 02")));
        assert!(texts_2.iter().any(|t| t.contains("Vide (0 clip visuel)")));
        assert!(!texts_2.iter().any(|t| t.contains("Plan Lac Annecy")));
    }

    #[test]
    fn visuals_timeline_exposes_montage_track_controls_and_research_menu() {
        let ctx = super::egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project-a".into();
        let mut comp = Composition::blank("project-a", "Chronologie 01");
        comp.tracks = vec![
            crate::editing_studio::CompositionTrack {
                track_id: "track-broll".into(),
                name: "B-roll paysage".into(),
                locked: false,
                visible: true,
                muted: false,
            },
            crate::editing_studio::CompositionTrack {
                track_id: "track-titles".into(),
                name: "Titres & indices".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ];
        workspace.composition.compositions = vec![comp.clone()];
        workspace.composition.active = Some(comp);

        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let mut editor_ui = super::EditingStudioUiState::default();
        let screen = super::egui::Rect::from_min_size(
            super::egui::Pos2::ZERO,
            super::egui::vec2(1280.0, 380.0),
        );
        let out = ctx.run(
            super::egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                super::egui::CentralPanel::default().show(ctx, |ui| {
                    let _ = super::render(
                        ui,
                        &mut state,
                        &mut editor_ui,
                        &mut document,
                        &mut workspace,
                        ctx,
                        480.0,
                        "Projet",
                    );
                });
            },
        );
        let mut texts = Vec::new();
        fn walk(shape: &super::egui::epaint::Shape, out: &mut Vec<String>) {
            match shape {
                super::egui::epaint::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                super::egui::epaint::Shape::Vec(items) => {
                    for item in items {
                        walk(item, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &out.shapes {
            walk(&clipped.shape, &mut texts);
        }
        assert!(texts.iter().any(|t| t.contains("B-roll paysage")));
        assert!(texts.iter().any(|t| t.contains("Titres & indices")));
        assert!(texts.iter().any(|t| t.contains("Visuels · Recherche")));

        // Open the track menu (⋮) on the first montage track (`track-broll`) via accessibility/widget id.
        let popup_id =
            super::egui::Id::new(("studio-track-action", "track-broll", "track-menu")).with("popup");
        assert!(!super::egui::Popup::is_id_open(&ctx, popup_id));
    }

    #[test]
    fn visuals_timeline_uses_uniform_track_heights_without_split_banner() {
        let natural = super::super::timeline_headers::ScriptVisualsRowHeights::natural();
        assert_eq!(natural.script, super::super::timeline_headers::MONTAGE_TRACK_HEIGHT);
        assert_eq!(natural.waveform, super::super::timeline_headers::MONTAGE_TRACK_HEIGHT);
        assert_eq!(natural.visuals, super::super::timeline_headers::MONTAGE_TRACK_HEIGHT);
        assert_eq!(super::super::timeline_headers::MONTAGE_BANNER_HEIGHT, 0.0);
    }

    #[test]
    fn apply_passage_drag_moves_and_trims_timed_passages_with_undo() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        state.timeline_snapping = false;
        let drag = super::ScriptPassageTimelineDragState {
            passage_id: "passage-a".into(),
            original_start_us: 1_000_000,
            original_end_us: 4_000_000,
            mode: ScriptVisualTimelineDragMode::Move,
        };
        super::apply_passage_drag(&mut document, &mut state, &drag, 1_000_000, 72.0, 0);
        assert_eq!(document.passages[0].start_us, Some(2_000_000));
        assert_eq!(document.passages[0].end_us, Some(5_000_000));
        assert_eq!(state.undo_stack.len(), 1);

        state.timeline_drag_snapshot_pushed = false;
        let trim_drag = super::ScriptPassageTimelineDragState {
            passage_id: "passage-a".into(),
            original_start_us: 2_000_000,
            original_end_us: 5_000_000,
            mode: ScriptVisualTimelineDragMode::TrimEnd,
        };
        super::apply_passage_drag(&mut document, &mut state, &trim_drag, -1_000_000, 72.0, 0);
        assert_eq!(document.passages[0].start_us, Some(2_000_000));
        assert_eq!(document.passages[0].end_us, Some(4_000_000));
        assert!(super::super::undo_document(&mut state, &mut document));
        assert_eq!(document.passages[0].end_us, Some(5_000_000));
    }
}
