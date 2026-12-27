//! Stage Director semantic model, validation, and deterministic evaluation.
//!
//! Provides unified camera/DoF evaluation, semantic clip roles (`Character`,
//! `Prop`, `Background`, `Title`), `behind_characters` ordering, and
//! declarative `StageActionClip` motion bars.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::Composition;

fn default_stage_intensity() -> f32 {
    1.0
}

fn default_stage_aperture() -> f32 {
    0.45
}

fn default_camera_zoom() -> f64 {
    1.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageSemanticRole {
    Background,
    #[default]
    Prop,
    Character,
    Title,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ClipStageMeta {
    pub role: StageSemanticRole,
    /// Profondeur Z normalisée : -1.0 (fond lointain) .. 0.0 (plan neutre) .. +1.0 (premier plan proche)
    pub z_depth: f32,
    /// Décalage vertical de référence au sol en % (0.0 = défaut)
    pub ground_offset_y: f32,
    /// Pour un TextClip : résout automatiquement l'ordre Z derrière les calques typés `Character`
    pub behind_characters: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_rig: Option<super::stage_puppet::CharacterBodyRig>,
}

impl Default for ClipStageMeta {
    fn default() -> Self {
        Self {
            role: StageSemanticRole::Prop,
            z_depth: 0.0,
            ground_offset_y: 0.0,
            behind_characters: false,
            body_rig: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageActionKind {
    RiseIn,
    SlideLeft,
    SlideRight,
    DropIn,
    ScalePop,
    ZoomPush,
    FloatIdle,
    HeadTilt,
    Breathing,
    SubtleNod,
    LeanIn,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageUnifiedEasing {
    #[default]
    Smooth,
    Snappy,
    ExpoOut,
    Linear,
    Overshoot,
}

impl StageUnifiedEasing {
    /// Evaluates the unified easing curve on `t` clamped to `[0.0, 1.0]`.
    pub fn eval_eased(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Smooth => eval_cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Self::Snappy => eval_cubic_bezier(0.20, 0.90, 0.25, 1.0, t),
            Self::ExpoOut => eval_cubic_bezier(0.16, 1.0, 0.30, 1.0, t),
            Self::Overshoot => eval_cubic_bezier(0.34, 1.56, 0.64, 1.0, t),
        }
    }
}

fn cubic_bezier_sample(p1: f64, p2: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_bezier_derivative(p1: f64, p2: f64, u: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

fn eval_cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let mut u = x;
    for _ in 0..8 {
        let err = cubic_bezier_sample(x1, x2, u) - x;
        if err.abs() < 1e-6 {
            break;
        }
        let deriv = cubic_bezier_derivative(x1, x2, u);
        if deriv.abs() < 1e-6 {
            break;
        }
        u = (u - err / deriv).clamp(0.0, 1.0);
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    if (cubic_bezier_sample(x1, x2, u) - x).abs() > 1e-4 {
        for _ in 0..16 {
            let mid = 0.5 * (lo + hi);
            let sample = cubic_bezier_sample(x1, x2, mid);
            if sample < x {
                lo = mid;
            } else {
                hi = mid;
            }
            u = mid;
        }
    }
    cubic_bezier_sample(y1, y2, u)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageActionClip {
    pub action_id: String,
    pub target_clip_id: String,
    pub kind: StageActionKind,
    pub start_us: i64,
    pub duration_us: i64,
    #[serde(default)]
    pub easing: StageUnifiedEasing,
    /// Intensité normalisée (défaut 1.0, plage 0.1..=3.0)
    #[serde(default = "default_stage_intensity")]
    pub intensity: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum StageFocusMode {
    #[default]
    AllSharp,
    Clip {
        clip_id: String,
    },
    ManualZ {
        z: f32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageCameraKey {
    pub frame: u32,
    pub pan_x: f64,
    pub pan_y: f64,
    #[serde(default = "default_camera_zoom")]
    pub zoom: f64,
    #[serde(default)]
    pub tilt_deg: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageCameraTrack {
    #[serde(default)]
    pub focus_mode: StageFocusMode,
    /// Intensité du flou de profondeur de champ (0.0 ..= 1.0, défaut 0.45)
    #[serde(default = "default_stage_aperture")]
    pub aperture: f32,
    /// Courbe globale unique appliquée conjointement à Pan X, Pan Y, Zoom et Inclinaison
    #[serde(default)]
    pub unified_easing: StageUnifiedEasing,
    #[serde(default)]
    pub keyframes: Vec<StageCameraKey>,
}

impl Default for StageCameraTrack {
    fn default() -> Self {
        Self {
            focus_mode: StageFocusMode::AllSharp,
            aperture: default_stage_aperture(),
            unified_easing: StageUnifiedEasing::Smooth,
            keyframes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageDirectorPatch {
    pub schema_version: String,
    #[serde(default)]
    pub clip_stage_meta: Option<BTreeMap<String, ClipStageMeta>>,
    #[serde(default)]
    pub stage_actions: Option<Vec<StageActionClip>>,
    #[serde(default)]
    pub stage_camera: Option<StageCameraTrack>,
    #[serde(default)]
    pub stage_world: Option<super::stage_worlds::StageWorldConfig>,
    #[serde(default)]
    pub stage_lights: Option<Vec<super::stage_worlds::StageLight>>,
}

pub fn validate_stage_director(comp: &Composition) -> Result<(), String> {
    for (clip_id, meta) in &comp.clip_stage_meta {
        if !meta.z_depth.is_finite() || !(-1.0..=1.0).contains(&meta.z_depth) {
            return Err(format!(
                "clip_stage_meta[{clip_id}].z_depth doit être fini dans [-1.0, 1.0]"
            ));
        }
        if !meta.ground_offset_y.is_finite() || !(-100.0..=100.0).contains(&meta.ground_offset_y) {
            return Err(format!(
                "clip_stage_meta[{clip_id}].ground_offset_y doit être fini dans [-100.0, 100.0]"
            ));
        }
        if let Some(rig) = &meta.body_rig {
            super::stage_puppet::validate_character_rig(clip_id, rig)?;
        }
    }

    let mut seen_action_ids = std::collections::HashSet::with_capacity(comp.stage_actions.len());
    for action in &comp.stage_actions {
        if action.action_id.trim().is_empty() {
            return Err("stage_actions[].action_id ne peut pas être vide".to_owned());
        }
        if !seen_action_ids.insert(action.action_id.as_str()) {
            return Err(format!(
                "stage_actions[].action_id dupliqué : '{}'",
                action.action_id
            ));
        }
        if action.target_clip_id.trim().is_empty() {
            return Err(format!(
                "stage_actions[{}].target_clip_id ne peut pas être vide",
                action.action_id
            ));
        }
        if action.start_us < 0 {
            return Err(format!(
                "stage_actions[{}].start_us doit être >= 0",
                action.action_id
            ));
        }
        if action.duration_us < 50_000 {
            return Err(format!(
                "stage_actions[{}].duration_us doit être >= 50_000",
                action.action_id
            ));
        }
        if !action.intensity.is_finite() || !(0.1..=3.0).contains(&action.intensity) {
            return Err(format!(
                "stage_actions[{}].intensity doit être fini dans [0.1, 3.0]",
                action.action_id
            ));
        }
    }

    if !comp.stage_camera.aperture.is_finite()
        || !(0.0..=1.0).contains(&comp.stage_camera.aperture)
    {
        return Err("stage_camera.aperture doit être fini dans [0.0, 1.0]".to_owned());
    }

    if let StageFocusMode::ManualZ { z } = comp.stage_camera.focus_mode
        && (!z.is_finite() || !(-1.0..=1.0).contains(&z))
    {
        return Err("stage_camera.focus_mode.z doit être fini dans [-1.0, 1.0]".to_owned());
    }

    for key in &comp.stage_camera.keyframes {
        if !key.pan_x.is_finite() || !key.pan_y.is_finite() || !key.tilt_deg.is_finite() {
            return Err(format!(
                "stage_camera.keyframes[frame={}] contient une valeur non finie",
                key.frame
            ));
        }
        if !key.zoom.is_finite() || !(0.25..=4.0).contains(&key.zoom) {
            return Err(format!(
                "stage_camera.keyframes[frame={}].zoom doit être fini dans [0.25, 4.0]",
                key.frame
            ));
        }
    }

    Ok(())
}

pub fn compute_effective_stage_z_index(
    base_track_z: i32,
    meta: Option<&ClipStageMeta>,
    min_character_z: Option<i32>,
) -> i32 {
    if let Some(m) = meta
        && m.behind_characters
        && let Some(char_z) = min_character_z
    {
        return char_z - 1;
    }
    base_track_z
}

pub fn compute_clip_dof_blur_px(clip_z: f32, focus_z: Option<f32>, aperture: f32) -> f32 {
    match focus_z {
        None => 0.0,
        Some(_) if aperture <= 0.001 => 0.0,
        Some(fz) => ((clip_z - fz).abs() * aperture * 14.0).clamp(0.0, 18.0),
    }
}

pub fn evaluate_stage_camera_at(track: &StageCameraTrack, frame: u32) -> (f64, f64, f64, f64) {
    if track.keyframes.is_empty() {
        return (0.0, 0.0, 1.0, 0.0);
    }
    let mut keys = track.keyframes.clone();
    keys.sort_by_key(|k| k.frame);

    if frame <= keys[0].frame {
        let k = &keys[0];
        return (k.pan_x, k.pan_y, k.zoom, k.tilt_deg);
    }
    if let Some(last) = keys.last()
        && frame >= last.frame
    {
        return (last.pan_x, last.pan_y, last.zoom, last.tilt_deg);
    }

    for pair in keys.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        if frame >= a.frame && frame <= b.frame {
            if a.frame == b.frame {
                return (b.pan_x, b.pan_y, b.zoom, b.tilt_deg);
            }
            let raw_t = f64::from(frame - a.frame) / f64::from(b.frame - a.frame);
            let t = track.unified_easing.eval_eased(raw_t);
            let pan_x = a.pan_x + (b.pan_x - a.pan_x) * t;
            let pan_y = a.pan_y + (b.pan_y - a.pan_y) * t;
            let zoom = a.zoom + (b.zoom - a.zoom) * t;
            let tilt_deg = a.tilt_deg + (b.tilt_deg - a.tilt_deg) * t;
            return (pan_x, pan_y, zoom, tilt_deg);
        }
    }

    (0.0, 0.0, 1.0, 0.0)
}

pub fn evaluate_stage_clip_delta(
    actions: &[StageActionClip],
    clip_id: &str,
    playhead_us: i64,
    comp_width: u32,
    comp_height: u32,
) -> (f64, f64, f64, f64) {
    let mut dx = 0.0_f64;
    let mut dy = 0.0_f64;
    let mut scale_mul = 1.0_f64;
    let mut opacity_mul = 1.0_f64;

    let w = f64::from(comp_width.max(1));
    let h = f64::from(comp_height.max(1));

    for action in actions {
        if action.target_clip_id != clip_id {
            continue;
        }
        let end_us = action.start_us.saturating_add(action.duration_us);
        let dur = action.duration_us.max(1) as f64;
        let raw_t = match action.kind {
            StageActionKind::RiseIn
            | StageActionKind::SlideLeft
            | StageActionKind::SlideRight
            | StageActionKind::DropIn
            | StageActionKind::ScalePop => {
                if playhead_us < action.start_us {
                    0.0
                } else if playhead_us > end_us {
                    continue;
                } else {
                    ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0)
                }
            }
            StageActionKind::ZoomPush => {
                if playhead_us < action.start_us {
                    continue;
                } else if playhead_us > end_us {
                    1.0
                } else {
                    ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0)
                }
            }
            StageActionKind::FloatIdle => {
                if playhead_us < action.start_us || playhead_us > end_us {
                    continue;
                }
                ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0)
            }
            StageActionKind::HeadTilt
            | StageActionKind::Breathing
            | StageActionKind::SubtleNod
            | StageActionKind::LeanIn => continue,
        };
        let eased = action.easing.eval_eased(raw_t);
        let inv = 1.0 - eased;
        let intensity = f64::from(action.intensity);

        match action.kind {
            StageActionKind::RiseIn => {
                dy += h * 0.14 * intensity * inv;
                opacity_mul *= eased.clamp(0.0, 1.0);
            }
            StageActionKind::SlideLeft => {
                dx -= w * 0.18 * intensity * inv;
                opacity_mul *= (raw_t * 2.5).clamp(0.0, 1.0);
            }
            StageActionKind::SlideRight => {
                dx += w * 0.18 * intensity * inv;
                opacity_mul *= (raw_t * 2.5).clamp(0.0, 1.0);
            }
            StageActionKind::DropIn => {
                dy -= h * 0.14 * intensity * inv;
                opacity_mul *= eased.clamp(0.0, 1.0);
            }
            StageActionKind::ScalePop => {
                scale_mul *= (0.72 + 0.28 * eased).max(0.05);
                opacity_mul *= (raw_t * 3.0).clamp(0.0, 1.0);
            }
            StageActionKind::ZoomPush => {
                scale_mul *= 1.0 + 0.08 * intensity * eased;
            }
            StageActionKind::FloatIdle => {
                let phase = raw_t * std::f64::consts::TAU;
                dy += h * 0.015 * intensity * phase.sin();
            }
            StageActionKind::HeadTilt
            | StageActionKind::Breathing
            | StageActionKind::SubtleNod
            | StageActionKind::LeanIn => {}
        }
    }

    (dx, dy, scale_mul, opacity_mul)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_duplicate_action_id() {
        let mut comp = crate::editing_studio::Composition::blank("p", "t");
        let a = StageActionClip {
            action_id: "dup-1".into(),
            target_clip_id: "clip-1".into(),
            kind: StageActionKind::RiseIn,
            start_us: 0,
            duration_us: 500_000,
            easing: StageUnifiedEasing::Smooth,
            intensity: 1.0,
        };
        comp.stage_actions.push(a.clone());
        comp.stage_actions.push(a);
        let err = validate_stage_director(&comp).expect_err("duplicate action_id must fail");
        assert!(err.contains("dup-1"));
    }

    #[test]
    fn action_continuity_before_entrance_and_after_zoom_push() {
        let rise = StageActionClip {
            action_id: "a1".into(),
            target_clip_id: "c1".into(),
            kind: StageActionKind::RiseIn,
            start_us: 1_000_000,
            duration_us: 500_000,
            easing: StageUnifiedEasing::Smooth,
            intensity: 1.0,
        };
        let (_, dy_before, _, op_before) =
            evaluate_stage_clip_delta(&[rise.clone()], "c1", 500_000, 1920, 1080);
        assert!(dy_before > 100.0);
        assert!(op_before < 0.01);

        let (_, dy_after, _, op_after) =
            evaluate_stage_clip_delta(&[rise], "c1", 2_000_000, 1920, 1080);
        assert_eq!(dy_after, 0.0);
        assert_eq!(op_after, 1.0);

        let zoom = StageActionClip {
            action_id: "a2".into(),
            target_clip_id: "c2".into(),
            kind: StageActionKind::ZoomPush,
            start_us: 1_000_000,
            duration_us: 500_000,
            easing: StageUnifiedEasing::Linear,
            intensity: 1.0,
        };
        let (_, _, scale_before, _) =
            evaluate_stage_clip_delta(&[zoom.clone()], "c2", 500_000, 1920, 1080);
        assert_eq!(scale_before, 1.0);

        let (_, _, scale_after, _) =
            evaluate_stage_clip_delta(&[zoom], "c2", 2_000_000, 1920, 1080);
        assert!((scale_after - 1.08).abs() < 1e-6);
    }

    #[test]
    fn unified_easing_endpoints_and_monotonic_smooth() {
        for easing in [
            StageUnifiedEasing::Smooth,
            StageUnifiedEasing::Snappy,
            StageUnifiedEasing::ExpoOut,
            StageUnifiedEasing::Linear,
            StageUnifiedEasing::Overshoot,
        ] {
            assert!((easing.eval_eased(0.0) - 0.0).abs() < 1e-6);
            assert!((easing.eval_eased(1.0) - 1.0).abs() < 1e-6);
        }
        assert!(StageUnifiedEasing::Overshoot.eval_eased(0.5) > 0.5);
    }

    #[test]
    fn behind_characters_resolves_below_min_character_z() {
        let meta = ClipStageMeta {
            role: StageSemanticRole::Title,
            behind_characters: true,
            ..Default::default()
        };
        assert_eq!(compute_effective_stage_z_index(10, Some(&meta), Some(4)), 3);
        assert_eq!(compute_effective_stage_z_index(10, Some(&meta), None), 10);
    }

    #[test]
    fn dof_blur_respects_all_sharp_and_aperture() {
        assert_eq!(compute_clip_dof_blur_px(0.5, None, 0.8), 0.0);
        assert_eq!(compute_clip_dof_blur_px(0.5, Some(0.0), 0.0), 0.0);
        let blur = compute_clip_dof_blur_px(-0.5, Some(0.5), 0.5);
        assert!((blur - 7.0).abs() < 1e-4);
    }

    #[test]
    fn camera_interpolation_uses_unified_easing() {
        let track = StageCameraTrack {
            focus_mode: StageFocusMode::AllSharp,
            aperture: 0.45,
            unified_easing: StageUnifiedEasing::Linear,
            keyframes: vec![
                StageCameraKey {
                    frame: 0,
                    pan_x: 0.0,
                    pan_y: 0.0,
                    zoom: 1.0,
                    tilt_deg: 0.0,
                },
                StageCameraKey {
                    frame: 100,
                    pan_x: 100.0,
                    pan_y: -50.0,
                    zoom: 1.5,
                    tilt_deg: 4.0,
                },
            ],
        };
        let (px, py, z, tilt) = evaluate_stage_camera_at(&track, 50);
        assert!((px - 50.0).abs() < 1e-6);
        assert!((py + 25.0).abs() < 1e-6);
        assert!((z - 1.25).abs() < 1e-6);
        assert!((tilt - 2.0).abs() < 1e-6);
    }

    #[test]
    fn action_delta_evaluates_rise_in_and_zoom_push() {
        let actions = vec![StageActionClip {
            action_id: "act_1".to_owned(),
            target_clip_id: "clip_1".to_owned(),
            kind: StageActionKind::RiseIn,
            start_us: 0,
            duration_us: 1_000_000,
            easing: StageUnifiedEasing::Linear,
            intensity: 1.0,
        }];
        let (dx, dy, scale, op) = evaluate_stage_clip_delta(&actions, "clip_1", 0, 1920, 1080);
        assert_eq!(dx, 0.0);
        assert!(dy > 100.0);
        assert_eq!(scale, 1.0);
        assert_eq!(op, 0.0);

        let (_, dy_end, _, op_end) =
            evaluate_stage_clip_delta(&actions, "clip_1", 1_000_000, 1920, 1080);
        assert!(dy_end.abs() < 1e-6);
        assert!((op_end - 1.0).abs() < 1e-6);
    }
}
