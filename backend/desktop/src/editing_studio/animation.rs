use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::composition::Composition;

pub const MAX_COMPOSITION_KEYFRAMES: usize = 100_000;
const MAX_BEZIER_Y_HANDLE: f64 = 8.0;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AnimationProperty {
    PositionX,
    PositionY,
    ScaleX,
    ScaleY,
    RotationDegrees,
    Opacity,
}

impl AnimationProperty {
    pub fn label(self) -> &'static str {
        match self {
            Self::PositionX => "Position X",
            Self::PositionY => "Position Y",
            Self::ScaleX => "Échelle X",
            Self::ScaleY => "Échelle Y",
            Self::RotationDegrees => "Rotation",
            Self::Opacity => "Opacité",
        }
    }

    pub fn default_value(self) -> f64 {
        match self {
            Self::ScaleX | Self::ScaleY | Self::Opacity => 1.0,
            Self::PositionX | Self::PositionY | Self::RotationDegrees => 0.0,
        }
    }

    pub fn is_valid_value(self, value: f64, width: u32, height: u32) -> bool {
        if !value.is_finite() {
            return false;
        }
        match self {
            Self::PositionX => value.abs() <= f64::from(width.max(1)) * 8.0,
            Self::PositionY => value.abs() <= f64::from(height.max(1)) * 8.0,
            Self::ScaleX | Self::ScaleY => (0.0..=20.0).contains(&value),
            Self::RotationDegrees => (-36_000.0..=36_000.0).contains(&value),
            Self::Opacity => (0.0..=1.0).contains(&value),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeyframeInterpolation {
    Hold,
    Linear,
    CubicBezier { x1: f64, y1: f64, x2: f64, y2: f64 },
}

impl Default for KeyframeInterpolation {
    fn default() -> Self {
        Self::Linear
    }
}

impl KeyframeInterpolation {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Hold | Self::Linear => Ok(()),
            Self::CubicBezier { x1, y1, x2, y2 }
                if [*x1, *y1, *x2, *y2].iter().all(|value| value.is_finite())
                    && (0.0..=1.0).contains(x1)
                    && (0.0..=1.0).contains(x2)
                    && (-MAX_BEZIER_Y_HANDLE..=MAX_BEZIER_Y_HANDLE).contains(y1)
                    && (-MAX_BEZIER_Y_HANDLE..=MAX_BEZIER_Y_HANDLE).contains(y2) =>
            {
                Ok(())
            }
            Self::CubicBezier { .. } => {
                Err("Les poignées Bézier exigent x1/x2 entre 0 et 1 et y1/y2 entre -8 et 8.".into())
            }
        }
    }

    pub fn progress(&self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Hold => 0.0,
            Self::Linear => t,
            Self::CubicBezier { x1, y1, x2, y2 } => {
                let parameter = bezier_parameter_for_x(t, *x1, *x2);
                cubic_bezier(parameter, 0.0, *y1, *y2, 1.0)
            }
        }
    }

    fn remaining_after(&self, progress: f64) -> Self {
        match self {
            Self::Hold => Self::Hold,
            Self::Linear => Self::Linear,
            Self::CubicBezier { x1, y1, x2, y2 } => {
                let progress = progress.clamp(0.0, 1.0);
                if progress <= 0.0 {
                    return self.clone();
                }
                if progress >= 1.0 {
                    return Self::Linear;
                }
                let t = bezier_parameter_for_x(progress, *x1, *x2);
                let p0 = (0.0, 0.0);
                let p1 = (*x1, *y1);
                let p2 = (*x2, *y2);
                let p3 = (1.0, 1.0);
                let q0 = lerp_point(p0, p1, t);
                let q1 = lerp_point(p1, p2, t);
                let q2 = lerp_point(p2, p3, t);
                let r0 = lerp_point(q0, q1, t);
                let r1 = lerp_point(q1, q2, t);
                let start = lerp_point(r0, r1, t);
                let x_span = 1.0 - start.0;
                let y_span = 1.0 - start.1;
                if x_span <= f64::EPSILON || y_span.abs() <= f64::EPSILON {
                    return Self::Linear;
                }
                let next = Self::CubicBezier {
                    x1: ((r1.0 - start.0) / x_span).clamp(0.0, 1.0),
                    y1: ((r1.1 - start.1) / y_span)
                        .clamp(-MAX_BEZIER_Y_HANDLE, MAX_BEZIER_Y_HANDLE),
                    x2: ((q2.0 - start.0) / x_span).clamp(0.0, 1.0),
                    y2: ((q2.1 - start.1) / y_span)
                        .clamp(-MAX_BEZIER_Y_HANDLE, MAX_BEZIER_Y_HANDLE),
                };
                if next.validate().is_ok() {
                    next
                } else {
                    Self::Linear
                }
            }
        }
    }

    fn preceding_before(&self, progress: f64) -> Self {
        match self {
            Self::Hold => Self::Hold,
            Self::Linear => Self::Linear,
            Self::CubicBezier { x1, y1, x2, y2 } => {
                let progress = progress.clamp(0.0, 1.0);
                if progress <= 0.0 {
                    return Self::Linear;
                }
                if progress >= 1.0 {
                    return self.clone();
                }
                let t = bezier_parameter_for_x(progress, *x1, *x2);
                let p0 = (0.0, 0.0);
                let p1 = (*x1, *y1);
                let p2 = (*x2, *y2);
                let p3 = (1.0, 1.0);
                let q0 = lerp_point(p0, p1, t);
                let q1 = lerp_point(p1, p2, t);
                let q2 = lerp_point(p2, p3, t);
                let r0 = lerp_point(q0, q1, t);
                let r1 = lerp_point(q1, q2, t);
                let end = lerp_point(r0, r1, t);
                if end.0 <= f64::EPSILON || end.1.abs() <= f64::EPSILON {
                    return Self::Linear;
                }
                let previous = Self::CubicBezier {
                    x1: (q0.0 / end.0).clamp(0.0, 1.0),
                    y1: (q0.1 / end.1).clamp(-MAX_BEZIER_Y_HANDLE, MAX_BEZIER_Y_HANDLE),
                    x2: (r0.0 / end.0).clamp(0.0, 1.0),
                    y2: (r0.1 / end.1).clamp(-MAX_BEZIER_Y_HANDLE, MAX_BEZIER_Y_HANDLE),
                };
                if previous.validate().is_ok() {
                    previous
                } else {
                    Self::Linear
                }
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CompositionKeyframe {
    pub keyframe_id: String,
    pub clip_id: String,
    pub property: AnimationProperty,
    /// Zero-based composition-frame offset from the beginning of the clip.
    pub frame: u32,
    pub value: f64,
    #[serde(default)]
    pub interpolation: KeyframeInterpolation,
}

pub fn evaluate_property(
    composition: &Composition,
    clip_id: &str,
    property: AnimationProperty,
    local_time_us: i64,
) -> f64 {
    let frame = frame_at_time_us(composition, local_time_us);
    evaluate_property_at_frame(composition, clip_id, property, frame)
}

fn evaluate_property_at_frame(
    composition: &Composition,
    clip_id: &str,
    property: AnimationProperty,
    frame: f64,
) -> f64 {
    let mut keys = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id && key.property == property)
        .collect::<Vec<_>>();
    if keys.is_empty() {
        return property.default_value();
    }
    keys.sort_by_key(|key| key.frame);
    if frame <= f64::from(keys[0].frame) {
        return keys[0].value;
    }
    if frame >= f64::from(keys[keys.len() - 1].frame) {
        return keys[keys.len() - 1].value;
    }
    for pair in keys.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if frame < f64::from(right.frame) {
            let span = f64::from(right.frame - left.frame).max(1.0);
            let progress = (frame - f64::from(left.frame)) / span;
            let eased = left.interpolation.progress(progress);
            return left.value + (right.value - left.value) * eased;
        }
    }
    keys[keys.len() - 1].value
}

pub fn validate_keyframes(composition: &Composition) -> Result<(), String> {
    if composition.keyframes.len() > MAX_COMPOSITION_KEYFRAMES {
        return Err(format!(
            "Une composition ne peut pas dépasser {MAX_COMPOSITION_KEYFRAMES} images clés."
        ));
    }

    let mut ids = HashSet::with_capacity(composition.keyframes.len());
    let mut positions = HashSet::with_capacity(composition.keyframes.len());
    for key in &composition.keyframes {
        if key.keyframe_id.trim().is_empty() || !ids.insert(key.keyframe_id.as_str()) {
            return Err("Chaque image clé doit conserver un identifiant unique.".into());
        }
        let Some((duration_us, is_audio)) = clip_animation_range(composition, &key.clip_id) else {
            return Err("Une image clé référence un clip absent de cette composition.".into());
        };
        if is_audio {
            return Err(
                "Les propriétés animées de cette version s’appliquent aux calques visuels.".into(),
            );
        }
        let frame_time_us = frame_to_us(composition, key.frame);
        if frame_time_us >= duration_us {
            return Err("Une image clé doit rester à l’intérieur de la durée de son clip.".into());
        }
        if !key
            .property
            .is_valid_value(key.value, composition.width, composition.height)
        {
            return Err(format!(
                "La valeur animée de « {} » est invalide.",
                key.property.label()
            ));
        }
        key.interpolation.validate()?;
        if !positions.insert((key.clip_id.as_str(), key.property, key.frame)) {
            return Err("Un clip ne peut avoir qu’une clé par propriété et par image.".into());
        }
    }
    Ok(())
}

pub fn prune_keyframes_for_clip(composition: &mut Composition, clip_id: &str) {
    let Some((duration_us, _)) = clip_animation_range(composition, clip_id) else {
        composition.keyframes.retain(|key| key.clip_id != clip_id);
        return;
    };
    let properties = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id)
        .map(|key| key.property)
        .collect::<HashSet<_>>();
    let max_frame = max_keyframe_frame(composition, duration_us);
    for property in properties {
        let original = composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == clip_id && key.property == property)
            .cloned()
            .collect::<Vec<_>>();
        if original
            .iter()
            .all(|key| frame_to_us(composition, key.frame) < duration_us)
        {
            continue;
        }
        let has_in_range_key = original
            .iter()
            .any(|key| frame_to_us(composition, key.frame) < duration_us);
        let boundary_frame = if has_in_range_key { max_frame } else { 0 };
        let boundary_time_us = frame_to_us(composition, boundary_frame);
        let boundary_value = evaluate_property(composition, clip_id, property, boundary_time_us);
        let out_of_range_ids = original
            .iter()
            .filter(|key| frame_to_us(composition, key.frame) >= duration_us)
            .map(|key| key.keyframe_id.as_str())
            .collect::<HashSet<_>>();
        composition
            .keyframes
            .retain(|key| !out_of_range_ids.contains(key.keyframe_id.as_str()));
        if !composition.keyframes.iter().any(|key| {
            key.clip_id == clip_id && key.property == property && key.frame == boundary_frame
        }) {
            composition.keyframes.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip_id.to_owned(),
                property,
                frame: boundary_frame,
                value: boundary_value,
                interpolation: KeyframeInterpolation::Linear,
            });
        }
    }
}

