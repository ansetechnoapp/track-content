use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::composition::{ClipVisualVariations, Composition};
use super::copyright_audit::audit_composition_copyright;

pub const DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC: f64 = 4.5;
pub const DEFAULT_RETENTION_HOOK_WINDOW_SEC: f64 = 30.0;
/// Fenêtre d'ouverture contrôlée (0–5 s) : un visuel doit démarrer tôt et ne pas rester figé.
pub const EARLY_HOOK_WINDOW_SEC: f64 = 5.0;
/// Un visuel doit démarrer au plus tard à cet instant pour ouvrir le montage.
const OPENING_VISUAL_START_LIMIT_US: i64 = 1_500_000;
const SLOW_OPENING_HOOK_PENALTY: u8 = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionAuditConfig {
    pub max_static_span_sec: f64,
    pub hook_window_sec: f64,
}

impl Default for RetentionAuditConfig {
    fn default() -> Self {
        Self {
            max_static_span_sec: DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC,
            hook_window_sec: DEFAULT_RETENTION_HOOK_WINDOW_SEC,
        }
    }
}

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
    pub max_static_span_sec: f64,
    pub hook_window_sec: f64,
    pub hotspots: Vec<RetentionHotspot>,
}

pub fn load_channel_retention_config_from_db(project_id: &str) -> RetentionAuditConfig {
    let Ok(db) = crate::storage::Database::open() else {
        return RetentionAuditConfig::default();
    };
    let conn = &db.connection;
    let Ok((account_id, channel_id)) = conn.query_row(
        "SELECT account_id, channel_id FROM active_plans WHERE project_id=?1 LIMIT 1",
        rusqlite::params![project_id],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    ) else {
        return RetentionAuditConfig::default();
    };
    let Ok(pacing_json) = conn.query_row(
        "SELECT pacing_rules_json FROM niche_style_profiles WHERE account_id=?1 AND channel_id=?2 LIMIT 1",
        rusqlite::params![account_id, channel_id],
        |row| row.get::<_, String>(0),
    ) else {
        return RetentionAuditConfig::default();
    };
    let max_static = serde_json::from_str::<serde_json::Value>(&pacing_json)
        .ok()
        .and_then(|v| v.get("maxStaticSpanSec").and_then(|n| n.as_f64()))
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(1.0, 30.0))
        .unwrap_or(DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC);
    RetentionAuditConfig {
        max_static_span_sec: max_static,
        hook_window_sec: DEFAULT_RETENTION_HOOK_WINDOW_SEC,
    }
}

fn has_clip_motion_or_fx(comp: &Composition, clip_id: &str) -> bool {
    comp.keyframes.iter().any(|k| k.clip_id == clip_id)
        || comp.stage_actions.iter().any(|a| a.target_clip_id == clip_id)
        || comp.clip_effects.get(clip_id).is_some_and(|e| !e.is_empty())
}

