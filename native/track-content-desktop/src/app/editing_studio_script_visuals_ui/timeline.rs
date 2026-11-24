use super::egui;
use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, VisualTimingBasis, Workspace as StudioWorkspace,
    snap_script_visual_time_to_frame,
};

use super::super::app_state::{ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState};
use super::{ACCENT, PANEL_RAISED, SEPARATOR, ScriptVisualsUiState, TEXT_DISABLED};

#[cfg(test)]
const LABEL_WIDTH: f32 = 104.0;
const SNAP_DISTANCE_PX: f32 = 8.0;
const MIN_DURATION_US: i64 = 1;
pub(super) const MIN_TIMELINE_PIXELS_PER_SECOND: f32 = 0.01;
#[cfg(test)]
pub(super) const MAX_TIMELINE_PIXELS_PER_SECOND: f32 = 360.0;

pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) -> Option<egui::Rect> {
    let timeline_width = super::super::editing_studio_editor_ui::studio_content_width(ui, ctx);
    // Splitter horizontal.
    let (splitter_rect, splitter_resp) = ui.allocate_exact_size(
        egui::vec2(timeline_width, 8.0),
        egui::Sense::click_and_drag(),
    );
    splitter_resp
        .clone()
        .on_hover_and_drag_cursor(egui::CursorIcon::ResizeVertical);
    if splitter_resp.dragged() {
        let delta = splitter_resp.drag_delta().y;
        state.timeline_height = (state.timeline_height - delta).clamp(190.0, 480.0);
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

    let toolbar_height = if timeline_rect.width() < 900.0 {
        68.0
    } else {
        36.0
    };
    let toolbar_rect = egui::Rect::from_min_size(
        timeline_rect.min,
        egui::vec2(timeline_rect.width(), toolbar_height),
    );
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
        ui,
        ctx,
        toolbar_rect,
        state,
        document,
        workspace,
        end_us,
    );

    let body_rect = egui::Rect::from_min_max(
        egui::pos2(timeline_rect.left(), toolbar_rect.bottom()),
        timeline_rect.max,
    );

    let pip_w = if state.timeline_pip_open {
        super::timeline_pip::PIP_WIDTH
    } else {
        0.0
    };
    let headers_w = super::timeline_headers::HEADER_WIDTH;
    let canvas_w = (body_rect.width() - headers_w - pip_w).max(200.0);

    let headers_rect =
        egui::Rect::from_min_size(body_rect.min, egui::vec2(headers_w, body_rect.height()));
    let canvas_rect = egui::Rect::from_min_size(
        egui::pos2(headers_rect.right(), body_rect.top()),
        egui::vec2(canvas_w, body_rect.height()),
    );
    let pip_rect = egui::Rect::from_min_size(
        egui::pos2(canvas_rect.right(), body_rect.top()),
        egui::vec2(pip_w, body_rect.height()),
    );

    super::timeline_headers::draw_track_headers(ui, ctx, headers_rect, document, workspace);
    super::timeline_tracks::draw_timeline_tracks(ui, ctx, canvas_rect, state, document, workspace);
    if state.timeline_pip_open {
        super::timeline_pip::draw_pip_preview(ui, ctx, pip_rect, state, workspace);
    }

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
    let targets = snap_targets(document, &placement, playhead_us);
    let mut start = drag.original_start_us;
    let mut end = drag.original_end_us;
    let mut source_in = drag.original_source_in_us;
    match drag.mode {
        ScriptVisualTimelineDragMode::Move => {
            let proposed_start = drag.original_start_us.saturating_add(delta_us);
            let proposed_end = drag.original_end_us.saturating_add(delta_us);
            let start_adjusted =
                snap_near_targets(proposed_start, &targets, scale, fps_num, fps_den);
            let end_adjusted = snap_near_targets(proposed_end, &targets, scale, fps_num, fps_den);
            let from_start = start_adjusted.saturating_sub(drag.original_start_us);
            let from_end = end_adjusted.saturating_sub(drag.original_end_us);
            let shift = if from_start.abs_diff(delta_us) <= from_end.abs_diff(delta_us) {
                from_start
            } else {
                from_end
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
    let updated = &mut document.placements[index];
    if updated.start_us != start || updated.end_us != end || updated.source_in_us != source_in {
        updated.start_us = start;
        updated.end_us = end;
        updated.source_in_us = source_in.max(0);
        updated.timing_basis = VisualTimingBasis::Manual;
        updated.timing_needs_review = false;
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

fn snap_near_targets(time_us: i64, targets: &[i64], scale: f32, fps_num: u32, fps_den: u32) -> i64 {
    let frame = snap_script_visual_time_to_frame(time_us.max(0), fps_num, fps_den).max(0);
    let threshold_us = (SNAP_DISTANCE_PX as f64 / scale.max(MIN_TIMELINE_PIXELS_PER_SECOND) as f64
        * 1_000_000.0)
        .round() as i64;
    targets
        .iter()
        .map(|target| snap_script_visual_time_to_frame((*target).max(0), fps_num, fps_den).max(0))
        .filter(|target| target.abs_diff(frame) <= threshold_us as u64)
        .min_by_key(|target| target.abs_diff(frame))
        .unwrap_or(frame)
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
    let Some(index) = document
        .placements
        .iter()
        .position(|placement| placement.placement_id == placement_id)
    else {
        return;
    };
    let Some(replacement) = document.candidate(candidate_id).cloned() else {
        return;
    };
    let old_id = document.placements[index].candidate_id.clone();
    if old_id == candidate_id {
        return;
    }
    let original_end_us = document.placements[index].end_us;
    if let Some(old) = document
        .candidates
        .iter_mut()
        .find(|candidate| candidate.candidate_id == old_id)
    {
        old.recommendation_role = ScriptVisualRecommendationRole::Alternative;
    }
    let placement = &mut document.placements[index];
    placement.candidate_id = candidate_id.to_owned();
    placement.source_in_us = 0;
    if !replacement.passage_ids.is_empty() {
        placement.passage_ids = replacement.passage_ids.clone();
    }
    if replacement.kind == crate::editing_studio::VisualCandidateKind::Video {
        let available = replacement
            .media_duration_us
            .saturating_sub(placement.source_in_us)
            .max(1);
        placement.end_us = placement
            .end_us
            .min(placement.start_us.saturating_add(available));
    }
    let shortened = placement.end_us < original_end_us;
    placement.review_state = ScriptVisualPlacementReviewState::Proposed;
    placement.timing_needs_review = true;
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
    if document
        .placements
        .iter()
        .any(|placement| placement.candidate_id == candidate_id)
    {
        return;
    }
    let placement = ScriptVisualPlacement {
        placement_id: uuid::Uuid::new_v4().to_string(),
        candidate_id: candidate_id.to_owned(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: vec![passage_id.to_owned()],
        start_us,
        end_us: document
            .candidate(candidate_id)
            .filter(|candidate| candidate.kind == crate::editing_studio::VisualCandidateKind::Video)
            .map(|candidate| end_us.min(start_us.saturating_add(candidate.media_duration_us)))
            .unwrap_or(end_us),
        timing_basis: VisualTimingBasis::Estimated,
        source_in_us: 0,
        timing_needs_review: true,
    };
    if placement.end_us <= placement.start_us {
        return;
    }
    state.selected_placement_id = Some(placement.placement_id.clone());
    state.selected_candidate_id = Some(candidate_id.to_owned());
    seek_playhead(workspace, start_us);
    document.placements.push(placement);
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
}