pub fn split_keyframes(
    composition: &mut Composition,
    clip_id: &str,
    new_clip_id: &str,
    split_offset_us: i64,
) {
    let split_offset_us = split_offset_us.max(0);
    let properties = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id)
        .map(|key| key.property)
        .collect::<HashSet<_>>();
    let mut moved = Vec::new();
    let mut boundary = Vec::new();
    for property in properties {
        let mut keys = composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == clip_id && key.property == property)
            .cloned()
            .collect::<Vec<_>>();
        keys.sort_by_key(|key| key.frame);
        let has_exact = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) == split_offset_us);
        let has_prior = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) < split_offset_us);
        let has_after = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) >= split_offset_us);
        let suffix_boundary = (has_prior && !has_exact).then(|| {
            (
                evaluate_property(composition, clip_id, property, split_offset_us),
                interpolation_after_frame(
                    composition,
                    clip_id,
                    property,
                    frame_at_time_us(composition, split_offset_us),
                ),
            )
        });
        if has_prior && has_after {
            let boundary_frame = max_keyframe_frame(composition, split_offset_us);
            let previous_frame = keys
                .iter()
                .filter(|key| frame_to_us(composition, key.frame) < split_offset_us)
                .map(|key| key.frame)
                .max();
            if previous_frame.is_none_or(|frame| frame < boundary_frame) {
                let boundary_value = evaluate_property_at_frame(
                    composition,
                    clip_id,
                    property,
                    f64::from(boundary_frame),
                );
                let previous_interpolation =
                    interpolation_before_frame(composition, clip_id, property, boundary_frame);
                if let Some(previous_frame) = previous_frame
                    && let Some(previous_keyframe) = composition.keyframes.iter_mut().find(|key| {
                        key.clip_id == clip_id
                            && key.property == property
                            && key.frame == previous_frame
                    })
                {
                    previous_keyframe.interpolation = previous_interpolation;
                }
                boundary.push(CompositionKeyframe {
                    keyframe_id: uuid::Uuid::new_v4().to_string(),
                    clip_id: clip_id.to_owned(),
                    property,
                    frame: boundary_frame,
                    value: boundary_value,
                    interpolation: KeyframeInterpolation::Linear,
                });
            }
        }
        if let Some((boundary_value, interpolation)) = suffix_boundary {
            boundary.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: new_clip_id.to_owned(),
                property,
                frame: 0,
                value: boundary_value,
                interpolation,
            });
        }
        if !has_prior
            && let Some(first_after) = keys
                .iter()
                .find(|key| frame_to_us(composition, key.frame) >= split_offset_us)
        {
            boundary.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip_id.to_owned(),
                property,
                frame: 0,
                value: first_after.value,
                interpolation: KeyframeInterpolation::Linear,
            });
        }

        let mut last_frame: Option<u32> = None;
        let minimum_frame = if has_prior && !has_exact { 1 } else { 0 };
        for mut key in keys
            .into_iter()
            .filter(|key| frame_to_us(composition, key.frame) >= split_offset_us)
        {
            let local_time_us = frame_to_us(composition, key.frame).saturating_sub(split_offset_us);
            let mut local_frame = us_to_frame(composition, local_time_us).max(minimum_frame);
            if let Some(previous) = last_frame {
                local_frame = local_frame.max(previous.saturating_add(1));
            }
            key.keyframe_id = uuid::Uuid::new_v4().to_string();
            key.clip_id = new_clip_id.to_owned();
            key.frame = local_frame;
            last_frame = Some(local_frame);
            moved.push(key);
        }
    }
    let retained_ids = composition
        .keyframes
        .iter()
        .filter(|key| {
            key.clip_id != clip_id || frame_to_us(composition, key.frame) < split_offset_us
        })
        .map(|key| key.keyframe_id.clone())
        .collect::<HashSet<_>>();
    composition
        .keyframes
        .retain(|key| retained_ids.contains(&key.keyframe_id));
    composition.keyframes.extend(moved);
    composition.keyframes.extend(boundary);
}

