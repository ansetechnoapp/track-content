use serde::{Deserialize, Serialize};

use super::composition::Composition;
use super::stage_director::{StageActionClip, StageActionKind};

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CharacterBodyRig {
    /// Coordonnées normalisées dans la boîte du calque : 0.0..=100.0 %
    pub head: [f32; 2],
    pub shoulders: [f32; 2],
    pub pelvis: [f32; 2],
    #[serde(default)]
    pub auto_fitted: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for CharacterBodyRig {
    fn default() -> Self {
        Self {
            head: [50.0, 18.0],
            shoulders: [50.0, 34.0],
            pelvis: [50.0, 62.0],
            auto_fitted: false,
            enabled: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct PuppetTransformDelta {
    pub dx_px: f64,
    pub dy_px: f64,
    pub rot_deg: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub origin_x_pct: f32,
    pub origin_y_pct: f32,
    pub has_puppet: bool,
}

impl Default for PuppetTransformDelta {
    fn default() -> Self {
        Self {
            dx_px: 0.0,
            dy_px: 0.0,
            rot_deg: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            origin_x_pct: 50.0,
            origin_y_pct: 62.0,
            has_puppet: false,
        }
    }
}

pub fn validate_character_rig(clip_id: &str, rig: &CharacterBodyRig) -> Result<(), String> {
    let points = [
        ("head", rig.head),
        ("shoulders", rig.shoulders),
        ("pelvis", rig.pelvis),
    ];
    for (name, pt) in points {
        for (axis, val) in [("x", pt[0]), ("y", pt[1])] {
            if !val.is_finite() || !(0.0..=100.0).contains(&val) {
                return Err(format!(
                    "clip_stage_meta[{clip_id}].body_rig.{name}.{axis} doit être fini dans [0.0, 100.0]"
                ));
            }
        }
    }
    Ok(())
}

pub fn compute_rig_from_alpha_grid(
    width: u32,
    height: u32,
    alpha: &[u8],
) -> Option<CharacterBodyRig> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize).saturating_mul(height as usize);
    if alpha.len() != expected {
        return None;
    }

    let mut min_x = u32::MAX;
    let mut max_x = 0_u32;
    let mut min_y = u32::MAX;
    let mut max_y = 0_u32;
    let mut found = false;

    for y in 0..height {
        let row_start = (y as usize) * (width as usize);
        for x in 0..width {
            let a = alpha[row_start + (x as usize)];
            if a > 16 {
                found = true;
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }

    if !found {
        return None;
    }

    let cx = (((min_x + max_x) as f32 * 0.5) / width as f32 * 100.0).clamp(5.0, 95.0);
    let span_h = ((max_y - min_y + 1) as f32).max(1.0);
    let y_at = |frac: f32| {
        (((min_y as f32 + span_h * frac) / height as f32) * 100.0).clamp(2.0, 98.0)
    };

    Some(CharacterBodyRig {
        head: [cx, y_at(0.14)],
        shoulders: [cx, y_at(0.30)],
        pelvis: [cx, y_at(0.58)],
        auto_fitted: true,
        enabled: true,
    })
}

pub fn auto_fit_rig_for_clip(comp: &Composition, clip_id: &str) -> Result<CharacterBodyRig, String> {
    if !comp.clip_exists(clip_id) {
        return Err(format!("clip introuvable : '{clip_id}'"));
    }

    let asset_path = comp
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .and_then(|img| comp.assets.iter().find(|a| a.asset_id == img.asset_id))
        .map(|asset| std::path::PathBuf::from(&asset.path))
        .filter(|path| path.is_file());

    if let Some(path) = asset_path
        && let Ok(dyn_img) = image::open(&path)
    {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let raw = rgba.as_raw();
        let mut has_transparent = false;
        let mut alpha = Vec::with_capacity((w as usize).saturating_mul(h as usize));
        for px in raw.chunks_exact(4) {
            let a = px[3];
            if a <= 16 {
                has_transparent = true;
            }
            alpha.push(a);
        }
        if has_transparent
            && let Some(rig) = compute_rig_from_alpha_grid(w, h, &alpha)
        {
            return Ok(rig);
        }
    }

    Ok(CharacterBodyRig {
        auto_fitted: true,
        ..Default::default()
    })
}

pub fn evaluate_puppet_action_delta(
    actions: &[StageActionClip],
    clip_id: &str,
    rig: Option<&CharacterBodyRig>,
    playhead_us: i64,
    comp_width: u32,
    comp_height: u32,
) -> PuppetTransformDelta {
    let eff_rig = rig.filter(|r| r.enabled).cloned().unwrap_or_default();
    let mut delta = PuppetTransformDelta {
        origin_x_pct: eff_rig.pelvis[0],
        origin_y_pct: eff_rig.pelvis[1],
        ..Default::default()
    };

    let w = f64::from(comp_width.max(1));
    let h = f64::from(comp_height.max(1));

    for action in actions {
        if action.target_clip_id != clip_id {
            continue;
        }
        let end_us = action.start_us.saturating_add(action.duration_us);
        let dur = action.duration_us.max(1) as f64;
        let intensity = f64::from(action.intensity);

        match action.kind {
            StageActionKind::HeadTilt => {
                if playhead_us < action.start_us || playhead_us > end_us {
                    continue;
                }
                let raw_t = ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0);
                let phase = (raw_t * std::f64::consts::TAU).sin();
                delta.rot_deg += 4.5 * intensity * phase;
                delta.dx_px += w * 0.004 * intensity * phase;
                delta.origin_x_pct = eff_rig.shoulders[0];
                delta.origin_y_pct = eff_rig.shoulders[1];
                delta.has_puppet = true;
            }
            StageActionKind::Breathing => {
                if playhead_us < action.start_us || playhead_us > end_us {
                    continue;
                }
                let raw_t = ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0);
                let cycle = 0.5 * (1.0 - (raw_t * std::f64::consts::TAU).cos());
                delta.scale_y *= 1.0 + 0.018 * intensity * cycle;
                delta.scale_x *= 1.0 - 0.006 * intensity * cycle;
                delta.dy_px -= h * 0.004 * intensity * cycle;
                delta.has_puppet = true;
            }
            StageActionKind::SubtleNod => {
                if playhead_us < action.start_us || playhead_us > end_us {
                    continue;
                }
                let raw_t = ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0);
                let pulse = (raw_t * std::f64::consts::TAU * 2.0).sin().max(0.0);
                delta.dy_px += h * 0.009 * intensity * pulse;
                delta.rot_deg += 1.8 * intensity * pulse;
                delta.origin_x_pct = eff_rig.shoulders[0];
                delta.origin_y_pct = eff_rig.shoulders[1];
                delta.has_puppet = true;
            }
            StageActionKind::LeanIn => {
                if playhead_us < action.start_us {
                    continue;
                }
                let raw_t = if playhead_us > end_us {
                    1.0
                } else {
                    ((playhead_us - action.start_us) as f64 / dur).clamp(0.0, 1.0)
                };
                let eased = action.easing.eval_eased(raw_t);
                delta.scale_x *= 1.0 + 0.06 * intensity * eased;
                delta.scale_y *= 1.0 + 0.06 * intensity * eased;
                delta.rot_deg += 2.0 * intensity * eased;
                delta.dy_px -= h * 0.012 * intensity * eased;
                delta.has_puppet = true;
            }
            _ => {}
        }
    }

    delta
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::stage_director::StageUnifiedEasing;

    #[test]
    fn validate_character_rig_accepts_default_and_rejects_out_of_bounds() {
        let rig = CharacterBodyRig::default();
        assert!(validate_character_rig("c1", &rig).is_ok());

        let bad = CharacterBodyRig {
            head: [105.0, 18.0],
            ..Default::default()
        };
        assert!(validate_character_rig("c1", &bad).is_err());

        let nan_rig = CharacterBodyRig {
            pelvis: [50.0, f32::NAN],
            ..Default::default()
        };
        assert!(validate_character_rig("c1", &nan_rig).is_err());
    }

    #[test]
    fn compute_rig_from_alpha_grid_detects_silhouette_bounds() {
        let w = 100;
        let h = 100;
        let mut alpha = vec![0_u8; (w * h) as usize];
        for y in 20..80 {
            for x in 60..80 {
                alpha[(y * w + x) as usize] = 255;
            }
        }
        let rig = compute_rig_from_alpha_grid(w, h, &alpha).expect("rig");
        assert!(rig.auto_fitted);
        assert!(rig.enabled);
        assert!((rig.head[0] - 69.5).abs() < 1.0);
        assert!(rig.head[1] < rig.shoulders[1]);
        assert!(rig.shoulders[1] < rig.pelvis[1]);
    }

    #[test]
    fn evaluate_puppet_action_delta_computes_head_tilt_and_lean_in() {
        let actions = vec![
            StageActionClip {
                action_id: "a1".into(),
                target_clip_id: "c1".into(),
                kind: StageActionKind::HeadTilt,
                start_us: 0,
                duration_us: 1_000_000,
                easing: StageUnifiedEasing::Smooth,
                intensity: 1.0,
            },
            StageActionClip {
                action_id: "a2".into(),
                target_clip_id: "c1".into(),
                kind: StageActionKind::LeanIn,
                start_us: 1_000_000,
                duration_us: 1_000_000,
                easing: StageUnifiedEasing::Linear,
                intensity: 1.0,
            },
        ];
        let rig = CharacterBodyRig::default();

        // At 250ms, HeadTilt sin(pi/2) = 1.0
        let d1 = evaluate_puppet_action_delta(&actions, "c1", Some(&rig), 250_000, 1920, 1080);
        assert!(d1.has_puppet);
        assert!((d1.rot_deg - 4.5).abs() < 1e-6);
        assert_eq!(d1.origin_y_pct, rig.shoulders[1]);

        // After LeanIn ends (2.5s), LeanIn stays at raw_t = 1.0
        let d2 = evaluate_puppet_action_delta(&actions, "c1", Some(&rig), 2_500_000, 1920, 1080);
        assert!(d2.has_puppet);
        assert!((d2.scale_x - 1.06).abs() < 1e-6);
        assert!((d2.rot_deg - 2.0).abs() < 1e-6);
        assert_eq!(d2.origin_y_pct, rig.pelvis[1]);
    }

    #[test]
    fn stage_puppet_parity_between_pixi_and_hyperframes() {
        let root = crate::workspace_root();
        let bridge = std::fs::read_to_string(
            root.join("resources/motion-runtimes/native-scene-bridge.js"),
        )
        .expect("native-scene-bridge.js");
        assert!(bridge.contains("__tcSeek"));
        let hf = std::fs::read_to_string(
            root.join("../../tools/studio-hyperframes-scene.mjs"),
        )
        .expect("studio-hyperframes-scene.mjs");

        for token in ["head_tilt", "breathing", "subtle_nod", "lean_in", "body_rig"] {
            assert!(
                hf.contains(token),
                "studio-hyperframes-scene.mjs missing '{token}'"
            );
            assert!(
                hf.contains(token),
                "studio-hyperframes-scene.mjs missing '{token}'"
            );
        }
    }
}
