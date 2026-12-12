use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, PlannerResult, database_error};
use super::CompleteStepRequest;
use crate::editing_studio::Composition;
use serde_json::{Value, json};

pub(super) fn load_composition(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    request: &CompleteStepRequest,
) -> PlannerResult<Option<Composition>> {
    let mut compositions = store
        .studio
        .list_compositions(&plan.project_id)
        .map_err(database_error)?;
    if let Some(composition_id) = request.composition_id.as_deref().map(str::trim)
        && !composition_id.is_empty()
    {
        return Ok(compositions
            .into_iter()
            .find(|composition| composition.composition_id == composition_id));
    }
    compositions.sort_by_key(|composition| composition.updated_at_ms);
    Ok(compositions.pop())
}

fn collect_visual(
    clips: &[(&String, i64, i64)],
    disabled: &std::collections::BTreeSet<String>,
    spans: &mut Vec<(i64, i64)>,
    starts: &mut std::collections::BTreeMap<String, i64>,
) {
    for (clip_id, start_us, duration_us) in clips {
        if disabled.contains(*clip_id) {
            continue;
        }
        spans.push((*start_us, *duration_us));
        starts.insert((*clip_id).clone(), *start_us);
    }
}

fn frame_to_us(frame: u32, composition: &Composition) -> i64 {
    let fps_num = i64::from(composition.fps_num.max(1));
    let fps_den = i64::from(composition.fps_den.max(1));
    i64::from(frame) * 1_000_000 * fps_den / fps_num
}

/// Écart maximal entre deux ruptures visuelles couvert par un clip visuel.
pub(super) fn max_static_span_sec(composition: &Composition) -> Option<f64> {
    let disabled = &composition.disabled_clip_ids;
    let mut spans: Vec<(i64, i64)> = Vec::new();
    let mut starts: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    collect_visual(
        &composition
            .video_clips
            .iter()
            .map(|clip| (&clip.clip_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .image_clips
            .iter()
            .map(|clip| (&clip.clip_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .text_clips
            .iter()
            .map(|clip| (&clip.clip_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .graphic_clips
            .iter()
            .map(|clip| (&clip.clip_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .quiz_clips
            .iter()
            .map(|clip| (&clip.clip_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &mut spans,
        &mut starts,
    );
    if spans.is_empty() {
        return None;
    }
    let mut breakpoints: Vec<i64> = Vec::new();
    for (start, duration) in &spans {
        breakpoints.push(*start);
        breakpoints.push(start.saturating_add(*duration));
    }
    for keyframe in &composition.keyframes {
        if disabled.contains(&keyframe.clip_id) {
            continue;
        }
        if let Some(start) = starts.get(&keyframe.clip_id) {
            breakpoints.push(start.saturating_add(frame_to_us(keyframe.frame, composition)));
        }
    }
    for action in &composition.stage_actions {
        breakpoints.push(action.start_us);
        breakpoints.push(action.start_us.saturating_add(action.duration_us));
    }
    for key in &composition.stage_camera.keyframes {
        breakpoints.push(frame_to_us(key.frame, composition));
    }
    breakpoints.sort_unstable();
    breakpoints.dedup();
    let mut max_gap = 0_i64;
    for pair in breakpoints.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let midpoint = start + (end - start) / 2;
        let covered = spans.iter().any(|(clip_start, duration)| {
            midpoint >= *clip_start && midpoint < clip_start.saturating_add(*duration)
        });
        if covered {
            max_gap = max_gap.max(end - start);
        }
    }
    if max_gap == 0 && breakpoints.len() < 2 {
        return None;
    }
    Some(max_gap as f64 / 1_000_000.0)
}

pub(super) fn clip_overlaps(composition: &Composition) -> Vec<Value> {
    let disabled = &composition.disabled_clip_ids;
    let mut tracks: std::collections::BTreeMap<String, Vec<(i64, i64, String)>> =
        std::collections::BTreeMap::new();
    for clip in &composition.video_clips {
        if !disabled.contains(&clip.clip_id) {
            tracks.entry(clip.track_id.clone()).or_default().push((
                clip.start_us,
                clip.duration_us,
                clip.clip_id.clone(),
            ));
        }
    }
    for clip in &composition.image_clips {
        if !disabled.contains(&clip.clip_id) {
            tracks.entry(clip.track_id.clone()).or_default().push((
                clip.start_us,
                clip.duration_us,
                clip.clip_id.clone(),
            ));
        }
    }
    let mut overlaps = Vec::new();
    for (track_id, mut clips) in tracks {
        clips.sort_by_key(|(start, _, _)| *start);
        for pair in clips.windows(2) {
            let (start, duration, clip_id) = &pair[0];
            let (next_start, _, next_clip_id) = &pair[1];
            if *next_start < start.saturating_add(*duration) {
                overlaps.push(json!({
                    "trackId": track_id,
                    "firstClipId": clip_id,
                    "secondClipId": next_clip_id,
                    "firstEndUs": start.saturating_add(*duration),
                    "secondStartUs": next_start,
                }));
            }
        }
    }
    overlaps
}