pub fn rebase_keyframes_for_clip(
    composition: &mut Composition,
    clip_id: &str,
    removed_prefix_us: i64,
) {
    let removed_prefix_us = removed_prefix_us.max(0);
    if removed_prefix_us == 0 {
        return;
    }
    let properties = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id)
        .map(|key| key.property)
        .collect::<HashSet<_>>();
    for property in properties {
        let mut keys = composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == clip_id && key.property == property)
            .cloned()
            .collect::<Vec<_>>();
        keys.sort_by_key(|key| key.frame);
        let has_prior = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) < removed_prefix_us);
        let has_exact = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) == removed_prefix_us);
        let boundary_value = evaluate_property(composition, clip_id, property, removed_prefix_us);
        let mut rebased = Vec::new();
        let minimum_frame = if has_prior && !has_exact { 1 } else { 0 };
        let mut last_frame: Option<u32> = None;
        for mut key in keys
            .iter()
            .filter(|key| frame_to_us(composition, key.frame) >= removed_prefix_us)
            .cloned()
        {
            let local_time_us =
                frame_to_us(composition, key.frame).saturating_sub(removed_prefix_us);
            let mut local_frame = us_to_frame(composition, local_time_us).max(minimum_frame);
            if let Some(previous) = last_frame {
                local_frame = local_frame.max(previous.saturating_add(1));
            }
            key.frame = local_frame;
            last_frame = Some(local_frame);
            rebased.push(key);
        }
        if has_prior && !has_exact {
            rebased.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip_id.to_owned(),
                property,
                frame: 0,
                value: boundary_value,
                interpolation: interpolation_after_frame(
                    composition,
                    clip_id,
                    property,
                    frame_at_time_us(composition, removed_prefix_us),
                ),
            });
        }
        composition
            .keyframes
            .retain(|key| key.clip_id != clip_id || key.property != property);
        composition.keyframes.extend(rebased);
    }
}

