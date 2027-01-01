use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, PlannerResult, database_error};
use super::CompleteStepRequest;
use crate::editing_studio::Composition;
use serde_json::{Value, json};

const MOTION_CRAFT_INTERNAL_TICK_US: i64 = 2_000_000;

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
    clips: &[(&String, &String, i64, i64)],
    disabled: &std::collections::BTreeSet<String>,
    visible_tracks: &std::collections::HashSet<&str>,
    spans: &mut Vec<(i64, i64)>,
    starts: &mut std::collections::BTreeMap<String, i64>,
) {
    for (clip_id, track_id, start_us, duration_us) in clips {
        if disabled.contains(*clip_id) || !visible_tracks.contains(track_id.as_str()) {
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

fn clip_has_animation_or_action(
    clip_id: &str,
    composition: &Composition,
) -> bool {
    composition.keyframes.iter().any(|k| k.clip_id == clip_id)
        || composition
            .stage_actions
            .iter()
            .any(|a| a.target_clip_id == clip_id)
}

fn clip_styling_differs(a_id: &str, b_id: &str, composition: &Composition) -> bool {
    let v_a = composition.clip_visual_variations.get(a_id).and_then(|v| serde_json::to_value(v).ok());
    let v_b = composition.clip_visual_variations.get(b_id).and_then(|v| serde_json::to_value(v).ok());
    if v_a != v_b {
        return true;
    }
    let e_a = composition.clip_effects.get(a_id).and_then(|v| serde_json::to_value(v).ok());
    let e_b = composition.clip_effects.get(b_id).and_then(|v| serde_json::to_value(v).ok());
    e_a != e_b
}

/// Fusionne les faux `split` d'une même image fixe sur une piste visible.
fn merge_static_image_splits(
    composition: &Composition,
    visible_tracks: &std::collections::HashSet<&str>,
    spans: &mut Vec<(i64, i64)>,
    starts: &mut std::collections::BTreeMap<String, i64>,
) {
    let disabled = &composition.disabled_clip_ids;
    let mut active_images: Vec<&crate::editing_studio::ImageClip> = composition
        .image_clips
        .iter()
        .filter(|clip| {
            !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str())
        })
        .collect();
    active_images.sort_by(|a, b| a.track_id.cmp(&b.track_id).then_with(|| a.start_us.cmp(&b.start_us)));

    let mut i = 0;
    while i < active_images.len() {
        let first = active_images[i];
        let merged_start = first.start_us;
        let mut merged_end = first.start_us.saturating_add(first.duration_us);
        starts.insert(first.clip_id.clone(), first.start_us);

        let mut prev = first;
        let mut j = i + 1;
        while j < active_images.len() {
            let next = active_images[j];
            let same_track = next.track_id == prev.track_id;
            let same_asset = next.asset_id == prev.asset_id;
            let gap = next.start_us.saturating_sub(merged_end);
            let contiguous = same_track && gap <= 50_000;
            let can_merge = contiguous
                && same_asset
                && !clip_has_animation_or_action(&prev.clip_id, composition)
                && !clip_has_animation_or_action(&next.clip_id, composition)
                && !clip_styling_differs(&prev.clip_id, &next.clip_id, composition);

            if can_merge {
                merged_end = merged_end.max(next.start_us.saturating_add(next.duration_us));
                starts.insert(next.clip_id.clone(), next.start_us);
                prev = next;
                j += 1;
            } else {
                break;
            }
        }
        spans.push((merged_start, merged_end.saturating_sub(merged_start)));
        i = j;
    }
}

/// Écart maximal entre deux ruptures visuelles couvert par un clip visuel.
/// Les clips vidéo 30 fps issus de Motion Craft / LiveScene possèdent un mouvement
/// natif continu et ne doivent pas imposer de découpe artificielle (`split`).
pub(crate) fn max_static_span_sec(composition: &Composition) -> Option<f64> {
    let disabled = &composition.disabled_clip_ids;
    let visible_tracks: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| t.visible)
        .map(|t| t.track_id.as_str())
        .collect();
    let mut spans: Vec<(i64, i64)> = Vec::new();
    let mut starts: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
    collect_visual(
        &composition
            .video_clips
            .iter()
            .map(|clip| (&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &visible_tracks,
        &mut spans,
        &mut starts,
    );
    merge_static_image_splits(composition, &visible_tracks, &mut spans, &mut starts);
    collect_visual(
        &composition
            .text_clips
            .iter()
            .map(|clip| (&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &visible_tracks,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .graphic_clips
            .iter()
            .map(|clip| (&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &visible_tracks,
        &mut spans,
        &mut starts,
    );
    collect_visual(
        &composition
            .quiz_clips
            .iter()
            .map(|clip| (&clip.clip_id, &clip.track_id, clip.start_us, clip.duration_us))
            .collect::<Vec<_>>(),
        disabled,
        &visible_tracks,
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
    for clip in &composition.video_clips {
        if disabled.contains(&clip.clip_id) || !visible_tracks.contains(clip.track_id.as_str()) {
            continue;
        }
        if crate::editing_studio::retention_audit::is_motion_craft_animated_video_clip(
            composition,
            &clip.clip_id,
        ) {
            let end_us = clip.start_us.saturating_add(clip.duration_us);
            let mut tick = clip.start_us.saturating_add(MOTION_CRAFT_INTERNAL_TICK_US);
            while tick < end_us {
                breakpoints.push(tick);
                tick = tick.saturating_add(MOTION_CRAFT_INTERNAL_TICK_US);
            }
        }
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

pub(crate) fn distinct_visual_assets_count(composition: &Composition) -> usize {
    let disabled = &composition.disabled_clip_ids;
    let visible_tracks: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| t.visible)
        .map(|t| t.track_id.as_str())
        .collect();
    let mut assets: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for clip in &composition.video_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            assets.insert(clip.asset_id.as_str());
        }
    }
    for clip in &composition.image_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            assets.insert(clip.asset_id.as_str());
        }
    }
    assets.len()
}

pub(crate) fn motion_animations_count(composition: &Composition) -> usize {
    let disabled = &composition.disabled_clip_ids;
    let visible_tracks: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| t.visible)
        .map(|t| t.track_id.as_str())
        .collect();

    let mut active_visual_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for clip in &composition.video_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            active_visual_ids.insert(clip.clip_id.as_str());
        }
    }
    for clip in &composition.image_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            active_visual_ids.insert(clip.clip_id.as_str());
        }
    }
    for clip in &composition.text_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            active_visual_ids.insert(clip.clip_id.as_str());
        }
    }
    for clip in &composition.graphic_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            active_visual_ids.insert(clip.clip_id.as_str());
        }
    }

    // Group keyframes by (clip_id, property) and count distinct values.
    let mut kf_values: std::collections::HashMap<(&str, String), std::collections::HashSet<u64>> =
        std::collections::HashMap::new();
    for kf in &composition.keyframes {
        if active_visual_ids.contains(kf.clip_id.as_str()) {
            let prop = format!("{:?}", kf.property);
            kf_values
                .entry((kf.clip_id.as_str(), prop))
                .or_default()
                .insert(kf.value.to_bits());
        }
    }

    let mut animated: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for ((clip_id, _), vals) in kf_values {
        if vals.len() >= 2 {
            animated.insert(clip_id);
        }
    }
    for clip in &composition.video_clips {
        if active_visual_ids.contains(clip.clip_id.as_str())
            && crate::editing_studio::retention_audit::is_motion_craft_animated_video_clip(
                composition,
                &clip.clip_id,
            )
        {
            animated.insert(clip.clip_id.as_str());
        }
    }
    for action in &composition.stage_actions {
        if active_visual_ids.contains(action.target_clip_id.as_str()) {
            animated.insert(action.target_clip_id.as_str());
        }
    }
    for clip_id in composition.clip_visual_variations.keys() {
        if active_visual_ids.contains(clip_id.as_str()) {
            animated.insert(clip_id.as_str());
        }
    }
    for clip in &composition.graphic_clips {
        if active_visual_ids.contains(clip.clip_id.as_str()) && clip.box_style.vector_rig.is_some() {
            animated.insert(clip.clip_id.as_str());
        }
    }
    animated.len()
}

