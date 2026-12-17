use serde::{Deserialize, Serialize};

use super::composition::Composition;
use super::copyright_audit::audit_composition_copyright;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionHotspot {
    pub code: String,
    pub severity: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub message: String,
    pub suggested_command: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionDashboardReport {
    pub ok: bool,
    pub retention_score: u8,
    pub verdict: String,
    pub hook_score: u8,
    pub pacing_score: u8,
    pub audio_score: u8,
    pub captions_score: u8,
    pub monetization_score: i32,
    pub avg_cut_interval_sec: f64,
    pub total_duration_sec: f64,
    pub hotspots: Vec<RetentionHotspot>,
}

pub fn audit_composition_retention(comp: &Composition) -> RetentionDashboardReport {
    let mut hotspots = Vec::new();
    let total_us = comp
        .video_clips
        .iter()
        .map(|c| c.start_us + c.duration_us)
        .chain(comp.image_clips.iter().map(|c| c.start_us + c.duration_us))
        .max()
        .unwrap_or(0);
    let total_duration_sec = (total_us as f64) / 1_000_000.0;

    let has_visual_hook = comp.video_clips.iter().any(|c| c.start_us < 15_000_000)
        || comp.image_clips.iter().any(|c| c.start_us < 15_000_000);
    let has_audio_hook = comp.audio_clips.iter().any(|c| c.start_us < 15_000_000);
    let hook_events = comp.text_clips.iter().filter(|c| c.start_us < 15_000_000).count()
        + comp.clip_transitions.len()
        + comp.keyframes.len();
    let mut hook_score: u8 = 40;
    if has_visual_hook {
        hook_score += 25;
    }
    if has_audio_hook {
        hook_score += 20;
    }
    if hook_events >= 2 {
        hook_score += 15;
    } else {
        hotspots.push(RetentionHotspot {
            code: "WEAK_HOOK".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            duration_us: 15_000_000,
            message: "Hook 0-15 s pauvre en événements visuels/sonores.".to_string(),
            suggested_command: "editing-studio transitions set --kind cross_dissolve".to_string(),
        });
    }

    let mut static_count = 0usize;
    for v in &comp.video_clips {
        let has_kf = comp.keyframes.iter().any(|k| k.clip_id == v.clip_id);
        let has_fx = comp.clip_effects.get(&v.clip_id).is_some_and(|e| !e.is_empty());
        if v.duration_us > 8_000_000 && !has_kf && !has_fx {
            static_count += 1;
            hotspots.push(RetentionHotspot {
                code: "STATIC_HOLD_TOO_LONG".to_string(),
                severity: "warning".to_string(),
                start_us: v.start_us,
                duration_us: v.duration_us,
                message: format!("Plan vidéo '{}' > 8 s sans keyframe ni effet.", v.clip_id),
                suggested_command: "editing-studio subject-fx apply --kind polaroid_popout".to_string(),
            });
        }
    }
    for im in &comp.image_clips {
        let has_kf = comp.keyframes.iter().any(|k| k.clip_id == im.clip_id);
        let has_fx = comp.clip_effects.get(&im.clip_id).is_some_and(|e| !e.is_empty());
        if im.duration_us > 8_000_000 && !has_kf && !has_fx {
            static_count += 1;
            hotspots.push(RetentionHotspot {
                code: "STATIC_HOLD_TOO_LONG".to_string(),
                severity: "warning".to_string(),
                start_us: im.start_us,
                duration_us: im.duration_us,
                message: format!("Image '{}' > 8 s sans keyframe ni effet.", im.clip_id),
                suggested_command: "editing-studio subject-fx apply --kind polaroid_popout".to_string(),
            });
        }
    }
    let pacing_score = (100usize.saturating_sub(static_count * 25)).max(20) as u8;

    let audio_score = if total_duration_sec > 20.0 && comp.audio_clips.is_empty() {
        hotspots.push(RetentionHotspot {
            code: "MISSING_AUDIO_DYNAMICS".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            duration_us: total_us.min(10_000_000),
            message: "Aucun clip audio/SFX sur une composition > 20 s.".to_string(),
            suggested_command: "editing-studio catalog apply --id sfx:whoosh_soft".to_string(),
        });
        35
    } else if comp.audio_clips.is_empty() {
        60
    } else {
        95
    };

    let captions_score = if comp.text_clips.is_empty() {
        hotspots.push(RetentionHotspot {
            code: "MISSING_CAPTIONS".to_string(),
            severity: "info".to_string(),
            start_us: 0,
            duration_us: total_us.min(5_000_000),
            message: "Aucune légende / sous-titre détecté.".to_string(),
            suggested_command: "editing-studio captions generate --language fr --style doc_clean".to_string(),
        });
        40
    } else {
        92
    };

    let cr = audit_composition_copyright(comp);
    let monetization_score = cr.monetization_score as i32;
    let retention_score = ((hook_score as u16 + pacing_score as u16 + audio_score as u16 + captions_score as u16) / 4) as u8;
    let verdict = if cr.blocker_count > 0 {
        "Bloqué monétisation — corriger les droits d'auteur".to_string()
    } else if retention_score >= 80 {
        "Prêt pour publication".to_string()
    } else if retention_score >= 60 {
        "Correct, optimisations recommandées".to_string()
    } else {
        "Rétention fragile — corriger les hotspots".to_string()
    };
    let visual_count = (comp.video_clips.len() + comp.image_clips.len()).max(1);
    let avg_cut_interval_sec = total_duration_sec / (visual_count as f64);

    RetentionDashboardReport {
        ok: true,
        retention_score,
        verdict,
        hook_score,
        pacing_score,
        audio_score,
        captions_score,
        monetization_score,
        avg_cut_interval_sec,
        total_duration_sec,
        hotspots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::catalog::apply_catalog_item_to_composition;
    use crate::editing_studio::composition::VideoClip;
    use crate::editing_studio::timeline_diff::{compute_composition_diff, revert_single_clip_from_snapshot};

    #[test]
    fn small_agent_end_to_end_studio_loop_benchmark() {
        let mut comp = Composition::blank("proj_bench", "Bench");
        comp.video_clips.push(VideoClip {
            clip_id: "v1".to_string(),
            asset_id: "a1".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 12_000_000,
            source_in_us: 0,
        });
        let before = comp.clone();
        let score_before = audit_composition_retention(&before).retention_score;

        comp.audio_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "aud1",
                "asset_id": "a_sfx",
                "track_id": "Audio",
                "kind": "effect",
                "start_us": 0,
                "duration_us": 2_000_000,
                "source_in_us": 0,
                "gain": 1.0,
                "fade_in_us": 0,
                "fade_out_us": 0,
                "muted": false,
                "speed": 1.0,
                "pan": 0.0
            }))
            .unwrap(),
        );
        apply_catalog_item_to_composition(&mut comp, "lut:teal_orange", None, Some("v1")).unwrap();
        apply_catalog_item_to_composition(&mut comp, "subject:polaroid_popout", None, Some("v1")).unwrap();
        apply_catalog_item_to_composition(&mut comp, "text_art:art_gold_cinema", None, None).unwrap();

        let diff = compute_composition_diff(&before, &comp);
        assert!(diff.total_changes >= 2);
        let text_id = comp.text_clips[0].clip_id.clone();
        revert_single_clip_from_snapshot(&mut comp, &before, &text_id).unwrap();
        assert!(comp.text_clips.is_empty());

        let score_after = audit_composition_retention(&comp).retention_score;
        assert!(score_after > score_before);
    }
}