/// Copies a clip's animation onto another visual clip, rebasing the source
/// animation after an optional removed prefix. This is used when a compound
/// quiz is unpacked into independent, but linked, visual layers.
pub fn duplicate_keyframes_for_clip(
    composition: &mut Composition,
    source_clip_id: &str,
    target_clip_id: &str,
    removed_prefix_us: i64,
) {
    let removed_prefix_us = removed_prefix_us.max(0);
    let properties = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == source_clip_id)
        .map(|key| key.property)
        .collect::<HashSet<_>>();

    for property in properties {
        let mut keys = composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == source_clip_id && key.property == property)
            .cloned()
            .collect::<Vec<_>>();
        keys.sort_by_key(|key| key.frame);
        let has_prior = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) < removed_prefix_us);
        let has_exact = keys
            .iter()
            .any(|key| frame_to_us(composition, key.frame) == removed_prefix_us);
        let boundary_value =
            evaluate_property(composition, source_clip_id, property, removed_prefix_us);
        let mut rebased = Vec::new();
        let minimum_frame = if has_prior && !has_exact { 1 } else { 0 };
        let mut last_frame: Option<u32> = None;
        for mut key in keys
            .into_iter()
            .filter(|key| frame_to_us(composition, key.frame) >= removed_prefix_us)
        {
            let local_time_us =
                frame_to_us(composition, key.frame).saturating_sub(removed_prefix_us);
            let mut local_frame = us_to_frame(composition, local_time_us).max(minimum_frame);
            if let Some(previous) = last_frame {
                local_frame = local_frame.max(previous.saturating_add(1));
            }
            key.keyframe_id = uuid::Uuid::new_v4().to_string();
            key.clip_id = target_clip_id.to_owned();
            key.frame = local_frame;
            last_frame = Some(local_frame);
            rebased.push(key);
        }
        if has_prior && !has_exact {
            rebased.push(CompositionKeyframe {
                keyframe_id: uuid::Uuid::new_v4().to_string(),
                clip_id: target_clip_id.to_owned(),
                property,
                frame: 0,
                value: boundary_value,
                interpolation: interpolation_after_frame(
                    composition,
                    source_clip_id,
                    property,
                    frame_at_time_us(composition, removed_prefix_us),
                ),
            });
        }
        composition.keyframes.extend(rebased);
    }
}

