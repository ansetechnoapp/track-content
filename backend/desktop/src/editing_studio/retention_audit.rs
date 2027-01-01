use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::composition::{AudioClipKind, ClipVisualVariations, Composition};
use super::copyright_audit::audit_composition_copyright;
use super::motion_craft_audit::detect_livescene_format_monotony;

pub const DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC: f64 = 4.5;
pub const DEFAULT_RETENTION_HOOK_WINDOW_SEC: f64 = 30.0;
/// Fenêtre d'ouverture contrôlée (0–5 s) : un visuel doit démarrer tôt et ne pas rester figé.
pub const EARLY_HOOK_WINDOW_SEC: f64 = 5.0;
/// Un visuel doit démarrer au plus tard à cet instant pour ouvrir le montage.
const OPENING_VISUAL_START_LIMIT_US: i64 = 1_500_000;
const SLOW_OPENING_HOOK_PENALTY: u8 = 10;
const SLIDESHOW_HOOK_MIN_IMAGES: usize = 2;
const SLIDESHOW_HOOK_PENALTY: u8 = 25;
/// Contrôle anti-diaporama sur le corps après le Hook (`00:30+`).
const BODY_SLIDESHOW_MIN_DURATION_US: i64 = 30_000_000;
const BODY_SLIDESHOW_MIN_IMAGES: usize = 4;
const MIN_BODY_MOTION_SHARE: f64 = 0.25;
const SLIDESHOW_BODY_PENALTY: u8 = 35;
const PING_PONG_WINDOW_US: i64 = 25_000_000;
const PING_PONG_PENALTY: u8 = 20;
const DEBUG_CARD_PENALTY: u8 = 25;
const BURNED_CAPTIONS_16X9_MIN_DURATION_SEC: f64 = 90.0;
const BURNED_CAPTIONS_16X9_MIN_CLIPS: usize = 6;
const BURNED_CAPTIONS_16X9_PENALTY: u8 = 20;
const CAPTIONS_OCCLUDED_PENALTY: u8 = 20;
const MIN_VISUAL_GAP_US: i64 = 500_000;
const VISUAL_GAP_PENALTY: u8 = 15;
const LIVESCENE_MONOTONY_PENALTY: u8 = 15;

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

/// Indique si `clip_id` est une scène vidéo 30 fps issue de Motion Craft / LiveScene.
pub fn is_motion_craft_animated_video_clip(comp: &Composition, clip_id: &str) -> bool {
    super::motion_craft_recipes::is_motion_craft_video_clip(comp, clip_id)
}

/// Détecte les marqueurs de cartes de travail / debug (`AUDIT #`, `PLAN #`, `WORKING_CARD`, etc.)
/// qui ne doivent jamais fuiter dans un montage ni un storyboard illustré.
pub fn contains_debug_card_marker(raw: &str) -> bool {
    let upper = raw.to_ascii_uppercase();
    upper.contains("AUDIT #")
        || upper.contains("AUDIT#")
        || upper.contains("PLAN #")
        || upper.contains("PLAN#")
        || upper.contains("WORKING_CARD")
        || upper.contains("WORKING CARD")
        || upper.contains("DEBUG_CARD")
        || upper.contains("[PLACEHOLDER]")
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
        || is_motion_craft_animated_video_clip(comp, clip_id)
}

fn overlap_after_cutoff(start_us: i64, duration_us: i64, cutoff_us: i64) -> i64 {
    let end_us = start_us.saturating_add(duration_us);
    if end_us <= cutoff_us {
        0
    } else {
        end_us.saturating_sub(start_us.max(cutoff_us))
    }
}

fn detect_body_slideshow_no_motion(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
    hook_window_us: i64,
    total_us: i64,
    hotspots: &mut Vec<RetentionHotspot>,
    pacing_score: &mut u8,
) {
    let mut body_image_count = 0usize;
    let mut body_image_us = 0i64;
    for im in &comp.image_clips {
        if !visible_tracks.contains(im.track_id.as_str())
            || comp.disabled_clip_ids.contains(&im.clip_id)
        {
            continue;
        }
        let ov = overlap_after_cutoff(im.start_us, im.duration_us, hook_window_us);
        if ov > 0 {
            body_image_count += 1;
            body_image_us = body_image_us.saturating_add(ov);
        }
    }

    let mut body_video_us = 0i64;
    for v in &comp.video_clips {
        if !visible_tracks.contains(v.track_id.as_str())
            || comp.disabled_clip_ids.contains(&v.clip_id)
        {
            continue;
        }
        body_video_us =
            body_video_us.saturating_add(overlap_after_cutoff(v.start_us, v.duration_us, hook_window_us));
    }

    let mut body_animated_graphic_us = 0i64;
    for g in &comp.graphic_clips {
        if !visible_tracks.contains(g.track_id.as_str())
            || comp.disabled_clip_ids.contains(&g.clip_id)
        {
            continue;
        }
        if g.box_style.vector_rig.is_some() || g.box_style.code_motion.is_some() {
            body_animated_graphic_us = body_animated_graphic_us
                .saturating_add(overlap_after_cutoff(g.start_us, g.duration_us, hook_window_us));
        }
    }

    let body_stage_action_count = comp
        .stage_actions
        .iter()
        .filter(|a| overlap_after_cutoff(a.start_us, a.duration_us, hook_window_us) > 0)
        .count();

    let body_total_us = body_image_us
        .saturating_add(body_video_us)
        .saturating_add(body_animated_graphic_us);
    if body_total_us < BODY_SLIDESHOW_MIN_DURATION_US || body_image_count < BODY_SLIDESHOW_MIN_IMAGES
    {
        return;
    }

    let body_motion_us = body_video_us.saturating_add(body_animated_graphic_us);
    let motion_share = body_motion_us as f64 / body_total_us as f64;
    if motion_share < MIN_BODY_MOTION_SHARE && body_stage_action_count == 0 {
        let still_pct = ((1.0 - motion_share) * 100.0).round();
        let motion_pct = (motion_share * 100.0).round();
        hotspots.push(RetentionHotspot {
            code: "SLIDESHOW_BODY_NO_MOTION".to_string(),
            severity: "error".to_string(),
            start_us: hook_window_us,
            duration_us: total_us.saturating_sub(hook_window_us),
            message: format!(
                "Corps après 00:30 en diaporama fixe ({still_pct:.0} % d'images PNG, seulement {motion_pct:.0} % de scènes animées 30 fps / vidéo ; minimum 25 % requis — le zoom Ken Burns sur PNG ne suffit pas)."
            ),
            suggested_command: "editing-studio motion craft-render <request.json>".to_string(),
        });
        *pacing_score = pacing_score.saturating_sub(SLIDESHOW_BODY_PENALTY).max(20);
    }
}

