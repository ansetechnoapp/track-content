use serde::{Deserialize, Serialize};
use std::path::Path;

use super::animation::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
use super::composition::{
    ClipMaskShape, Composition, CompositionClipEffect, CompositionClipEffectKind,
    CompositionClipMask, CompositionTrack, TextAlignment, TextClip,
};
use super::stage_director::StageSemanticRole;
use super::subject_mask::{NormalizedBBox, extract_subject_mask, resolve_asset_disk_path};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SubjectFxKind {
    HandDrawnOutline,
    EdgeSparkle,
    PolaroidPopout,
    BehindPeopleText,
}

impl SubjectFxKind {
    pub fn from_slug(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "hand_drawn_outline" => Ok(Self::HandDrawnOutline),
            "edge_sparkle" => Ok(Self::EdgeSparkle),
            "polaroid_popout" => Ok(Self::PolaroidPopout),
            "behind_people" | "behind_people_text" => Ok(Self::BehindPeopleText),
            other => Err(format!("Effet sujet inconnu : '{other}'.")),
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::HandDrawnOutline => "hand_drawn_outline",
            Self::EdgeSparkle => "edge_sparkle",
            Self::PolaroidPopout => "polaroid_popout",
            Self::BehindPeopleText => "behind_people",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectFxApplyReport {
    pub ok: bool,
    pub kind: String,
    pub target_clip_id: String,
    pub text_clip_id: Option<String>,
    pub bbox_norm: NormalizedBBox,
    pub backend: String,
}

fn resolve_target_visual_clip(
    comp: &Composition,
    clip_id: Option<&str>,
) -> Result<(String, String, i64), String> {
    if let Some(id) = clip_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(v) = comp.video_clips.iter().find(|c| c.clip_id == id) {
            let src = comp
                .assets
                .iter()
                .find(|a| a.asset_id == v.asset_id)
                .map(|a| resolve_asset_disk_path(a).to_string())
                .unwrap_or_default();
            return Ok((v.clip_id.clone(), src, v.start_us));
        }
        if let Some(im) = comp.image_clips.iter().find(|c| c.clip_id == id) {
            let src = comp
                .assets
                .iter()
                .find(|a| a.asset_id == im.asset_id)
                .map(|a| resolve_asset_disk_path(a).to_string())
                .unwrap_or_default();
            return Ok((im.clip_id.clone(), src, im.start_us));
        }
        return Err(format!("Clip visuel introuvable : '{id}'."));
    }

    if let Some(v) = comp.video_clips.first() {
        let src = comp
            .assets
            .iter()
            .find(|a| a.asset_id == v.asset_id)
            .map(|a| resolve_asset_disk_path(a).to_string())
            .unwrap_or_default();
        return Ok((v.clip_id.clone(), src, v.start_us));
    }
    if let Some(im) = comp.image_clips.first() {
        let src = comp
            .assets
            .iter()
            .find(|a| a.asset_id == im.asset_id)
            .map(|a| resolve_asset_disk_path(a).to_string())
            .unwrap_or_default();
        return Ok((im.clip_id.clone(), src, im.start_us));
    }
    Err("Aucun clip visuel dans la composition.".to_string())
}

fn ensure_text_track(comp: &mut Composition) -> String {
    if let Some(t) = comp
        .tracks
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case("Texte"))
    {
        return t.track_id.clone();
    }
    let track_id = format!("track_text_{}", comp.tracks.len() + 1);
    comp.tracks.push(CompositionTrack {
        track_id: track_id.clone(),
        name: "Texte".to_owned(),
        locked: false,
        visible: true,
        muted: false,
    });
    track_id
}

