//! Storyboard natif Agent-First bâti sur le SSOT `ScriptVisualDocument`.
//!
//! Principes clés :
//! - Aucune 6e représentation concurrente : chaque `StoryboardPlan` regroupe
//!   1..N `passage_id` du `ScriptVisualDocument` (ou dérive 1:1 automatiquement).
//! - 1..N vignettes clés par plan sans plafond artificiel à 12.
//! - Aperçus statiques composites pour les A-roll / B-roll vidéo montrant les
//!   modifications visuelles prévues sans monter de lecteurs vidéo en grille.
//! - Validation humaine ET auto-audit agent calculés par empreinte SHA-256
//!   (un agent ne peut jamais usurper une validation humaine).

pub mod check;
pub mod sheet;
pub mod store;
pub mod transfer_guard;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{
    AudioClipKind, Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualPassage,
    ScriptVisualPlacement, VisualTargetMedium,
};

pub const STORYBOARD_SCHEMA_VERSION: u32 = 1;
pub const SHORT_FORM_UNIFIED_MAX_US: i64 = 90_000_000;
pub const HOOK_WINDOW_US: i64 = 30_000_000;
pub const STORYBOARD_PAUSE_MODES: [&str; 3] = ["off", "hook_only", "full_board"];

pub fn normalize_storyboard_pause_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "auto" | "false" | "0" | "none" => Some("off"),
        "hook_only" | "hook" | "hook30" | "hook_30s" => Some("hook_only"),
        "full_board" | "full" | "true" | "1" | "all" => Some("full_board"),
        _ => None,
    }
}

pub fn storyboard_pause_mode_from_bool(pause: bool) -> &'static str {
    if pause { "full_board" } else { "off" }
}

/// Calcule la durée réelle de la voix off de référence (depuis `voice_reference`
/// ou, à défaut, depuis la fin maximale des clips `Voiceover` de la composition).
pub fn compute_voice_duration_us(
    comp: Option<&Composition>,
    doc: &ScriptVisualDocument,
) -> Option<i64> {
    if let Some(vref) = &doc.voice_reference {
        let dur = vref.end_us - vref.start_us;
        if dur > 0 {
            return Some(dur);
        }
    }
    if let Some(c) = comp {
        let voice_end = c
            .audio_clips
            .iter()
            .filter(|a| a.kind == AudioClipKind::Voiceover)
            .map(|a| a.start_us + a.duration_us.max(0))
            .max();
        if voice_end.is_some_and(|v| v > 0) {
            return voice_end;
        }
    }
    None
}