pub(crate) fn audio_layers_count(composition: &Composition) -> usize {
    let disabled = &composition.disabled_clip_ids;
    let unmuted_tracks: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| !t.muted)
        .map(|t| t.track_id.as_str())
        .collect();
    let mut active_audio_tracks: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for clip in &composition.audio_clips {
        if !disabled.contains(&clip.clip_id) && unmuted_tracks.contains(clip.track_id.as_str()) {
            active_audio_tracks.insert(clip.track_id.as_str());
        }
    }
    active_audio_tracks.len()
}

pub(crate) fn audit_composition_visual_frames(
    composition: &Composition,
    sample_count: usize,
) -> (bool, Value) {
    let disabled = &composition.disabled_clip_ids;
    let visible_tracks: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| t.visible)
        .map(|t| t.track_id.as_str())
        .collect();
    let script_track_ids: std::collections::HashSet<&str> = composition
        .tracks
        .iter()
        .filter(|t| {
            t.visible
                && (t.name.eq_ignore_ascii_case("script")
                    || t.track_id.eq_ignore_ascii_case("script"))
        })
        .map(|t| t.track_id.as_str())
        .collect();

    let mut missing_asset_count = 0usize;
    let mut spans: Vec<(i64, i64)> = Vec::new();
    for clip in &composition.video_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            spans.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
            let exists = composition
                .assets
                .iter()
                .find(|a| a.asset_id == clip.asset_id)
                .is_some_and(|a| !a.path.trim().is_empty() && std::path::Path::new(&a.path).exists());
            if !exists {
                missing_asset_count += 1;
            }
        }
    }
    for clip in &composition.image_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            spans.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
            let exists = composition
                .assets
                .iter()
                .find(|a| a.asset_id == clip.asset_id)
                .is_some_and(|a| !a.path.trim().is_empty() && std::path::Path::new(&a.path).exists());
            if !exists {
                missing_asset_count += 1;
            }
        }
    }
    for clip in &composition.graphic_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            spans.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }
    for clip in &composition.quiz_clips {
        if !disabled.contains(&clip.clip_id) && visible_tracks.contains(clip.track_id.as_str()) {
            spans.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }

    let mut script_spans: Vec<(i64, i64)> = Vec::new();
    for clip in &composition.text_clips {
        if !disabled.contains(&clip.clip_id)
            && visible_tracks.contains(clip.track_id.as_str())
            && script_track_ids.contains(clip.track_id.as_str())
        {
            script_spans.push((clip.start_us, clip.start_us.saturating_add(clip.duration_us)));
        }
    }

    let total_us = composition.duration_us().max(0);
    let points = sample_count.max(1);
    let mut empty_frames = 0usize;
    let mut visible_script_text_overlay_frames = 0usize;
    if total_us > 0 {
        for idx in 0..points {
            let t = (total_us * (idx as i64 * 2 + 1)) / (points as i64 * 2);
            if !spans.iter().any(|(s, e)| t >= *s && t < *e) {
                empty_frames += 1;
            }
            if script_spans.iter().any(|(s, e)| t >= *s && t < *e) {
                visible_script_text_overlay_frames += 1;
            }
        }
    } else if spans.is_empty() {
        empty_frames = points;
    }

    let passed = missing_asset_count == 0
        && visible_script_text_overlay_frames == 0
        && empty_frames == 0;
    (
        passed,
        json!({
            "missingAssetCount": missing_asset_count,
            "visibleScriptTextOverlayFrames": visible_script_text_overlay_frames,
            "emptyFrames": empty_frames,
            "sampledFrames": points
        }),
    )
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

#[cfg(test)]
mod tests {
    use super::{max_static_span_sec, motion_animations_count};
    use crate::editing_studio::{Composition, CompositionAsset, CompositionAssetKind, VideoClip};

    #[test]
    fn motion_craft_30fps_video_clip_passes_max_static_span_without_artificial_split() {
        let mut comp = Composition::blank("proj_mc_span", "MC Span");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "a_mc_hook".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "kinetic_stat_hero_hook.mp4".to_owned(),
            path: "medias/00000020/01_sources/motion_craft/kinetic_stat_hero_hook.mp4".to_owned(),
            sha256: "m".repeat(64),
            duration_us: 7_370_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "mc_hook_1".to_owned(),
            asset_id: "a_mc_hook".to_owned(),
            track_id,
            start_us: 0,
            duration_us: 7_370_000,
            source_in_us: 0,
        });

        let span = max_static_span_sec(&comp).expect("span");
        assert!(
            span <= 2.5,
            "une vidéo Motion Craft 30 fps ne doit pas exiger de split artificiel (got {span}s)"
        );
        assert_eq!(motion_animations_count(&comp), 1);
    }
}