pub fn apply_subject_fx_in_comp(
    comp: &mut Composition,
    kind: SubjectFxKind,
    clip_id: Option<&str>,
    text_clip_id: Option<&str>,
    project_dir: Option<&Path>,
) -> Result<SubjectFxApplyReport, String> {
    let (target_id, source_path, start_us) = resolve_target_visual_clip(comp, clip_id)?;

    let (bbox, backend) = if !source_path.is_empty() && Path::new(&source_path).is_file() {
        let res = extract_subject_mask(Path::new(&source_path), 0, project_dir)?;
        (res.bbox_norm, res.backend)
    } else {
        (NormalizedBBox::default(), "fallback_geometric".to_string())
    };

    let meta = comp.clip_stage_meta.entry(target_id.clone()).or_default();
    meta.role = StageSemanticRole::Character;

    let cx_pct = (bbox.x + bbox.w * 0.5) * 100.0;
    let cy_pct = (bbox.y + bbox.h * 0.5) * 100.0;
    let w_pct = (bbox.w * 100.0).clamp(15.0, 96.0);
    let h_pct = (bbox.h * 100.0).clamp(15.0, 96.0);

    let mut out_text_id = None;
    match kind {
        SubjectFxKind::HandDrawnOutline => {
            comp.clip_masks.insert(
                target_id.clone(),
                CompositionClipMask {
                    shape: ClipMaskShape::Ellipse,
                    x_percent: cx_pct,
                    y_percent: cy_pct,
                    width_percent: w_pct,
                    height_percent: h_pct,
                    feather_px: 12.0,
                    corner_radius_px: 0.0,
                    invert: false,
                },
            );
            comp.clip_effects
                .entry(target_id.clone())
                .or_default()
                .push(CompositionClipEffect {
                    effect_id: format!("fx_sub_outline_{}", uuid::Uuid::new_v4().simple()),
                    kind: CompositionClipEffectKind::Glow,
                    enabled: true,
                    intensity: 0.85,
                });
        }
        SubjectFxKind::EdgeSparkle => {
            let effects = comp.clip_effects.entry(target_id.clone()).or_default();
            effects.push(CompositionClipEffect {
                effect_id: format!("fx_sub_sparkle_{}", uuid::Uuid::new_v4().simple()),
                kind: CompositionClipEffectKind::Glow,
                enabled: true,
                intensity: 0.65,
            });
            effects.push(CompositionClipEffect {
                effect_id: format!("fx_sub_color_{}", uuid::Uuid::new_v4().simple()),
                kind: CompositionClipEffectKind::ColorAdjust,
                enabled: true,
                intensity: 0.55,
            });
        }
        SubjectFxKind::PolaroidPopout => {
            comp.clip_masks.insert(
                target_id.clone(),
                CompositionClipMask {
                    shape: ClipMaskShape::Rectangle,
                    x_percent: cx_pct,
                    y_percent: cy_pct,
                    width_percent: w_pct,
                    height_percent: h_pct,
                    feather_px: 4.0,
                    corner_radius_px: 18.0,
                    invert: false,
                },
            );
            comp.clip_effects
                .entry(target_id.clone())
                .or_default()
                .push(CompositionClipEffect {
                    effect_id: format!("fx_sub_polaroid_{}", uuid::Uuid::new_v4().simple()),
                    kind: CompositionClipEffectKind::DropShadow,
                    enabled: true,
                    intensity: 0.80,
                });
            let fps = (comp.fps_num.max(1) as f64) / (comp.fps_den.max(1) as f64);
            let f0 = (((start_us as f64) / 1_000_000.0) * fps).round().max(0.0) as u32;
            let f1 = ((((start_us + 600_000) as f64) / 1_000_000.0) * fps)
                .round()
                .max(1.0) as u32;
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("kf_pol_0_{}", uuid::Uuid::new_v4().simple()),
                clip_id: target_id.clone(),
                property: AnimationProperty::ScaleX,
                frame: f0,
                value: 1.0,
                interpolation: KeyframeInterpolation::default(),
            });
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("kf_pol_1_{}", uuid::Uuid::new_v4().simple()),
                clip_id: target_id.clone(),
                property: AnimationProperty::ScaleX,
                frame: f1,
                value: 1.06,
                interpolation: KeyframeInterpolation::default(),
            });
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("kf_pol_2_{}", uuid::Uuid::new_v4().simple()),
                clip_id: target_id.clone(),
                property: AnimationProperty::ScaleY,
                frame: f0,
                value: 1.0,
                interpolation: KeyframeInterpolation::default(),
            });
            comp.keyframes.push(CompositionKeyframe {
                keyframe_id: format!("kf_pol_3_{}", uuid::Uuid::new_v4().simple()),
                clip_id: target_id.clone(),
                property: AnimationProperty::ScaleY,
                frame: f1,
                value: 1.06,
                interpolation: KeyframeInterpolation::default(),
            });
        }
        SubjectFxKind::BehindPeopleText => {
            let tid = if let Some(existing_id) = text_clip_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .filter(|id| comp.text_clips.iter().any(|c| c.clip_id == *id))
            {
                existing_id.to_string()
            } else if let Some(first_text) = comp.text_clips.first() {
                first_text.clip_id.clone()
            } else {
                let track_id = ensure_text_track(comp);
                let new_id = format!("txt_behind_{}", comp.text_clips.len() + 1);
                comp.text_clips.push(TextClip {
                    clip_id: new_id.clone(),
                    track_id,
                    start_us,
                    duration_us: 3_000_000,
                    text: "TITRE ARRIÈRE-PLAN".to_string(),
                    font_size_px: 84.0,
                    color_hex: "#FFFFFF".to_string(),
                    x_percent: 50.0,
                    y_percent: 45.0,
                    alignment: TextAlignment::Center,
                    bold: true,
                    box_style: None,
                });
                new_id
            };
            let t_meta = comp
                .clip_stage_meta
                .entry(tid.clone())
                .or_default();
            t_meta.behind_characters = true;
            out_text_id = Some(tid);
        }
    }

    Ok(SubjectFxApplyReport {
        ok: true,
        kind: kind.slug().to_string(),
        target_clip_id: target_id,
        text_clip_id: out_text_id,
        bbox_norm: bbox,
        backend,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::catalog::apply_catalog_item_to_composition;
    use crate::editing_studio::composition::VideoClip;

    fn sample_comp() -> Composition {
        let mut comp = Composition::blank("proj_1", "Test Subject FX");
        comp.video_clips.push(VideoClip {
            clip_id: "v1".to_string(),
            asset_id: "a1".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 3_000_000,
            source_in_us: 0,
        });
        comp
    }

    #[test]
    fn applies_three_subject_effects() {
        for kind in [
            SubjectFxKind::HandDrawnOutline,
            SubjectFxKind::EdgeSparkle,
            SubjectFxKind::PolaroidPopout,
        ] {
            let mut comp = sample_comp();
            let rep = apply_subject_fx_in_comp(&mut comp, kind, Some("v1"), None, None)
                .expect("subject fx should apply");
            assert!(rep.ok);
            assert_eq!(
                comp.clip_stage_meta.get("v1").map(|m| m.role),
                Some(StageSemanticRole::Character)
            );
            assert!(!comp.clip_effects.get("v1").unwrap().is_empty());
        }
    }

    #[test]
    fn behind_people_sets_behind_characters_and_character_role() {
        let mut comp = sample_comp();
        let rep = apply_subject_fx_in_comp(
            &mut comp,
            SubjectFxKind::BehindPeopleText,
            Some("v1"),
            None,
            None,
        )
        .expect("behind people should apply");
        let tid = rep.text_clip_id.expect("text clip created");
        assert!(comp.clip_stage_meta.get(&tid).unwrap().behind_characters);
        assert_eq!(
            comp.clip_stage_meta.get("v1").unwrap().role,
            StageSemanticRole::Character
        );
    }

    #[test]
    fn catalog_apply_delegates_subject_polaroid_popout() {
        let mut comp = sample_comp();
        apply_catalog_item_to_composition(&mut comp, "subject:polaroid_popout", None, Some("v1"))
            .expect("catalog subject fx should apply");
        assert!(comp.clip_masks.contains_key("v1"));
        assert_eq!(comp.keyframes.len(), 4);
        assert_eq!(
            comp.keyframes
                .iter()
                .filter(|k| k.property == AnimationProperty::ScaleX)
                .count(),
            2
        );
        assert_eq!(
            comp.keyframes
                .iter()
                .filter(|k| k.property == AnimationProperty::ScaleY)
                .count(),
            2
        );
    }

    #[test]
    fn unknown_subject_slug_returns_error() {
        assert!(SubjectFxKind::from_slug("unknown_fx").is_err());
    }
}