pub fn frame_to_us(composition: &Composition, frame: u32) -> i64 {
    let numerator = i128::from(frame) * 1_000_000 * i128::from(composition.fps_den.max(1));
    let denominator = i128::from(composition.fps_num.max(1));
    ((numerator + denominator / 2) / denominator).min(i128::from(i64::MAX)) as i64
}

fn frame_at_time_us(composition: &Composition, time_us: i64) -> f64 {
    time_us.max(0) as f64 * composition.fps_num.max(1) as f64
        / (1_000_000.0 * composition.fps_den.max(1) as f64)
}

pub fn max_keyframe_frame(composition: &Composition, duration_us: i64) -> u32 {
    if duration_us <= 0 {
        return 0;
    }
    let mut frame = us_to_frame(composition, duration_us.saturating_sub(1));
    while frame > 0 && frame_to_us(composition, frame) >= duration_us {
        frame -= 1;
    }
    while frame < u32::MAX {
        let next = frame + 1;
        if frame_to_us(composition, next) >= duration_us {
            break;
        }
        frame = next;
    }
    frame
}

pub fn us_to_frame(composition: &Composition, time_us: i64) -> u32 {
    let numerator = i128::from(time_us.max(0)) * i128::from(composition.fps_num);
    let denominator = 1_000_000_i128 * i128::from(composition.fps_den.max(1));
    ((numerator + denominator / 2) / denominator).min(i128::from(u32::MAX)) as u32
}

