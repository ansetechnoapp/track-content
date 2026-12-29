//! Faits locaux déterministes et génération des codes de contrôle anti-hallucination.
//!
//! Chaque fenêtre de 10 s d'un aperçu local reçoit un code lisible de 4 caractères
//! gravé dans une bande de 24 px sous l'image (Lot V2) et vérifié au retour (Lot V1).

use super::contract::MissionVideoRef;
use super::sha256_hex;
use crate::editing_studio::Composition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const CONTROL_CODE_WINDOW_MS: i64 = 10_000;
const CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlCodeWindow {
    pub index: u32,
    pub start_ms: i64,
    pub end_ms: i64,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LocalVideoFacts {
    pub expected_duration_ms: i64,
    pub control_codes: Vec<ControlCodeWindow>,
    pub clip_boundaries_ms: Vec<i64>,
    pub expected_on_screen_tokens: Vec<String>,
    pub expected_transcript_tokens: Vec<String>,
    pub allowed_tools: Vec<String>,
    pub is_our_video: bool,
    pub is_vertical_short: bool,
    pub distinct_reference_creators: usize,
}

/// Faits propres à UNE vidéo de la mission : sa durée, son format, et les preuves gravées
/// (codes, coupes, textes) seulement pour nos vidéos, car une référence publique n'en porte pas.
pub fn facts_for_video(mission_facts: &LocalVideoFacts, video: &MissionVideoRef) -> LocalVideoFacts {
    let mut facts = mission_facts.clone();
    facts.is_our_video = video.is_our_video;
    facts.is_vertical_short = video.is_vertical_short;
    if video.duration_ms > 0 {
        facts.expected_duration_ms = video.duration_ms;
    } else if !video.is_our_video {
        facts.expected_duration_ms = 0;
    }
    if video.is_our_video {
        let end = facts.expected_duration_ms;
        facts.control_codes.retain(|window| window.start_ms < end);
    } else {
        facts.control_codes.clear();
        facts.clip_boundaries_ms.clear();
        facts.expected_on_screen_tokens.clear();
        facts.expected_transcript_tokens.clear();
    }
    facts
}

/// Génère une suite stable de codes lisibles (sans 0/O/1/I) toutes les 10 s
/// à partir de `mission_id` et d'un sel optionnel.
pub fn generate_control_codes(
    mission_id: &str,
    salt: &str,
    duration_ms: i64,
) -> Vec<ControlCodeWindow> {
    let clamped = duration_ms.max(0);
    if clamped == 0 {
        return Vec::new();
    }
    let windows = ((clamped - 1) / CONTROL_CODE_WINDOW_MS) + 1;
    let mut out = Vec::with_capacity(windows as usize);
    for idx in 0..windows {
        let start_ms = idx * CONTROL_CODE_WINDOW_MS;
        let end_ms = ((idx + 1) * CONTROL_CODE_WINDOW_MS).min(clamped);
        let seed = format!("{mission_id}:{salt}:{idx}:{start_ms}");
        let hash = sha256_hex(seed.as_bytes());
        let bytes = hash.as_bytes();
        let mut code = String::with_capacity(4);
        for slot in 0..4 {
            let pair = u8::from_str_radix(
                std::str::from_utf8(&bytes[slot * 2..slot * 2 + 2]).unwrap_or("00"),
                16,
            )
            .unwrap_or(0);
            let ch = CODE_ALPHABET[(pair as usize) % CODE_ALPHABET.len()] as char;
            code.push(ch);
        }
        out.push(ControlCodeWindow {
            index: idx as u32,
            start_ms,
            end_ms,
            code,
        });
    }
    out
}

/// Extrait les bornes temporelles réelles et mots à l'écran d'une composition Studio.
pub fn extract_composition_facts(
    mission_id: &str,
    salt: &str,
    composition: &Composition,
    range_ms: Option<(i64, i64)>,
) -> LocalVideoFacts {
    let full_ms = (composition.duration_us() / 1_000).max(0);
    let (start_ms, end_ms) = match range_ms {
        Some((s, e)) if e > s => (s.max(0), e.min(full_ms.max(e))),
        _ => (0, full_ms),
    };
    let duration_ms = (end_ms - start_ms).max(0);
    let disabled = &composition.disabled_clip_ids;
    let mut boundaries = BTreeSet::new();
    let mut tokens = BTreeSet::new();

    for clip in &composition.video_clips {
        if disabled.contains(&clip.clip_id) {
            continue;
        }
        let s = clip.start_us / 1_000;
        let e = (clip.start_us + clip.duration_us) / 1_000;
        if e > start_ms && s < end_ms {
            boundaries.insert((s - start_ms).max(0));
            boundaries.insert((e - start_ms).min(duration_ms));
        }
    }
    for clip in &composition.image_clips {
        if disabled.contains(&clip.clip_id) {
            continue;
        }
        let s = clip.start_us / 1_000;
        let e = (clip.start_us + clip.duration_us) / 1_000;
        if e > start_ms && s < end_ms {
            boundaries.insert((s - start_ms).max(0));
            boundaries.insert((e - start_ms).min(duration_ms));
        }
    }
    for clip in &composition.graphic_clips {
        if disabled.contains(&clip.clip_id) {
            continue;
        }
        let s = clip.start_us / 1_000;
        let e = (clip.start_us + clip.duration_us) / 1_000;
        if e > start_ms && s < end_ms {
            boundaries.insert((s - start_ms).max(0));
            boundaries.insert((e - start_ms).min(duration_ms));
        }
    }
    for clip in &composition.text_clips {
        if disabled.contains(&clip.clip_id) {
            continue;
        }
        let s = clip.start_us / 1_000;
        let e = (clip.start_us + clip.duration_us) / 1_000;
        if e > start_ms && s < end_ms {
            boundaries.insert((s - start_ms).max(0));
            for word in clip.text.split_whitespace() {
                let cleaned: String = word
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
                    .to_lowercase();
                if cleaned.chars().count() >= 4 && tokens.len() < 40 {
                    tokens.insert(cleaned);
                }
            }
        }
    }

    LocalVideoFacts {
        expected_duration_ms: duration_ms,
        control_codes: generate_control_codes(mission_id, salt, duration_ms),
        clip_boundaries_ms: boundaries.into_iter().collect(),
        expected_on_screen_tokens: tokens.into_iter().collect(),
        expected_transcript_tokens: Vec::new(),
        allowed_tools: default_closed_tool_list(),
        is_our_video: true,
        is_vertical_short: composition.height > composition.width,
        distinct_reference_creators: 0,
    }
}

/// Liste fermée des outils, composants LiveScene, skills et commandes CLI locaux
/// que le Cloud est autorisé à citer dans `finding.tool` et `surpassEntries[].localTool`.
pub fn default_closed_tool_list() -> Vec<String> {
    [
        // Composants LiveScene / Motion Craft
        "kinetic_stat_hero",
        "press_clipping_highlight",
        "bento_spec_scorecard",
        "data_chart_reveal",
        "map_route_callout",
        "ranking_comic_panel_flow",
        "ui_social_chat_mockup",
        "tech_terminal_punch",
        "epic_chronology_glow",
        "agent_tree_minimal",
        "neural_metric_explainer",
        "product_tilt_sphere",
        "title_card",
        "framed_card",
        "kinetic_word_2d",
        "sequenced_list",
        "split_screen_title",
        // Skills Studio & montage
        "broll_insert",
        "jump_cut_silence",
        "punch_in_zoom",
        "match_cut_transition",
        "speed_ramp_freeze",
        "split_screen_ab",
        "subject_mask_behind_reframe",
        "webgl2_transitions_luts_grade",
        "frame_design_parallax_studio",
        "stage_director_25d_worlds",
        "audio_ducking_auto",
        "audio_normalization_lufs",
        "audio_sfx_placement",
        "audio_silence_cleaner",
        "auto_captions_transcript_edit",
        "visual_production_director",
        // Commandes / ateliers locaux
        "timeline_edit",
        "motion_craft",
        "stage_director",
        "audio_mixer",
        "sfx_pack",
        "captions_edit",
    ]
    .iter()
    .map(|item| (*item).to_owned())
    .collect()
}