fn collect_effective_static_image_spans(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
) -> Vec<(String, i64, i64)> {
    let mut imgs: Vec<_> = comp
        .image_clips
        .iter()
        .filter(|im| {
            visible_tracks.contains(im.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&im.clip_id)
                && !has_clip_motion_or_fx(comp, &im.clip_id)
        })
        .collect();
    imgs.sort_by(|a, b| a.track_id.cmp(&b.track_id).then(a.start_us.cmp(&b.start_us)));

    let mut spans: Vec<(String, i64, i64)> = Vec::new();
    let mut prev_meta: Option<(&str, &str, i64, Option<&ClipVisualVariations>)> = None;

    for im in imgs {
        let var = comp.clip_visual_variations.get(&im.clip_id);
        let merged = if let Some((p_track, p_asset, p_end, p_var)) = prev_meta {
            let gap = im.start_us - p_end;
            if p_track == im.track_id && p_asset == im.asset_id && gap <= 50_000 && p_var == var {
                if let Some(last) = spans.last_mut() {
                    let new_end = (im.start_us + im.duration_us).max(p_end);
                    last.2 = new_end - last.1;
                    prev_meta = Some((&im.track_id, &im.asset_id, new_end, var));
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if !merged {
            spans.push((im.clip_id.clone(), im.start_us, im.duration_us));
            prev_meta = Some((&im.track_id, &im.asset_id, im.start_us + im.duration_us, var));
        }
    }
    spans
}

/// Détecte une ouverture lente dans `EARLY_HOOK_WINDOW_SEC` : aucun visuel ne démarre
/// dans les 1,5 s initiales, ou un seul plan media couvre toute la fenêtre sans
/// keyframe, effet ni texte. Chaque cas retire `SLOW_OPENING_HOOK_PENALTY` au hook.
fn detect_slow_opening(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
    hotspots: &mut Vec<RetentionHotspot>,
    hook_score: &mut u8,
) {
    let window_us = (EARLY_HOOK_WINDOW_SEC * 1_000_000.0) as i64;
    let live = |track: &str, clip: &str| {
        visible_tracks.contains(track) && !comp.disabled_clip_ids.contains(clip)
    };
    // (clip_id, début, fin, plan média simple : vidéo ou image)
    let mut visuals: Vec<(&str, i64, i64, bool)> = Vec::new();
    for c in &comp.video_clips {
        if live(c.track_id.as_str(), c.clip_id.as_str()) {
            visuals.push((c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us, true));
        }
    }
    for c in &comp.image_clips {
        if live(c.track_id.as_str(), c.clip_id.as_str()) {
            visuals.push((c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us, true));
        }
    }
    for c in &comp.graphic_clips {
        if live(c.track_id.as_str(), c.clip_id.as_str()) {
            visuals.push((c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us, false));
        }
    }
    for c in &comp.text_clips {
        if live(c.track_id.as_str(), c.clip_id.as_str()) {
            visuals.push((c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us, false));
        }
    }

    let opening_visual = visuals
        .iter()
        .any(|(_, start, _, _)| *start <= OPENING_VISUAL_START_LIMIT_US);
    if !opening_visual {
        hotspots.push(RetentionHotspot {
            code: "SLOW_OPENING_HOOK".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            duration_us: window_us,
            message: "Aucun visuel ne démarre dans les 1,5 premières secondes : ouvrez le montage sur une image forte.".to_string(),
            suggested_command: "editing-studio timeline insert-media <request.json>".to_string(),
        });
        *hook_score = hook_score.saturating_sub(SLOW_OPENING_HOOK_PENALTY);
        return;
    }

    // Un seul visuel qui chevauche la fenêtre : tout texte, graphisme ou second plan l'annule.
    let overlapping: Vec<_> = visuals
        .iter()
        .filter(|(_, start, end, _)| *start < window_us && *end > 0)
        .collect();
    if let [(clip_id, start, end, is_media)] = overlapping.as_slice()
        && *is_media
        && *start <= 0
        && *end >= window_us
        && !has_clip_motion_or_fx(comp, clip_id)
    {
        hotspots.push(RetentionHotspot {
            code: "SLOW_OPENING_HOOK".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            duration_us: window_us,
            message: "Un seul plan statique couvre les 5 premières secondes sans keyframe, effet ni texte : ouvrez sur un mouvement ou une coupe.".to_string(),
            suggested_command: "editing-studio subject-fx apply --kind polaroid_popout".to_string(),
        });
        *hook_score = hook_score.saturating_sub(SLOW_OPENING_HOOK_PENALTY);
    }
}

#[cfg(test)]
pub fn audit_composition_retention(comp: &Composition) -> RetentionDashboardReport {
    audit_composition_retention_with_config(comp, &RetentionAuditConfig::default())
}

pub fn audit_composition_retention_with_config(
    comp: &Composition,
    config: &RetentionAuditConfig,
) -> RetentionDashboardReport {
    let max_static_span_sec = if config.max_static_span_sec.is_finite() {
        config.max_static_span_sec.clamp(1.0, 30.0)
    } else {
        DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC
    };
    let hook_window_sec = if config.hook_window_sec.is_finite() {
        config.hook_window_sec.clamp(5.0, 90.0)
    } else {
        DEFAULT_RETENTION_HOOK_WINDOW_SEC
    };
    let max_static_us = (max_static_span_sec * 1_000_000.0) as i64;
    let hook_window_us = (hook_window_sec * 1_000_000.0) as i64;

    let visible_tracks: HashSet<&str> = comp
        .tracks
        .iter()
        .filter(|t| t.visible)
        .map(|t| t.track_id.as_str())
        .collect();

    let mut hotspots = Vec::new();
    let total_us = comp
        .video_clips
        .iter()
        .filter(|c| visible_tracks.contains(c.track_id.as_str()) && !comp.disabled_clip_ids.contains(&c.clip_id))
        .map(|c| c.start_us + c.duration_us)
        .chain(
            comp.image_clips
                .iter()
                .filter(|c| visible_tracks.contains(c.track_id.as_str()) && !comp.disabled_clip_ids.contains(&c.clip_id))
                .map(|c| c.start_us + c.duration_us),
        )
        .max()
        .unwrap_or(0);
    let total_duration_sec = (total_us as f64) / 1_000_000.0;

    let mut hook_visual_ids: HashSet<&str> = HashSet::new();
    let mut has_visual_hook = false;
    for c in &comp.video_clips {
        if visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
        {
            has_visual_hook = true;
            hook_visual_ids.insert(c.clip_id.as_str());
        }
    }
    for c in &comp.image_clips {
        if visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
        {
            has_visual_hook = true;
            hook_visual_ids.insert(c.clip_id.as_str());
        }
    }
    let mut hook_text_count = 0usize;
    for c in &comp.text_clips {
        if visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
        {
            hook_text_count += 1;
            hook_visual_ids.insert(c.clip_id.as_str());
        }
    }
    for c in &comp.graphic_clips {
        if visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
        {
            hook_visual_ids.insert(c.clip_id.as_str());
        }
    }

    let has_audio_hook = comp.audio_clips.iter().any(|c| {
        visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
    });

    let hook_kf_count = comp
        .keyframes
        .iter()
        .filter(|k| hook_visual_ids.contains(k.clip_id.as_str()))
        .count();
    let hook_action_count = comp
        .stage_actions
        .iter()
        .filter(|a| hook_visual_ids.contains(a.target_clip_id.as_str()))
        .count();
    let hook_trans_count = comp
        .clip_transitions
        .iter()
        .filter(|t| {
            hook_visual_ids.contains(t.from_clip_id.as_str())
                || hook_visual_ids.contains(t.to_clip_id.as_str())
        })
        .count();
    let hook_events = hook_text_count + hook_kf_count + hook_action_count + hook_trans_count;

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
            duration_us: hook_window_us,
            message: format!("Hook 0-{hook_window_sec:.0} s pauvre en événements visuels/sonores."),
            suggested_command: "editing-studio transitions set --kind cross_dissolve".to_string(),
        });
    }

    if total_us > (EARLY_HOOK_WINDOW_SEC * 1_000_000.0) as i64 {
        detect_slow_opening(comp, &visible_tracks, &mut hotspots, &mut hook_score);
    }

    let mut static_count = 0usize;
    for v in &comp.video_clips {
        if !visible_tracks.contains(v.track_id.as_str()) || comp.disabled_clip_ids.contains(&v.clip_id) {
            continue;
        }
        if v.duration_us > max_static_us && !has_clip_motion_or_fx(comp, &v.clip_id) {
            static_count += 1;
            hotspots.push(RetentionHotspot {
                code: "STATIC_HOLD_TOO_LONG".to_string(),
                severity: "warning".to_string(),
                start_us: v.start_us,
                duration_us: v.duration_us,
                message: format!(
                    "Plan vidéo '{}' > {max_static_span_sec:.1} s sans keyframe ni effet.",
                    v.clip_id
                ),
                suggested_command: "editing-studio subject-fx apply --kind polaroid_popout".to_string(),
            });
        }
    }
    for (first_clip_id, start_us, span_us) in collect_effective_static_image_spans(comp, &visible_tracks) {
        if span_us > max_static_us {
            static_count += 1;
            hotspots.push(RetentionHotspot {
                code: "STATIC_HOLD_TOO_LONG".to_string(),
                severity: "warning".to_string(),
                start_us,
                duration_us: span_us,
                message: format!(
                    "Image '{}' > {max_static_span_sec:.1} s sans keyframe ni effet.",
                    first_clip_id
                ),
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
        max_static_span_sec,
        hook_window_sec,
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

    #[test]
    fn retention_audit_uses_niche_threshold_and_merges_static_image_splits() {
        let mut comp = Composition::blank("proj_split", "Split");
        let track_id = comp.tracks[0].track_id.clone();
        comp.image_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "im1", "track_id": track_id, "asset_id": "a_img",
            "start_us": 0, "duration_us": 2_500_000
        })).unwrap());
        comp.image_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "im2", "track_id": track_id, "asset_id": "a_img",
            "start_us": 2_500_000, "duration_us": 2_500_000
        })).unwrap());

        let rep_pass = audit_composition_retention_with_config(&comp, &RetentionAuditConfig {
            max_static_span_sec: 6.0,
            hook_window_sec: 30.0,
        });
        assert!(!rep_pass.hotspots.iter().any(|h| h.code == "STATIC_HOLD_TOO_LONG"));

        let rep_fail = audit_composition_retention_with_config(&comp, &RetentionAuditConfig {
            max_static_span_sec: 4.0,
            hook_window_sec: 30.0,
        });
        assert!(rep_fail.hotspots.iter().any(|h| h.code == "STATIC_HOLD_TOO_LONG"));
    }

    #[test]
    fn retention_audit_flags_slow_opening_hook_in_first_5_seconds() {
        // Cas 1 : premier visuel à 2 s, rien ne démarre dans les 1,5 s initiales.
        let mut late = Composition::blank("proj_late_open", "LateOpen");
        let track_id = late.tracks[0].track_id.clone();
        late.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_late", "track_id": track_id, "asset_id": "a1",
            "start_us": 2_000_000, "duration_us": 8_000_000, "source_in_us": 0
        })).unwrap());
        let rep = audit_composition_retention(&late);
        assert!(rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));

        // Cas 2 : un plan vidéo statique couvre 0–8 s sans keyframe ni effet.
        let mut frozen = Composition::blank("proj_static_open", "StaticOpen");
        let track_id = frozen.tracks[0].track_id.clone();
        frozen.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_static", "track_id": track_id, "asset_id": "a1",
            "start_us": 0, "duration_us": 8_000_000, "source_in_us": 0
        })).unwrap());
        let rep = audit_composition_retention(&frozen);
        assert!(rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));

        // Cas 3 : le même plan avec un keyframe dans la fenêtre n'est plus statique.
        frozen.keyframes.push(serde_json::from_value(serde_json::json!({
            "keyframe_id": "kf_open", "clip_id": "v_static", "property": "scale_x",
            "frame": 30, "value": 1.1, "interpolation": { "kind": "linear" }
        })).unwrap());
        let rep = audit_composition_retention(&frozen);
        assert!(!rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));
    }

    #[test]
    fn retention_audit_hook_window_ignores_late_keyframes_after_30s() {
        let mut comp = Composition::blank("proj_late_kf", "LateKF");
        comp.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_hook", "track_id": "Video", "asset_id": "a1",
            "start_us": 0, "duration_us": 3_000_000, "source_in_us": 0
        })).unwrap());
        comp.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_late", "track_id": "Video", "asset_id": "a2",
            "start_us": 45_000_000, "duration_us": 3_000_000, "source_in_us": 0
        })).unwrap());
        comp.keyframes.push(serde_json::from_value(serde_json::json!({
            "keyframe_id": "kf1", "clip_id": "v_late", "property": "scale_x",
            "frame": 30, "value": 1.1, "interpolation": { "kind": "linear" }
        })).unwrap());
        comp.keyframes.push(serde_json::from_value(serde_json::json!({
            "keyframe_id": "kf2", "clip_id": "v_late", "property": "scale_x",
            "frame": 60, "value": 1.2, "interpolation": { "kind": "linear" }
        })).unwrap());

        let rep = audit_composition_retention(&comp);
        assert!(rep.hotspots.iter().any(|h| h.code == "WEAK_HOOK"));
        assert!(rep.hook_score < 80);
    }
}