fn clip_animation_range(composition: &Composition, clip_id: &str) -> Option<(i64, bool)> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.duration_us, false))
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .graphic_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .quiz_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.duration_us, true))
        })
        .or_else(|| transform_group_range(composition, clip_id).map(|(_, d)| (d, false)))
}

pub fn transform_group_time_span(composition: &Composition, group_id: &str) -> Option<(i64, i64)> {
    let group = composition
        .transform_groups
        .iter()
        .find(|candidate| candidate.group_id == group_id)?;
    let mut min_start = i64::MAX;
    let mut max_end = i64::MIN;
    for member_id in &group.member_clip_ids {
        if let Some((start_us, duration_us, _)) = composition.clip_timing_on_track(member_id) {
            min_start = min_start.min(start_us);
            max_end = max_end.max(start_us.saturating_add(duration_us));
        }
    }
    (min_start < max_end).then_some((min_start, max_end))
}

fn transform_group_range(composition: &Composition, group_id: &str) -> Option<(i64, i64)> {
    let (start_us, end_us) = transform_group_time_span(composition, group_id)?;
    Some((start_us, end_us.saturating_sub(start_us)))
}

fn cubic_bezier(t: f64, p0: f64, p1: f64, p2: f64, p3: f64) -> f64 {
    let inverse = 1.0 - t;
    inverse.powi(3) * p0
        + 3.0 * inverse.powi(2) * t * p1
        + 3.0 * inverse * t.powi(2) * p2
        + t.powi(3) * p3
}

fn bezier_parameter_for_x(progress: f64, x1: f64, x2: f64) -> f64 {
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..32 {
        let middle = (low + high) * 0.5;
        if cubic_bezier(middle, 0.0, x1, x2, 1.0) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}

fn lerp_point(left: (f64, f64), right: (f64, f64), progress: f64) -> (f64, f64) {
    (
        left.0 + (right.0 - left.0) * progress,
        left.1 + (right.1 - left.1) * progress,
    )
}

fn interpolation_after_frame(
    composition: &Composition,
    clip_id: &str,
    property: AnimationProperty,
    boundary_frame: f64,
) -> KeyframeInterpolation {
    let mut keys = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id && key.property == property)
        .collect::<Vec<_>>();
    keys.sort_by_key(|key| key.frame);
    for pair in keys.windows(2) {
        let left_frame = f64::from(pair[0].frame);
        let right_frame = f64::from(pair[1].frame);
        if left_frame <= boundary_frame && boundary_frame < right_frame {
            let progress = (boundary_frame - left_frame) / (right_frame - left_frame).max(1.0);
            return pair[0].interpolation.remaining_after(progress);
        }
    }
    KeyframeInterpolation::Linear
}

fn interpolation_before_frame(
    composition: &Composition,
    clip_id: &str,
    property: AnimationProperty,
    boundary_frame: u32,
) -> KeyframeInterpolation {
    let mut keys = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id && key.property == property)
        .collect::<Vec<_>>();
    keys.sort_by_key(|key| key.frame);
    for pair in keys.windows(2) {
        if pair[0].frame < boundary_frame && boundary_frame < pair[1].frame {
            let progress = f64::from(boundary_frame - pair[0].frame)
                / f64::from((pair[1].frame - pair[0].frame).max(1));
            return pair[0].interpolation.preceding_before(progress);
        }
    }
    KeyframeInterpolation::Linear
}