pub fn count_open_blocking_comments(comments: &[StoryboardCommentRecord]) -> usize {
    comments
        .iter()
        .filter(|c| {
            matches!(c.kind.as_str(), "correct" | "redo")
                && matches!(c.status.as_str(), "pending" | "in_progress" | "to_verify")
        })
        .count()
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardTimingCue {
    pub offset_ms: u64,
    pub action: String,
    pub element: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardKeyframeSpec {
    pub index: u32,
    #[serde(default)]
    pub time_offset_ms: u64,
    pub label: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub image_path: String,
    /// `still | video_frame | live_scene_still | intention_card`
    #[serde(default = "default_keyframe_source_kind")]
    pub source_kind: String,
    #[serde(default)]
    pub overlay_note: String,
}

fn default_keyframe_source_kind() -> String {
    "intention_card".to_owned()
}

/// Spécification d'aperçu statique composite pour un plan A-roll ou B-roll vidéo.
/// L'utilisateur voit une image fixe représentative avec les modifications visuelles
/// prévues (zoom, texte, graphique, ambiance, masque sujet) sans charger de vidéo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardVideoOverlaySpec {
    /// `a_roll | b_roll`
    #[serde(default = "default_video_source_role")]
    pub source_role: String,
    #[serde(default)]
    pub video_path: String,
    #[serde(default)]
    pub sample_time_sec: f64,
    #[serde(default)]
    pub crop_or_zoom: String,
    #[serde(default)]
    pub overlay_text: String,
    #[serde(default)]
    pub overlay_graphic: String,
    #[serde(default)]
    pub world_or_grade: String,
    #[serde(default)]
    pub subject_mask_effect: String,
}

fn default_video_source_role() -> String {
    "b_roll".to_owned()
}

impl StoryboardVideoOverlaySpec {
    pub fn modification_badges(&self) -> Vec<String> {
        let mut out = Vec::new();
        let role_label = if self.source_role == "a_roll" {
            "A-ROLL"
        } else {
            "B-ROLL"
        };
        out.push(role_label.to_owned());
        if !self.crop_or_zoom.trim().is_empty() {
            out.push(self.crop_or_zoom.trim().to_owned());
        }
        if !self.overlay_text.trim().is_empty() {
            out.push(format!("Texte: {}", truncate_chars(self.overlay_text.trim(), 28)));
        }
        if !self.overlay_graphic.trim().is_empty() {
            out.push(format!("GFX: {}", truncate_chars(self.overlay_graphic.trim(), 24)));
        }
        if !self.world_or_grade.trim().is_empty() {
            out.push(format!("Ambiance: {}", self.world_or_grade.trim()));
        }
        if !self.subject_mask_effect.trim().is_empty() {
            out.push(self.subject_mask_effect.trim().to_owned());
        }
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardPlanMetaInput {
    pub plan_id: String,
    #[serde(default)]
    pub sequence: u32,
    #[serde(default)]
    pub act_id: String,
    #[serde(default)]
    pub act_label: String,
    #[serde(default)]
    pub passage_ids: Vec<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub format_id: String,
    #[serde(default)]
    pub target_medium: String,
    #[serde(default)]
    pub intent: String,
    #[serde(default)]
    pub focus: String,
    #[serde(default)]
    pub on_screen_text: String,
    #[serde(default)]
    pub motion_note: String,
    #[serde(default)]
    pub transition_out: String,
    #[serde(default)]
    pub sound_cue: String,
    #[serde(default)]
    pub hesitation_note: String,
    #[serde(default)]
    pub is_working_card: bool,
    #[serde(default)]
    pub timing_cues: Vec<StoryboardTimingCue>,
    #[serde(default)]
    pub keyframes: Vec<StoryboardKeyframeSpec>,
    #[serde(default)]
    pub video_overlay: Option<StoryboardVideoOverlaySpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardPlanView {
    pub plan_id: String,
    pub sequence: u32,
    pub act_id: String,
    pub act_label: String,
    pub passage_ids: Vec<String>,
    pub start_us: i64,
    pub end_us: i64,
    pub duration_us: i64,
    pub title: String,
    pub narration_excerpt: String,
    pub format_id: String,
    pub target_medium: String,
    pub intent: String,
    pub focus: String,
    pub on_screen_text: String,
    pub motion_note: String,
    pub transition_out: String,
    pub sound_cue: String,
    pub hesitation_note: String,
    pub is_working_card: bool,
    pub candidate_id: Option<String>,
    pub media_path: Option<String>,
    pub media_sha256: Option<String>,
    pub rights_declared: bool,
    pub preview_image_path: Option<String>,
    pub timing_cues: Vec<StoryboardTimingCue>,
    pub keyframes: Vec<StoryboardKeyframeSpec>,
    pub video_overlay: Option<StoryboardVideoOverlaySpec>,
    pub fingerprint: String,
    /// `unreviewed | agent_audited | hesitant | needs_revision | human_approved`
    pub approval_status: String,
    pub human_approved: bool,
    pub human_opened: bool,
    pub open_comment_count: usize,
    pub warning_codes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardActSummary {
    pub act_id: String,
    pub act_label: String,
    pub plan_count: usize,
    pub approved_count: usize,
    pub unopened_count: usize,
    pub hesitant_count: usize,
    pub issue_count: usize,
    pub start_us: i64,
    pub end_us: i64,
    pub fully_approved: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardAnchor {
    /// `general | point | region`
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
}

impl StoryboardAnchor {
    pub fn validate(&self) -> Result<(), String> {
        let in_unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
        match self.kind.as_str() {
            "general" => Ok(()),
            "point" => match (self.x, self.y) {
                (Some(x), Some(y)) if in_unit(x) && in_unit(y) => Ok(()),
                _ => Err("Point d'ancrage hors de l'image normalisée [0..1].".into()),
            },
            "region" => match (self.x, self.y, self.width, self.height) {
                (Some(x), Some(y), Some(w), Some(h))
                    if in_unit(x)
                        && in_unit(y)
                        && w.is_finite()
                        && h.is_finite()
                        && w > 0.0
                        && h > 0.0
                        && x + w <= 1.0001
                        && y + h <= 1.0001 =>
                {
                    Ok(())
                }
                _ => Err("Zone d'ancrage hors de l'image normalisée [0..1].".into()),
            },
            other => Err(format!("Type d'ancrage inconnu : {other}")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardWordRange {
    #[serde(default)]
    pub start_char: Option<usize>,
    #[serde(default)]
    pub end_char: Option<usize>,
    #[serde(default)]
    pub start_us: Option<i64>,
    #[serde(default)]
    pub end_us: Option<i64>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardCommentRecord {
    pub comment_id: String,
    pub project_id: String,
    pub composition_id: String,
    /// `film | act | selection | plan | region | words`
    pub scope_kind: String,
    pub target_ids: Vec<String>,
    pub act_id: Option<String>,
    pub plan_id: Option<String>,
    /// `note | correct | redo`
    pub kind: String,
    /// `open | pending | in_progress | to_verify | resolved | dismissed`
    pub status: String,
    pub revision: u32,
    pub body: String,
    pub anchor: Option<StoryboardAnchor>,
    pub word_range: Option<StoryboardWordRange>,
    pub claimed_by: Option<String>,
    pub lease_expires_at_ms: Option<i64>,
    pub agent_explanation: Option<String>,
    pub before_fingerprint: Option<String>,
    pub after_fingerprint: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardVerdictRecord {
    pub verdict_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub plan_id: String,
    /// `human | agent`
    pub actor_kind: String,
    /// `approved | needs_revision | hesitant | agent_audited`
    pub verdict: String,
    pub plan_fingerprint: String,
    pub note: String,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardEventRecord {
    pub seq: i64,
    pub project_id: String,
    pub composition_id: String,
    pub event_type: String,
    pub actor: String,
    pub payload: serde_json::Value,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardDiffItem {
    pub plan_id: String,
    pub sequence: u32,
    pub title: String,
    pub before_fingerprint: String,
    pub after_fingerprint: String,
    pub before_preview_path: Option<String>,
    pub after_preview_path: Option<String>,
    pub before_summary: String,
    pub after_summary: String,
    pub related_comment_body: Option<String>,
    pub agent_explanation: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardDriftItem {
    pub plan_id: String,
    pub sequence: u32,
    /// `missing_on_timeline | media_changed | timing_shifted | extra_timeline_clip`
    pub kind: String,
    pub message: String,
    pub start_us: i64,
    pub end_us: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardAnimaticSlide {
    pub plan_id: String,
    pub sequence: u32,
    pub act_label: String,
    pub start_us: i64,
    pub end_us: i64,
    pub title: String,
    pub narration_excerpt: String,
    pub image_path: String,
    pub approval_status: String,
    pub modification_badges: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardAnimaticPlan {
    pub project_id: String,
    pub composition_id: String,
    pub total_duration_us: i64,
    pub voice_audio_path: Option<String>,
    pub voice_start_us: i64,
    pub slides: Vec<StoryboardAnimaticSlide>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardBoardState {
    pub schema_version: u32,
    pub project_id: String,
    pub composition_id: String,
    pub aspect_ratio: String,
    pub total_duration_us: i64,
    pub unified_short_mode: bool,
    pub pause_after_storyboard: bool,
    /// `off | hook_only | full_board`
    #[serde(default = "default_storyboard_pause_mode")]
    pub storyboard_pause_mode: String,
    pub plans: Vec<StoryboardPlanView>,
    pub acts: Vec<StoryboardActSummary>,
    pub comments: Vec<StoryboardCommentRecord>,
    pub attention_plan_ids: Vec<String>,
    pub diff_since_visit_count: usize,
    pub drift_count: usize,
    pub check: check::StoryboardCheckReport,
}

fn default_storyboard_pause_mode() -> String {
    "off".to_owned()
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_owned();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn clean_clip_display_title(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let no_ext = [
        ".mp4", ".mov", ".webm", ".mkv", ".png", ".jpg", ".jpeg", ".webp",
    ]
    .iter()
    .find_map(|ext| {
        if trimmed.len() > ext.len()
            && trimmed[trimmed.len() - ext.len()..].eq_ignore_ascii_case(ext)
        {
            Some(&trimmed[..trimmed.len() - ext.len()])
        } else {
            None
        }
    })
    .unwrap_or(trimmed);

    // Retire un suffixe hash technique (ex. `_a1b2c3d4`, `-9f8e3fab`, UUID court/long).
    let mut stem = no_ext;
    for _ in 0..2 {
        if let Some((head, tail)) = stem.rsplit_once(['_', '-']) {
            let is_hex_hash = tail.len() >= 8
                && tail.chars().all(|c| c.is_ascii_hexdigit())
                && tail.chars().any(|c| c.is_ascii_digit());
            if is_hex_hash && !head.trim().is_empty() {
                stem = head;
                continue;
            }
        }
        break;
    }
    let cleaned = stem
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.is_empty() {
        trimmed.to_owned()
    } else {
        cleaned
    }
}

fn overlapping_narration_text(comp: &Composition, start_us: i64, end_us: i64) -> Option<String> {
    let track_names: HashMap<&str, String> = comp
        .tracks
        .iter()
        .map(|t| (t.track_id.as_str(), t.name.to_lowercase()))
        .collect();
    let mut preferred: Vec<(i64, &str)> = Vec::new();
    let mut fallback: Vec<(i64, &str)> = Vec::new();
    for clip in &comp.text_clips {
        let clip_end = clip.start_us + clip.duration_us.max(0);
        if clip.start_us >= end_us || clip_end <= start_us {
            continue;
        }
        let text = clip.text.trim();
        if text.is_empty() {
            continue;
        }
        let tname = track_names
            .get(clip.track_id.as_str())
            .map(String::as_str)
            .unwrap_or("");
        let is_narration_track = tname.contains("légende")
            || tname.contains("legende")
            || tname.contains("caption")
            || tname.contains("script")
            || tname.contains("voix");
        if is_narration_track {
            preferred.push((clip.start_us, text));
        } else {
            fallback.push((clip.start_us, text));
        }
    }
    let mut chosen = if !preferred.is_empty() {
        preferred
    } else {
        fallback
    };
    if chosen.is_empty() {
        return None;
    }
    chosen.sort_by_key(|(s, _)| *s);
    Some(
        chosen
            .into_iter()
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Calcule l'empreinte déterministe SHA-256 d'un plan.
/// Toute modification du texte, de l'intention, du foyer, de la matière, du média,
/// des vignettes ou de l'habillage A-roll/B-roll change l'empreinte et n'invalide
/// que CE plan (jamais toute la planche).
pub fn compute_plan_fingerprint(plan: &StoryboardPlanView) -> String {
    let mut hasher = Sha256::new();
    let payload = serde_json::json!({
        "planId": plan.plan_id,
        "passageIds": plan.passage_ids,
        "startUs": plan.start_us,
        "endUs": plan.end_us,
        "narration": plan.narration_excerpt,
        "formatId": plan.format_id,
        "targetMedium": plan.target_medium,
        "intent": plan.intent,
        "focus": plan.focus,
        "onScreenText": plan.on_screen_text,
        "motionNote": plan.motion_note,
        "transitionOut": plan.transition_out,
        "soundCue": plan.sound_cue,
        "isWorkingCard": plan.is_working_card,
        "mediaSha256": plan.media_sha256,
        "mediaPath": plan.media_path,
        "keyframes": plan.keyframes,
        "videoOverlay": plan.video_overlay,
    });
    hasher.update(payload.to_string().as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Un contrat voix-image modifié rend caduques les validations du plan. Sans contrat,
/// l'empreinte reste celle d'avant : les anciennes validations tiennent.
fn with_contracts(fingerprint: String, passages: &[&ScriptVisualPassage]) -> String {
    let contracts: Vec<_> = passages
        .iter()
        .map(|passage| &passage.contract)
        .filter(|contract| !contract.is_empty())
        .collect();
    if contracts.is_empty() {
        return fingerprint;
    }
    let payload = serde_json::json!([fingerprint, contracts]);
    format!("{:x}", Sha256::digest(payload.to_string().as_bytes()))
}

/// Calcule une empreinte SHA-256 agrégée et déterministe pour une portée (`all` ou un acte).
/// Utilisée pour prouver qu'une planche-contact PNG correspond exactement à l'état courant.
pub fn compute_plans_aggregate_hash(
    plans: &[StoryboardPlanView],
    act_filter: Option<&str>,
) -> String {
    let mut filtered: Vec<&StoryboardPlanView> = plans
        .iter()
        .filter(|p| act_filter.is_none_or(|act| act == "all" || p.act_id == act))
        .collect();
    filtered.sort_by(|a, b| a.sequence.cmp(&b.sequence).then_with(|| a.plan_id.cmp(&b.plan_id)));

    let mut hasher = Sha256::new();
    if filtered.is_empty() {
        hasher.update(b"empty");
        return format!("{:x}", hasher.finalize());
    }
    for plan in filtered {
        hasher.update(plan.plan_id.as_bytes());
        hasher.update(b"|");
        hasher.update(plan.fingerprint.as_bytes());
        hasher.update(b"|");
        hasher.update(plan.start_us.to_le_bytes());
        hasher.update(plan.end_us.to_le_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

fn medium_label(medium: VisualTargetMedium) -> String {
    match medium {
        VisualTargetMedium::Unspecified => "unspecified".to_owned(),
        VisualTargetMedium::VideoClip => "video_clip".to_owned(),
        VisualTargetMedium::LocalImage => "local_image".to_owned(),
        VisualTargetMedium::MotionGraphic => "motion_graphic".to_owned(),
        VisualTargetMedium::FlowImage => "flow_image".to_owned(),
        VisualTargetMedium::AiVideoClip => "ai_video_clip".to_owned(),
        VisualTargetMedium::TextGraphic => "text_graphic".to_owned(),
        VisualTargetMedium::AudioOnly => "audio_only".to_owned(),
    }
}

/// Dérive la liste ordonnée des plans à partir du SSOT `ScriptVisualDocument`
/// enrichi par les métadonnées `storyboard_plans` (sans jamais dupliquer le document).
pub fn derive_plans_from_document(
    document: &ScriptVisualDocument,
    composition: Option<&Composition>,
    stored_meta: &[StoryboardPlanMetaInput],
    verdicts: &[StoryboardVerdictRecord],
    comments: &[StoryboardCommentRecord],
    opened_plan_ids: &std::collections::HashSet<String>,
) -> Vec<StoryboardPlanView> {
    let passages_by_id: HashMap<&str, &ScriptVisualPassage> = document
        .passages
        .iter()
        .map(|p| (p.passage_id.as_str(), p))
        .collect();
    let candidates_by_id: HashMap<&str, &ScriptVisualCandidate> = document
        .candidates
        .iter()
        .map(|c| (c.candidate_id.as_str(), c))
        .collect();
    let placements_by_passage: HashMap<&str, &ScriptVisualPlacement> = {
        let mut map = HashMap::new();
        for placement in &document.placements {
            for pid in &placement.passage_ids {
                map.entry(pid.as_str()).or_insert(placement);
            }
        }
        map
    };

    let mut raw_specs: Vec<StoryboardPlanMetaInput> = if !stored_meta.is_empty() {
        let mut items = stored_meta.to_vec();
        items.sort_by_key(|m| m.sequence);
        items
    } else {
        document
            .passages
            .iter()
            .enumerate()
            .map(|(idx, passage)| StoryboardPlanMetaInput {
                plan_id: format!("plan-{:03}", idx + 1),
                sequence: (idx + 1) as u32,
                act_id: if passage.act_id.trim().is_empty() {
                    "act-1".to_owned()
                } else {
                    passage.act_id.clone()
                },
                act_label: if passage.act_label.trim().is_empty() {
                    "Acte 1".to_owned()
                } else {
                    passage.act_label.clone()
                },
                passage_ids: vec![passage.passage_id.clone()],
                title: truncate_chars(&passage.text, 56),
                format_id: passage.recommended_skill.clone(),
                target_medium: medium_label(passage.target_medium),
                intent: passage.intent.clone(),
                focus: passage.meaning.clone(),
                on_screen_text: String::new(),
                motion_note: passage.visual_brief.clone(),
                transition_out: String::new(),
                sound_cue: String::new(),
                hesitation_note: String::new(),
                is_working_card: false,
                timing_cues: Vec::new(),
                keyframes: Vec::new(),
                video_overlay: None,
            })
            .collect()
    };

    // Repli depuis la timeline si le document script-visuals n'a pas encore de passages.
    let mut clip_bounds_by_plan_id: HashMap<String, (i64, i64)> = HashMap::new();
    if let Some(comp) = composition {
        for img in &comp.image_clips {
            clip_bounds_by_plan_id.insert(
                format!("clip-{}", img.clip_id),
                (img.start_us, img.start_us + img.duration_us.max(0)),
            );
        }
        for vid in &comp.video_clips {
            clip_bounds_by_plan_id.insert(
                format!("clip-{}", vid.clip_id),
                (vid.start_us, vid.start_us + vid.duration_us.max(0)),
            );
        }
    }
    if raw_specs.is_empty()
        && let Some(comp) = composition
    {
        let mut clips: Vec<(i64, i64, String, String, String, bool)> = Vec::new();
        let assets: HashMap<&str, (&str, &str)> = comp
            .assets
            .iter()
            .map(|a| (a.asset_id.as_str(), (a.name.as_str(), a.path.as_str())))
            .collect();
        for img in &comp.image_clips {
            if let Some((name, path)) = assets.get(img.asset_id.as_str()) {
                clips.push((
                    img.start_us,
                    img.start_us + img.duration_us.max(0),
                    img.clip_id.clone(),
                    (*name).to_owned(),
                    (*path).to_owned(),
                    false,
                ));
            }
        }
        for vid in &comp.video_clips {
            if let Some((name, path)) = assets.get(vid.asset_id.as_str()) {
                clips.push((
                    vid.start_us,
                    vid.start_us + vid.duration_us.max(0),
                    vid.clip_id.clone(),
                    (*name).to_owned(),
                    (*path).to_owned(),
                    true,
                ));
            }
        }
        clips.sort_by_key(|c| c.0);
        for (idx, (start_us, end_us, clip_id, name, path, is_video)) in clips.into_iter().enumerate()
        {
            raw_specs.push(StoryboardPlanMetaInput {
                plan_id: format!("clip-{clip_id}"),
                sequence: (idx + 1) as u32,
                act_id: "act-1".to_owned(),
                act_label: "Montage actif".to_owned(),
                passage_ids: Vec::new(),
                title: clean_clip_display_title(&name),
                format_id: if is_video {
                    "video_broll".to_owned()
                } else {
                    "still_frame".to_owned()
                },
                target_medium: if is_video {
                    "video_clip".to_owned()
                } else {
                    "local_image".to_owned()
                },
                intent: String::new(),
                focus: String::new(),
                on_screen_text: String::new(),
                motion_note: String::new(),
                transition_out: String::new(),
                sound_cue: String::new(),
                hesitation_note: String::new(),
                is_working_card: false,
                timing_cues: Vec::new(),
                keyframes: vec![StoryboardKeyframeSpec {
                    index: 1,
                    time_offset_ms: ((end_us - start_us).max(0) / 2_000) as u64,
                    label: "Image clé".to_owned(),
                    caption: String::new(),
                    image_path: if is_video { String::new() } else { path.clone() },
                    source_kind: if is_video {
                        "video_frame".to_owned()
                    } else {
                        "still".to_owned()
                    },
                    overlay_note: String::new(),
                }],
                video_overlay: if is_video {
                    Some(StoryboardVideoOverlaySpec {
                        source_role: "b_roll".to_owned(),
                        video_path: path,
                        sample_time_sec: (((end_us - start_us).max(0) as f64) / 4_000_000.0)
                            .clamp(0.0, 2.0),
                        ..Default::default()
                    })
                } else {
                    None
                },
            });
        }
    }

    let mut latest_human: HashMap<&str, &StoryboardVerdictRecord> = HashMap::new();
    let mut latest_agent: HashMap<&str, &StoryboardVerdictRecord> = HashMap::new();
    for v in verdicts {
        let bucket = if v.actor_kind == "human" {
            &mut latest_human
        } else {
            &mut latest_agent
        };
        match bucket.get(v.plan_id.as_str()) {
            Some(prev) if prev.created_at_ms > v.created_at_ms => {}
            _ => {
                bucket.insert(v.plan_id.as_str(), v);
            }
        }
    }

    let mut out = Vec::with_capacity(raw_specs.len());
    for (idx, spec) in raw_specs.into_iter().enumerate() {
        let linked_passages: Vec<&ScriptVisualPassage> = spec
            .passage_ids
            .iter()
            .filter_map(|pid| passages_by_id.get(pid.as_str()).copied())
            .collect();

        let timeline_bounds = if linked_passages.is_empty() {
            clip_bounds_by_plan_id.get(&spec.plan_id).copied()
        } else {
            None
        };
        let start_us = linked_passages
            .iter()
            .filter_map(|p| p.start_us)
            .min()
            .or_else(|| timeline_bounds.map(|b| b.0))
            .unwrap_or((idx as i64) * 3_000_000);
        let end_us = linked_passages
            .iter()
            .filter_map(|p| p.end_us)
            .max()
            .or_else(|| timeline_bounds.map(|b| b.1))
            .unwrap_or(start_us + 3_000_000);

        let clean_title = clean_clip_display_title(&spec.title);
        let narration_excerpt = if !linked_passages.is_empty() {
            linked_passages
                .iter()
                .map(|p| p.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        } else if let Some(comp) = composition
            && let Some(text) = overlapping_narration_text(comp, start_us, end_us)
        {
            text
        } else {
            clean_title.clone()
        };

        let placement = spec
            .passage_ids
            .iter()
            .find_map(|pid| placements_by_passage.get(pid.as_str()).copied());
        let candidate = placement
            .and_then(|pl| candidates_by_id.get(pl.candidate_id.as_str()).copied())
            .or_else(|| {
                document.candidates.iter().find(|c| {
                    spec.passage_ids
                        .iter()
                        .any(|pid| c.passage_ids.iter().any(|cp| cp == pid))
                })
            });

        let media_path = candidate
            .map(|c| c.media_path.trim().to_owned())
            .filter(|p| !p.is_empty())
            .or_else(|| {
                spec.video_overlay
                    .as_ref()
                    .map(|v| v.video_path.trim().to_owned())
                    .filter(|p| !p.is_empty())
            })
            .or_else(|| {
                spec.keyframes
                    .first()
                    .map(|k| k.image_path.trim().to_owned())
                    .filter(|p| !p.is_empty())
            });
        let media_sha256 = candidate
            .map(|c| c.media_sha256.trim().to_owned())
            .filter(|s| !s.is_empty());
        let rights_declared = candidate.is_none_or(ScriptVisualCandidate::rights_declared);

        let mut keyframes = spec.keyframes.clone();
        if keyframes.is_empty() {
            let is_video = spec.video_overlay.is_some()
                || spec.target_medium == "video_clip"
                || spec.target_medium == "ai_video_clip";
            keyframes.push(StoryboardKeyframeSpec {
                index: 1,
                time_offset_ms: ((end_us - start_us).max(0) / 2_000) as u64,
                label: if is_video {
                    "Image composite vidéo".to_owned()
                } else if media_path.is_some() {
                    "Image clé".to_owned()
                } else {
                    "Carte d'intention".to_owned()
                },
                caption: spec.on_screen_text.clone(),
                image_path: if is_video {
                    String::new()
                } else {
                    media_path.clone().unwrap_or_default()
                },
                source_kind: if is_video {
                    "video_frame".to_owned()
                } else if media_path.is_some() {
                    "still".to_owned()
                } else {
                    "intention_card".to_owned()
                },
                overlay_note: spec
                    .video_overlay
                    .as_ref()
                    .map(|vo| vo.modification_badges().join(" · "))
                    .unwrap_or_default(),
            });
        }

        let open_comment_count = comments
            .iter()
            .filter(|c| {
                matches!(
                    c.status.as_str(),
                    "open" | "pending" | "in_progress" | "to_verify"
                ) && (c.plan_id.as_deref() == Some(spec.plan_id.as_str())
                    || c.target_ids.iter().any(|id| id == &spec.plan_id))
            })
            .count();

        let act_id = if !spec.act_id.trim().is_empty() {
            spec.act_id.clone()
        } else {
            linked_passages
                .first()
                .map(|p| p.act_id.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "act-1".to_owned())
        };
        let act_label = if !spec.act_label.trim().is_empty() {
            spec.act_label.clone()
        } else {
            linked_passages
                .first()
                .map(|p| p.act_label.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Acte 1".to_owned())
        };

        let mut plan = StoryboardPlanView {
            plan_id: spec.plan_id.clone(),
            sequence: if spec.sequence > 0 {
                spec.sequence
            } else {
                (idx + 1) as u32
            },
            act_id,
            act_label,
            passage_ids: spec.passage_ids,
            start_us,
            end_us,
            duration_us: (end_us - start_us).max(0),
            title: if spec.title.trim().is_empty()
                || (spec.plan_id.starts_with("clip-") && narration_excerpt != clean_title)
            {
                truncate_chars(&narration_excerpt, 56)
            } else {
                clean_title
            },
            narration_excerpt,
            format_id: spec.format_id,
            target_medium: if spec.target_medium.trim().is_empty() {
                "unspecified".to_owned()
            } else {
                spec.target_medium
            },
            intent: spec.intent,
            focus: spec.focus,
            on_screen_text: spec.on_screen_text,
            motion_note: spec.motion_note,
            transition_out: spec.transition_out,
            sound_cue: spec.sound_cue,
            hesitation_note: spec.hesitation_note,
            is_working_card: spec.is_working_card || candidate.is_some_and(|c| c.is_working_card),
            candidate_id: candidate.map(|c| c.candidate_id.clone()),
            media_path,
            media_sha256,
            rights_declared,
            preview_image_path: keyframes
                .first()
                .map(|k| k.image_path.clone())
                .filter(|p| !p.trim().is_empty()),
            timing_cues: spec.timing_cues,
            keyframes,
            video_overlay: spec.video_overlay,
            fingerprint: String::new(),
            approval_status: "unreviewed".to_owned(),
            human_approved: false,
            human_opened: opened_plan_ids.contains(&spec.plan_id),
            open_comment_count,
            warning_codes: Vec::new(),
        };

        plan.fingerprint = with_contracts(compute_plan_fingerprint(&plan), &linked_passages);

        // Calcul strict par empreinte SHA-256 (humain ET agent).
        let human_v = latest_human.get(plan.plan_id.as_str()).copied();
        let agent_v = latest_agent.get(plan.plan_id.as_str()).copied();
        if open_comment_count > 0 {
            plan.approval_status = "needs_revision".to_owned();
        } else if let Some(hv) = human_v
            && hv.verdict == "approved"
            && hv.plan_fingerprint == plan.fingerprint
        {
            plan.approval_status = "human_approved".to_owned();
            plan.human_approved = true;
        } else if let Some(hv) = human_v
            && hv.verdict == "needs_revision"
        {
            plan.approval_status = "needs_revision".to_owned();
        } else if !plan.hesitation_note.trim().is_empty()
            || agent_v.is_some_and(|av| {
                av.verdict == "hesitant" && av.plan_fingerprint == plan.fingerprint
            })
        {
            plan.approval_status = "hesitant".to_owned();
        } else if agent_v.is_some_and(|av| {
            av.verdict == "agent_audited" && av.plan_fingerprint == plan.fingerprint
        }) {
            plan.approval_status = "agent_audited".to_owned();
        }

        out.push(plan);
    }
    out
}

pub fn summarize_acts(plans: &[StoryboardPlanView], unified_short: bool) -> Vec<StoryboardActSummary> {
    if plans.is_empty() {
        return Vec::new();
    }
    if unified_short {
        let approved = plans.iter().filter(|p| p.human_approved).count();
        let unopened = plans.iter().filter(|p| !p.human_opened).count();
        let hesitant = plans
            .iter()
            .filter(|p| p.approval_status == "hesitant")
            .count();
        let issues = plans
            .iter()
            .filter(|p| !p.warning_codes.is_empty() || p.open_comment_count > 0)
            .count();
        return vec![StoryboardActSummary {
            act_id: "all".to_owned(),
            act_label: "Vidéo courte (bloc unique)".to_owned(),
            plan_count: plans.len(),
            approved_count: approved,
            unopened_count: unopened,
            hesitant_count: hesitant,
            issue_count: issues,
            start_us: plans.iter().map(|p| p.start_us).min().unwrap_or(0),
            end_us: plans.iter().map(|p| p.end_us).max().unwrap_or(0),
            fully_approved: approved == plans.len(),
        }];
    }

    let mut groups: BTreeMap<(usize, String), (String, Vec<&StoryboardPlanView>)> = BTreeMap::new();
    let mut act_order: HashMap<String, usize> = HashMap::new();
    for plan in plans {
        let next_idx = act_order.len();
        let ord = *act_order.entry(plan.act_id.clone()).or_insert(next_idx);
        let entry = groups
            .entry((ord, plan.act_id.clone()))
            .or_insert_with(|| (plan.act_label.clone(), Vec::new()));
        entry.1.push(plan);
    }

    groups
        .into_iter()
        .map(|((_, act_id), (act_label, items))| {
            let approved = items.iter().filter(|p| p.human_approved).count();
            let unopened = items.iter().filter(|p| !p.human_opened).count();
            let hesitant = items
                .iter()
                .filter(|p| p.approval_status == "hesitant")
                .count();
            let issues = items
                .iter()
                .filter(|p| !p.warning_codes.is_empty() || p.open_comment_count > 0)
                .count();
            StoryboardActSummary {
                act_id,
                act_label,
                plan_count: items.len(),
                approved_count: approved,
                unopened_count: unopened,
                hesitant_count: hesitant,
                issue_count: issues,
                start_us: items.iter().map(|p| p.start_us).min().unwrap_or(0),
                end_us: items.iter().map(|p| p.end_us).max().unwrap_or(0),
                fully_approved: !items.is_empty() && approved == items.len(),
            }
        })
        .collect()
}