fn detect_image_ping_pong_loop(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
    hotspots: &mut Vec<RetentionHotspot>,
    pacing_score: &mut u8,
) {
    let asset_keys: HashMap<&str, String> = comp
        .assets
        .iter()
        .map(|asset| {
            let key = if !asset.sha256.trim().is_empty() {
                asset.sha256.trim().to_ascii_lowercase()
            } else if !asset.path.trim().is_empty() {
                asset.path.trim().to_ascii_lowercase().replace('\\', "/")
            } else {
                asset.asset_id.clone()
            };
            (asset.asset_id.as_str(), key)
        })
        .collect();

    let mut by_track: HashMap<&str, Vec<(&str, i64, i64, String)>> = HashMap::new();
    for im in &comp.image_clips {
        if !visible_tracks.contains(im.track_id.as_str())
            || comp.disabled_clip_ids.contains(&im.clip_id)
        {
            continue;
        }
        let key = asset_keys
            .get(im.asset_id.as_str())
            .cloned()
            .unwrap_or_else(|| im.asset_id.clone());
        by_track.entry(im.track_id.as_str()).or_default().push((
            im.clip_id.as_str(),
            im.start_us,
            im.start_us.saturating_add(im.duration_us),
            key,
        ));
    }

    let mut found: Option<(i64, i64, String)> = None;
    for clips in by_track.values_mut() {
        clips.sort_by_key(|(_, start_us, _, _)| *start_us);
        // Compacte les découpes contiguës d'une même image fixe (A, A, A -> A)
        // pour ne cibler que les vraies alternances ping-pong ou retours répétés.
        let mut runs: Vec<(&str, i64, i64, String)> = Vec::with_capacity(clips.len());
        for (clip_id, start_us, end_us, key) in clips.iter() {
            if let Some(last) = runs.last_mut()
                && last.3 == *key
                && start_us.saturating_sub(last.2) <= 50_000
            {
                last.2 = last.2.max(*end_us);
            } else {
                runs.push((*clip_id, *start_us, *end_us, key.clone()));
            }
        }
        for win in runs.windows(4) {
            if win[0].3 == win[2].3 && win[1].3 == win[3].3 && win[0].3 != win[1].3 {
                let start = win[0].1;
                let end = win[3].2;
                let msg = format!(
                    "Boucle ping-pong d'images fixes détectée ({} ↔ {}) : remplacer l'alternance répétitive par de vraies scènes animées.",
                    win[0].0, win[1].0
                );
                found = Some((start, end.saturating_sub(start), msg));
                break;
            }
        }
        if found.is_some() {
            break;
        }
        for start_idx in 0..runs.len() {
            let win_start = runs[start_idx].1;
            let mut counts: HashMap<&str, usize> = HashMap::new();
            let mut win_end = runs[start_idx].2;
            for item in &runs[start_idx..] {
                if item.2.saturating_sub(win_start) > PING_PONG_WINDOW_US {
                    break;
                }
                win_end = win_end.max(item.2);
                let count = counts.entry(item.3.as_str()).or_insert(0);
                *count += 1;
                if *count >= 3 {
                    let msg = "Répétition excessive d'une même image fixe (3+ retours en moins de 25 s) : varier les scènes visuelles.".to_string();
                    found = Some((win_start, win_end.saturating_sub(win_start), msg));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }

    if let Some((start_us, duration_us, message)) = found {
        hotspots.push(RetentionHotspot {
            code: "IMAGE_PING_PONG_LOOP".to_string(),
            severity: "error".to_string(),
            start_us,
            duration_us,
            message,
            suggested_command: "editing-studio motion craft-catalog".to_string(),
        });
        *pacing_score = pacing_score.saturating_sub(PING_PONG_PENALTY).max(20);
    }
}

fn detect_debug_card_in_timeline(
    comp: &Composition,
    visible_tracks: &HashSet<&str>,
    track_names: &HashMap<&str, &str>,
    hotspots: &mut Vec<RetentionHotspot>,
    pacing_score: &mut u8,
) {
    let assets_by_id: HashMap<&str, (&str, &str)> = comp
        .assets
        .iter()
        .map(|a| (a.asset_id.as_str(), (a.name.as_str(), a.path.as_str())))
        .collect();

    let mut flagged: Option<(i64, i64, String)> = None;
    for t in &comp.text_clips {
        if !visible_tracks.contains(t.track_id.as_str())
            || comp.disabled_clip_ids.contains(&t.clip_id)
        {
            continue;
        }
        let track_name = track_names.get(t.track_id.as_str()).copied().unwrap_or("");
        if track_name.eq_ignore_ascii_case("Script") {
            continue;
        }
        if contains_debug_card_marker(&t.text) {
            flagged = Some((
                t.start_us,
                t.duration_us,
                format!("Carte de travail / debug détectée sur le texte visible '{}'.", t.clip_id),
            ));
            break;
        }
    }

    if flagged.is_none() {
        for (clip_id, track_id, asset_id, start_us, duration_us) in comp
            .image_clips
            .iter()
            .map(|c| {
                (
                    c.clip_id.as_str(),
                    c.track_id.as_str(),
                    c.asset_id.as_str(),
                    c.start_us,
                    c.duration_us,
                )
            })
            .chain(comp.video_clips.iter().map(|c| {
                (
                    c.clip_id.as_str(),
                    c.track_id.as_str(),
                    c.asset_id.as_str(),
                    c.start_us,
                    c.duration_us,
                )
            }))
        {
            if !visible_tracks.contains(track_id) || comp.disabled_clip_ids.contains(clip_id) {
                continue;
            }
            if let Some(&(name, path)) = assets_by_id.get(asset_id)
                && (contains_debug_card_marker(name) || contains_debug_card_marker(path))
            {
                flagged = Some((
                    start_us,
                    duration_us,
                    format!(
                        "Média provisoire / carte de debug détecté sur le clip '{}' ({name}).",
                        clip_id
                    ),
                ));
                break;
            }
        }
    }

    if let Some((start_us, duration_us, message)) = flagged {
        hotspots.push(RetentionHotspot {
            code: "DEBUG_CARD_IN_TIMELINE".to_string(),
            severity: "error".to_string(),
            start_us,
            duration_us,
            message,
            suggested_command: "editing-studio timeline edit <request.json>".to_string(),
        });
        *pacing_score = pacing_score.saturating_sub(DEBUG_CARD_PENALTY).max(20);
    }
}

fn is_caption_track_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("légende")
        || lower.contains("legende")
        || lower.contains("caption")
        || lower.contains("sous-titre")
        || lower.contains("subtitle")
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
    let track_names: HashMap<&str, &str> = comp
        .tracks
        .iter()
        .map(|t| (t.track_id.as_str(), t.name.as_str()))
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
    let mut hook_motion_craft_count = 0usize;
    for c in &comp.video_clips {
        if visible_tracks.contains(c.track_id.as_str())
            && !comp.disabled_clip_ids.contains(&c.clip_id)
            && c.start_us < hook_window_us
        {
            has_visual_hook = true;
            hook_visual_ids.insert(c.clip_id.as_str());
            if is_motion_craft_animated_video_clip(comp, &c.clip_id) {
                hook_motion_craft_count += 1;
            }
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
    let hook_events =
        hook_text_count + hook_kf_count + hook_action_count + hook_trans_count + hook_motion_craft_count;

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

    let hook_image_count = comp
        .image_clips
        .iter()
        .filter(|c| {
            visible_tracks.contains(c.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&c.clip_id)
                && c.start_us < hook_window_us
        })
        .count();
    let hook_video_count = comp
        .video_clips
        .iter()
        .filter(|c| {
            visible_tracks.contains(c.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&c.clip_id)
                && c.start_us < hook_window_us
        })
        .count();
    let hook_animated_graphic_count = comp
        .graphic_clips
        .iter()
        .filter(|g| {
            visible_tracks.contains(g.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&g.clip_id)
                && g.start_us < hook_window_us
                && (g.box_style.vector_rig.is_some()
                    || g.box_style.code_motion.is_some()
                    || comp.keyframes.iter().any(|k| k.clip_id == g.clip_id))
        })
        .count();
    if hook_image_count >= SLIDESHOW_HOOK_MIN_IMAGES
        && hook_video_count == 0
        && hook_animated_graphic_count == 0
        && hook_action_count == 0
    {
        hotspots.push(RetentionHotspot {
            code: "SLIDESHOW_HOOK_NO_MOTION".to_string(),
            severity: "warning".to_string(),
            start_us: 0,
            duration_us: hook_window_us,
            message: "Hook 0-30 s composé uniquement d'images fixes (diaporama) sans vidéo ni animation 30 fps.".to_string(),
            suggested_command: "editing-studio timeline insert-media <clip_30fps.mp4>".to_string(),
        });
        hook_score = hook_score.saturating_sub(SLIDESHOW_HOOK_PENALTY);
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
    let mut pacing_score = (100usize.saturating_sub(static_count * 25)).max(20) as u8;

    detect_body_slideshow_no_motion(
        comp,
        &visible_tracks,
        hook_window_us,
        total_us,
        &mut hotspots,
        &mut pacing_score,
    );
    detect_image_ping_pong_loop(comp, &visible_tracks, &mut hotspots, &mut pacing_score);
    detect_debug_card_in_timeline(
        comp,
        &visible_tracks,
        &track_names,
        &mut hotspots,
        &mut pacing_score,
    );

    if let Some(mono) = detect_livescene_format_monotony(comp, &visible_tracks) {
        hotspots.push(RetentionHotspot {
            code: "LIVESCENE_FORMAT_MONOTONY".to_string(),
            severity: "warning".to_string(),
            start_us: mono.start_us,
            duration_us: mono.duration_us,
            message: format!(
                "{} scènes LiveScene consécutives utilisent le même format '{}' (S_max <= 2 recommandé) : alterner avec un autre archétype ou un B-roll.",
                mono.count, mono.signature
            ),
            suggested_command: "editing-studio motion craft-catalog".to_string(),
        });
        pacing_score = pacing_score.saturating_sub(LIVESCENE_MONOTONY_PENALTY).max(20);
    }

    let max_audio_end_us = comp
        .audio_clips
        .iter()
        .filter(|a| {
            visible_tracks.contains(a.track_id.as_str())
                && !comp.disabled_clip_ids.contains(&a.clip_id)
        })
        .map(|a| a.start_us + a.duration_us)
        .max()
        .unwrap_or(0);
    if has_audio_hook && has_visual_hook && max_audio_end_us > 0 {
        let probe_end_us = hook_window_us.min(max_audio_end_us);
        let mut intervals: Vec<(i64, i64)> = comp
            .video_clips
            .iter()
            .filter(|c| {
                visible_tracks.contains(c.track_id.as_str())
                    && !comp.disabled_clip_ids.contains(&c.clip_id)
            })
            .map(|c| (c.start_us, c.start_us + c.duration_us))
            .chain(
                comp.image_clips
                    .iter()
                    .filter(|c| {
                        visible_tracks.contains(c.track_id.as_str())
                            && !comp.disabled_clip_ids.contains(&c.clip_id)
                    })
                    .map(|c| (c.start_us, c.start_us + c.duration_us)),
            )
            .chain(
                comp.graphic_clips
                    .iter()
                    .filter(|c| {
                        visible_tracks.contains(c.track_id.as_str())
                            && !comp.disabled_clip_ids.contains(&c.clip_id)
                    })
                    .map(|c| (c.start_us, c.start_us + c.duration_us)),
            )
            .filter(|(s, e)| *s < probe_end_us && *e > 0)
            .map(|(s, e)| (s.max(0), e.min(probe_end_us)))
            .collect();
        intervals.sort_by_key(|(s, _)| *s);
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (s, e) in intervals {
            if let Some(last) = merged.last_mut()
                && s <= last.1
            {
                last.1 = last.1.max(e);
            } else {
                merged.push((s, e));
            }
        }
        let mut cursor = 0i64;
        let mut best_gap: Option<(i64, i64)> = None;
        for (s, e) in merged {
            if s > cursor {
                let len = s - cursor;
                if best_gap.is_none_or(|(gs, ge)| len > ge - gs) {
                    best_gap = Some((cursor, s));
                }
            }
            cursor = cursor.max(e);
        }
        if probe_end_us > cursor {
            let len = probe_end_us - cursor;
            if best_gap.is_none_or(|(gs, ge)| len > ge - gs) {
                best_gap = Some((cursor, probe_end_us));
            }
        }
        if let Some((gap_start, gap_end)) = best_gap
            && gap_end - gap_start >= MIN_VISUAL_GAP_US
        {
            let gap_dur = gap_end - gap_start;
            hotspots.push(RetentionHotspot {
                code: "VISUAL_GAP_DETECTED".to_string(),
                severity: "warning".to_string(),
                start_us: gap_start,
                duration_us: gap_dur,
                message: format!(
                    "Trou visuel de {:.1} s détecté pendant la narration dans le Hook ({:.1}s–{:.1}s).",
                    gap_dur as f64 / 1_000_000.0,
                    gap_start as f64 / 1_000_000.0,
                    gap_end as f64 / 1_000_000.0
                ),
                suggested_command: "editing-studio timeline insert-media <request.json>".to_string(),
            });
            pacing_score = pacing_score.saturating_sub(VISUAL_GAP_PENALTY).max(20);
        }
    }

    let active_audio = || {
        comp.audio_clips
            .iter()
            .filter(|clip| !comp.disabled_clip_ids.contains(&clip.clip_id))
    };
    let active_audio_tracks: HashSet<&str> =
        active_audio().map(|clip| clip.track_id.as_str()).collect();
    let has_sfx_or_music = active_audio_tracks.len() >= 2
        || active_audio()
            .any(|clip| matches!(clip.kind, AudioClipKind::Effect | AudioClipKind::Music));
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
    } else if has_sfx_or_music {
        100
    } else {
        // Voix seule, sans bruitage ni musique.
        85
    };

    let is_landscape_16x9 = comp.width >= comp.height;
    let has_synced_passages = !comp.text_audio.passages.is_empty();
    let mut captions_score: u8 = if comp.text_clips.is_empty() {
        if is_landscape_16x9 && has_synced_passages {
            100
        } else {
            hotspots.push(RetentionHotspot {
                code: "MISSING_CAPTIONS".to_string(),
                severity: "info".to_string(),
                start_us: 0,
                duration_us: total_us.min(5_000_000),
                message: "Aucune légende / sous-titre détecté.".to_string(),
                suggested_command: "editing-studio captions generate --language fr --style doc_clean".to_string(),
            });
            40
        }
    } else {
        100
    };

    if is_landscape_16x9 && total_duration_sec >= BURNED_CAPTIONS_16X9_MIN_DURATION_SEC {
        let burned_caption_clips: Vec<&super::composition::TextClip> = comp
            .text_clips
            .iter()
            .filter(|t| {
                visible_tracks.contains(t.track_id.as_str())
                    && !comp.disabled_clip_ids.contains(&t.clip_id)
                    && track_names
                        .get(t.track_id.as_str())
                        .is_some_and(|name| is_caption_track_name(name))
            })
            .collect();
        if burned_caption_clips.len() >= BURNED_CAPTIONS_16X9_MIN_CLIPS {
            let first_start = burned_caption_clips
                .iter()
                .map(|c| c.start_us)
                .min()
                .unwrap_or(0);
            hotspots.push(RetentionHotspot {
                code: "BURNED_CAPTIONS_ON_LANDSCAPE_16X9".to_string(),
                severity: "warning".to_string(),
                start_us: first_start,
                duration_us: total_us.saturating_sub(first_start),
                message: format!(
                    "{} sous-titres brûlés sur un format long 16:9 : masquer la piste Légendes Auto et exporter un fichier .srt natif YouTube corrigé par glossaire.",
                    burned_caption_clips.len()
                ),
                suggested_command: "editing-studio captions export-srt".to_string(),
            });
            captions_score = captions_score.saturating_sub(BURNED_CAPTIONS_16X9_PENALTY);
        }
    }

    let track_index: HashMap<&str, (usize, &str)> = comp
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, t)| (t.track_id.as_str(), (idx, t.name.as_str())))
        .collect();
    let mut first_occlusion: Option<(i64, i64)> = None;
    'outer: for t in &comp.text_clips {
        if !visible_tracks.contains(t.track_id.as_str())
            || comp.disabled_clip_ids.contains(&t.clip_id)
        {
            continue;
        }
        let Some(&(text_idx, text_name)) = track_index.get(t.track_id.as_str()) else {
            continue;
        };
        if text_name.eq_ignore_ascii_case("Script") {
            continue;
        }
        let t_start = t.start_us;
        let t_end = t.start_us + t.duration_us;
        for (v_track, v_clip, v_start, v_end) in comp
            .image_clips
            .iter()
            .map(|c| (c.track_id.as_str(), c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us))
            .chain(
                comp.video_clips
                    .iter()
                    .map(|c| (c.track_id.as_str(), c.clip_id.as_str(), c.start_us, c.start_us + c.duration_us)),
            )
        {
            if !visible_tracks.contains(v_track) || comp.disabled_clip_ids.contains(v_clip) {
                continue;
            }
            let Some(&(visual_idx, _)) = track_index.get(v_track) else {
                continue;
            };
            if visual_idx < text_idx && v_start < t_end && t_start < v_end {
                let ov_start = t_start.max(v_start);
                let ov_end = t_end.min(v_end);
                first_occlusion = Some((ov_start, ov_end - ov_start));
                break 'outer;
            }
        }
    }
    if let Some((start_us, duration_us)) = first_occlusion {
        hotspots.push(RetentionHotspot {
            code: "CAPTIONS_OCCLUDED_BY_VISUAL".to_string(),
            severity: "warning".to_string(),
            start_us,
            duration_us,
            message: "Des visuels opaques recouvrent la piste de légendes/texte (placez la piste Légendes en index 0 de comp.tracks).".to_string(),
            suggested_command: "editing-studio captions style-batch --style doc_clean".to_string(),
        });
        captions_score = captions_score.saturating_sub(CAPTIONS_OCCLUDED_PENALTY);
    }

    let cr = audit_composition_copyright(comp);
    let monetization_score = cr.monetization_score as i32;
    let retention_score = ((hook_score as u16 + pacing_score as u16 + audio_score as u16 + captions_score as u16) / 4) as u8;
    let has_quality_blocker = hotspots.iter().any(|h| h.severity == "error");
    let verdict = if cr.blocker_count > 0 {
        "Bloqué monétisation — corriger les droits d'auteur".to_string()
    } else if has_quality_blocker {
        "Bloqué qualité visuelle — corriger les défauts bloquants".to_string()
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
        ok: cr.blocker_count == 0 && !has_quality_blocker && retention_score >= 75,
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
    use crate::editing_studio::composition::{CompositionAsset, CompositionAssetKind, VideoClip};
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
    fn retention_audit_recognizes_motion_craft_clips_natively_without_fake_keyframes() {
        let mut comp = Composition::blank("proj_mc_nat", "MC");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "a_mc".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "stacked_ui_cards_b9f8b4de3e52.mp4".to_owned(),
            path: "medias/00000020/01_sources/motion_craft/stacked_ui_cards_b9f8b4de3e52.mp4".to_owned(),
            sha256: String::new(),
            duration_us: 7_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "mc_1".to_owned(),
            asset_id: "a_mc".to_owned(),
            track_id,
            start_us: 0,
            duration_us: 7_000_000,
            source_in_us: 0,
        });
        assert!(comp.keyframes.is_empty());
        let rep = audit_composition_retention(&comp);
        assert!(!rep.hotspots.iter().any(|h| h.code == "STATIC_HOLD_TOO_LONG"));
        assert!(!rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));
    }

    #[test]
    fn retention_audit_flags_livescene_format_monotony_at_three_consecutive_clips() {
        use crate::editing_studio::motion_craft::MotionCraftComponentId;
        use crate::editing_studio::motion_craft_recipes::MotionCraftClipRecipe;

        let mut comp = Composition::blank("proj_mono_ret", "MonoRet");
        let track_id = comp.tracks[0].track_id.clone();
        for i in 0..3 {
            let cid = format!("mc_{i}");
            comp.video_clips.push(VideoClip {
                clip_id: cid.clone(),
                asset_id: format!("a_{i}"),
                track_id: track_id.clone(),
                start_us: i * 3_000_000,
                duration_us: 3_000_000,
                source_in_us: 0,
            });
            comp.motion_craft_recipes.insert(
                cid,
                MotionCraftClipRecipe {
                    component: MotionCraftComponentId::StackedUiCards,
                    duration_sec: 3.0,
                    fps: 30,
                    aspect_ratio: "16:9".to_owned(),
                    width: 1920,
                    height: 1080,
                    channel_id: None,
                    params: serde_json::json!({ "cards": [] }),
                    scene_overrides: None,
                    design_tokens_override: None,
                    linked_sfx_clip_ids: Vec::new(),
                    output_mp4_path: String::new(),
                    cache_key: String::new(),
                    updated_at_ms: 0,
                    source_in_sec: 0.0,
                    scene_duration_sec: None,
                    mp4_dirty: false,
                },
            );
        }
        let rep = audit_composition_retention(&comp);
        assert!(
            rep.hotspots
                .iter()
                .any(|h| h.code == "LIVESCENE_FORMAT_MONOTONY"),
            "{:?}",
            rep.hotspots
        );
    }

    #[test]
    fn landscape_16x9_with_passages_does_not_penalize_missing_burned_captions() {
        let mut comp = Composition::blank("proj_16x9_srt", "Clean16x9");
        comp.width = 1920;
        comp.height = 1080;
        comp.text_audio.passages.push(
            serde_json::from_value(serde_json::json!({
                "passage_id": "pas_1",
                "text": "Dix mille unités par mois.",
                "start_us": 0,
                "end_us": 2_000_000,
                "timing_source": "imported",
                "source_clip_ids": []
            }))
            .unwrap(),
        );
        assert!(comp.text_clips.is_empty());
        let rep_16x9 = audit_composition_retention(&comp);
        assert_eq!(rep_16x9.captions_score, 100);
        assert!(!rep_16x9.hotspots.iter().any(|h| h.code == "MISSING_CAPTIONS"));

        comp.width = 1080;
        comp.height = 1920;
        let rep_9x16 = audit_composition_retention(&comp);
        assert_eq!(rep_9x16.captions_score, 40);
        assert!(rep_9x16.hotspots.iter().any(|h| h.code == "MISSING_CAPTIONS"));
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
        let mut late = Composition::blank("proj_late_open", "LateOpen");
        let track_id = late.tracks[0].track_id.clone();
        late.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_late", "track_id": track_id, "asset_id": "a1",
            "start_us": 2_000_000, "duration_us": 8_000_000, "source_in_us": 0
        })).unwrap());
        let rep = audit_composition_retention(&late);
        assert!(rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));

        let mut frozen = Composition::blank("proj_static_open", "StaticOpen");
        let track_id = frozen.tracks[0].track_id.clone();
        frozen.video_clips.push(serde_json::from_value(serde_json::json!({
            "clip_id": "v_static", "track_id": track_id, "asset_id": "a1",
            "start_us": 0, "duration_us": 8_000_000, "source_in_us": 0
        })).unwrap());
        let rep = audit_composition_retention(&frozen);
        assert!(rep.hotspots.iter().any(|h| h.code == "SLOW_OPENING_HOOK"));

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

    #[test]
    fn retention_audit_flags_slideshow_hook_without_video_or_animated_graphics() {
        let mut comp = Composition::blank("proj_slideshow", "Slideshow");
        let track_id = comp.tracks[0].track_id.clone();
        for i in 0..3 {
            comp.image_clips.push(
                serde_json::from_value(serde_json::json!({
                    "clip_id": format!("im_{i}"),
                    "track_id": track_id,
                    "asset_id": format!("a_{i}"),
                    "start_us": i * 10_000_000,
                    "duration_us": 10_000_000
                }))
                .unwrap(),
            );
        }
        let rep_before = audit_composition_retention(&comp);
        assert!(rep_before.hotspots.iter().any(|h| h.code == "SLIDESHOW_HOOK_NO_MOTION"));

        comp.video_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "v_motion",
                "track_id": track_id,
                "asset_id": "a_vid",
                "start_us": 0,
                "duration_us": 5_000_000,
                "source_in_us": 0
            }))
            .unwrap(),
        );
        let rep_after = audit_composition_retention(&comp);
        assert!(!rep_after.hotspots.iter().any(|h| h.code == "SLIDESHOW_HOOK_NO_MOTION"));
        assert!(rep_after.hook_score > rep_before.hook_score);
    }

    #[test]
    fn retention_audit_flags_captions_occluded_by_visual_track_above() {
        use crate::editing_studio::auto_captions::{
            CaptionSegment, CaptionStylePreset, insert_caption_segments_into_composition,
        };
        use crate::editing_studio::composition::CompositionTrack;

        let mut comp = Composition::blank("proj_zorder", "ZOrder");
        let video_track = comp.tracks[0].track_id.clone();
        let cap_track = "cap_track_low".to_string();
        comp.tracks.push(CompositionTrack {
            track_id: cap_track.clone(),
            name: "Légendes Auto".to_string(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.video_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "v1",
                "track_id": video_track,
                "asset_id": "a_vid",
                "start_us": 0,
                "duration_us": 10_000_000,
                "source_in_us": 0
            }))
            .unwrap(),
        );
        comp.text_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "t1",
                "track_id": cap_track,
                "start_us": 1_000_000,
                "duration_us": 4_000_000,
                "text": "Sous-titre test",
                "font_size_px": 42.0,
                "color_hex": "#FFFFFF",
                "x_percent": 50.0,
                "y_percent": 85.0,
                "alignment": "center",
                "bold": true
            }))
            .unwrap(),
        );
        let rep_occluded = audit_composition_retention(&comp);
        assert!(rep_occluded.hotspots.iter().any(|h| h.code == "CAPTIONS_OCCLUDED_BY_VISUAL"));

        let _ = insert_caption_segments_into_composition(
            &mut comp,
            &[CaptionSegment {
                start_us: 5_000_000,
                end_us: 8_000_000,
                text: "Nouveau sous-titre".to_string(),
            }],
            CaptionStylePreset::DocClean,
            0,
        )
        .unwrap();
        assert_eq!(comp.tracks[0].name, "Légendes Auto");
        let rep_fixed = audit_composition_retention(&comp);
        assert!(!rep_fixed.hotspots.iter().any(|h| h.code == "CAPTIONS_OCCLUDED_BY_VISUAL"));
    }

    #[test]
    fn retention_audit_flags_visual_gap_during_audio_hook() {
        use crate::editing_studio::composition::CompositionTrack;

        let mut comp = Composition::blank("proj_gap", "Gap");
        let track_id = comp.tracks[0].track_id.clone();
        comp.tracks.push(CompositionTrack {
            track_id: "voiceover".to_string(),
            name: "Voix off".to_string(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.audio_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "vo1",
                "asset_id": "a_vo",
                "track_id": "voiceover",
                "kind": "voiceover",
                "start_us": 0,
                "duration_us": 30_000_000,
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
        comp.video_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "v_short",
                "track_id": track_id,
                "asset_id": "a_vid",
                "start_us": 0,
                "duration_us": 27_000_000,
                "source_in_us": 0
            }))
            .unwrap(),
        );
        let rep_gap = audit_composition_retention(&comp);
        let gap = rep_gap
            .hotspots
            .iter()
            .find(|h| h.code == "VISUAL_GAP_DETECTED")
            .expect("VISUAL_GAP_DETECTED attendu");
        assert_eq!(gap.start_us, 27_000_000);
        assert_eq!(gap.duration_us, 3_000_000);

        comp.video_clips[0].duration_us = 30_000_000;
        let rep_full = audit_composition_retention(&comp);
        assert!(!rep_full.hotspots.iter().any(|h| h.code == "VISUAL_GAP_DETECTED"));
    }

    #[test]
    fn retention_score_distinguishes_rich_montage_from_voice_only_and_reaches_100() {
        let mut comp = Composition::blank("proj_rich", "Riche");
        let track_id = comp.tracks[0].track_id.clone();
        let audio = |clip_id: &str, kind: &str| -> serde_json::Value {
            serde_json::json!({
                "clip_id": clip_id, "asset_id": "a_audio", "track_id": track_id, "kind": kind,
                "start_us": 0, "duration_us": 8_000_000, "source_in_us": 0,
                "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
            })
        };
        for (index, start_us) in [0, 4_000_000].into_iter().enumerate() {
            comp.assets.push(
                serde_json::from_value(serde_json::json!({
                    "asset_id": format!("a_{index}"), "kind": "video",
                    "name": format!("kinetic_stat_hero_{index}.mp4"),
                    "path": format!("medias/x/motion_craft/kinetic_stat_hero_{index}.mp4"),
                    "sha256": "", "duration_us": 4_000_000
                }))
                .unwrap(),
            );
            comp.video_clips.push(VideoClip {
                clip_id: format!("v_{index}"),
                asset_id: format!("a_{index}"),
                track_id: track_id.clone(),
                start_us,
                duration_us: 4_000_000,
                source_in_us: 0,
            });
        }
        comp.text_audio.passages.push(
            serde_json::from_value(serde_json::json!({
                "passage_id": "pas_1", "text": "Dix mille unités par mois.",
                "start_us": 0, "end_us": 2_000_000,
                "timing_source": "imported", "source_clip_ids": []
            }))
            .unwrap(),
        );
        comp.audio_clips
            .push(serde_json::from_value(audio("voix", "voiceover")).unwrap());
        let voice_only = audit_composition_retention(&comp);
        assert_eq!(voice_only.audio_score, 85);
        assert!(voice_only.retention_score < 100);

        comp.audio_clips
            .push(serde_json::from_value(audio("sfx", "effect")).unwrap());
        let rich = audit_composition_retention(&comp);
        assert_eq!(rich.audio_score, 100);
        assert_eq!(rich.retention_score, 100, "{:?}", rich.hotspots);

        // Un bruitage désactivé ne compte pas.
        comp.disabled_clip_ids.insert("sfx".to_owned());
        assert_eq!(audit_composition_retention(&comp).audio_score, 85);
    }

    #[test]
    fn retention_audit_blocks_body_slideshow_even_with_ken_burns_keyframes() {
        let mut comp = Composition::blank("proj_body_slide", "BodySlide");
        let track_id = comp.tracks[0].track_id.clone();
        // Hook 0–30 s en vidéo 30 fps (conforme).
        comp.assets.push(CompositionAsset {
            asset_id: "a_hook".to_owned(),
            kind: CompositionAssetKind::Video,
            name: "hook_motion.mp4".to_owned(),
            path: "medias/x/motion_craft/hook_motion.mp4".to_owned(),
            sha256: "h".repeat(64),
            duration_us: 30_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        comp.video_clips.push(VideoClip {
            clip_id: "v_hook".to_owned(),
            asset_id: "a_hook".to_owned(),
            track_id: track_id.clone(),
            start_us: 0,
            duration_us: 30_000_000,
            source_in_us: 0,
        });
        // Corps 30–90 s composé uniquement de 20 PNG fixes avec zoom Ken Burns (doit bloquer !).
        for i in 0..20 {
            let cid = format!("im_body_{i}");
            let aid = format!("a_body_{i}");
            comp.assets.push(CompositionAsset {
                asset_id: aid.clone(),
                kind: CompositionAssetKind::Image,
                name: format!("Slide {i}"),
                path: format!("visuals/slide_{i}.png"),
                sha256: format!("{i:064}"),
                duration_us: 3_000_000,
                width: 1920,
                height: 1080,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            comp.image_clips.push(
                serde_json::from_value(serde_json::json!({
                    "clip_id": cid,
                    "track_id": track_id,
                    "asset_id": aid,
                    "start_us": 30_000_000 + i * 3_000_000,
                    "duration_us": 3_000_000
                }))
                .unwrap(),
            );
            comp.keyframes.push(
                serde_json::from_value(serde_json::json!({
                    "keyframe_id": format!("kf_{i}_0"),
                    "clip_id": format!("im_body_{i}"),
                    "property": "scale_x",
                    "frame": 0,
                    "value": 1.0
                }))
                .unwrap(),
            );
            comp.keyframes.push(
                serde_json::from_value(serde_json::json!({
                    "keyframe_id": format!("kf_{i}_1"),
                    "clip_id": format!("im_body_{i}"),
                    "property": "scale_x",
                    "frame": 60,
                    "value": 1.05
                }))
                .unwrap(),
            );
        }

        let blocked = audit_composition_retention(&comp);
        assert!(!blocked.ok, "un corps 100 % diaporama PNG doit bloquer ok");
        assert!(
            blocked
                .hotspots
                .iter()
                .any(|h| h.code == "SLIDESHOW_BODY_NO_MOTION" && h.severity == "error"),
            "{:?}",
            blocked.hotspots
        );

        // Ajout de 20 s de scènes vidéo 30 fps sur le corps (>= 25 %) -> lève SLIDESHOW_BODY_NO_MOTION.
        comp.video_clips.push(VideoClip {
            clip_id: "v_body_motion".to_owned(),
            asset_id: "a_hook".to_owned(),
            track_id,
            start_us: 30_000_000,
            duration_us: 25_000_000,
            source_in_us: 0,
        });
        let unblocked = audit_composition_retention(&comp);
        assert!(
            !unblocked
                .hotspots
                .iter()
                .any(|h| h.code == "SLIDESHOW_BODY_NO_MOTION")
        );
    }

    #[test]
    fn retention_audit_blocks_ping_pong_loop_debug_cards_and_warns_burned_16x9_captions() {
        use crate::editing_studio::composition::CompositionTrack;

        let mut comp = Composition::blank("proj_qg_body", "QGBody");
        comp.width = 1920;
        comp.height = 1080;
        let track_id = comp.tracks[0].track_id.clone();
        comp.tracks.push(CompositionTrack {
            track_id: "cap_1".to_owned(),
            name: "Légendes Auto".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });

        for (aid, name) in [("a_a", "AUDIT #04 — Make"), ("a_b", "Scene B")] {
            comp.assets.push(CompositionAsset {
                asset_id: aid.to_owned(),
                kind: CompositionAssetKind::Image,
                name: name.to_owned(),
                path: format!("visuals/{aid}.png"),
                sha256: format!("{aid:0<64}"),
                duration_us: 3_000_000,
                width: 1920,
                height: 1080,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
        }
        // Ping-pong A -> B -> A -> B + durée totale 100 s pour tester les sous-titres brûlés 16:9.
        for (idx, aid) in ["a_a", "a_b", "a_a", "a_b"].iter().enumerate() {
            comp.image_clips.push(
                serde_json::from_value(serde_json::json!({
                    "clip_id": format!("pp_{idx}"),
                    "track_id": track_id,
                    "asset_id": aid,
                    "start_us": (idx as i64) * 3_000_000,
                    "duration_us": 3_000_000
                }))
                .unwrap(),
            );
        }
        comp.video_clips.push(VideoClip {
            clip_id: "v_long".to_owned(),
            asset_id: "a_vid".to_owned(),
            track_id: track_id.clone(),
            start_us: 12_000_000,
            duration_us: 90_000_000,
            source_in_us: 0,
        });
        for i in 0..6 {
            comp.text_clips.push(
                serde_json::from_value(serde_json::json!({
                    "clip_id": format!("cap_txt_{i}"),
                    "track_id": "cap_1",
                    "start_us": (i as i64) * 5_000_000,
                    "duration_us": 4_000_000,
                    "text": "Sous-titre brûlé sur 16:9",
                    "font_size_px": 42.0,
                    "color_hex": "#FFFFFF",
                    "x_percent": 50.0,
                    "y_percent": 88.0,
                    "alignment": "center",
                    "bold": true
                }))
                .unwrap(),
            );
        }

        let rep = audit_composition_retention(&comp);
        assert!(!rep.ok);
        assert!(rep.hotspots.iter().any(|h| h.code == "IMAGE_PING_PONG_LOOP"));
        assert!(rep.hotspots.iter().any(|h| h.code == "DEBUG_CARD_IN_TIMELINE"));
        assert!(
            rep.hotspots
                .iter()
                .any(|h| h.code == "BURNED_CAPTIONS_ON_LANDSCAPE_16X9")
        );
    }

    #[test]
    fn contiguous_same_image_splits_do_not_trigger_false_ping_pong_loop() {
        let mut comp = Composition::blank("proj_contiguous_split", "ContiguousSplit");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(CompositionAsset {
            asset_id: "a_same".to_owned(),
            kind: CompositionAssetKind::Image,
            name: "Scene.png".to_owned(),
            path: "visuals/scene.png".to_owned(),
            sha256: "a".repeat(64),
            duration_us: 3_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        for i in 0..6 {
            comp.image_clips.push(
                serde_json::from_value(serde_json::json!({
                    "clip_id": format!("c_{i}"),
                    "track_id": track_id,
                    "asset_id": "a_same",
                    "start_us": i * 500_000,
                    "duration_us": 500_000
                }))
                .unwrap(),
            );
        }
        let rep = audit_composition_retention(&comp);
        assert!(
            !rep.hotspots.iter().any(|h| h.code == "IMAGE_PING_PONG_LOOP"),
            "des découpes contiguës identiques ne sont pas un ping-pong : {:?}",
            rep.hotspots
        );
    }
}
