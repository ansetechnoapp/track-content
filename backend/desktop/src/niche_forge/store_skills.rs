//! Style multi-créateurs, Niche Skills exécutables et export de pack.

use super::golden_examples::GoldenExampleEntry;
use super::store::{ForgeContext, NicheForgeStore};
use super::{
    AUTO_CHECK_KINDS, AUTO_CHECK_OPERATORS, AutoCheckSpec, ForgeError, ForgeResult, NichePackExport,
    NicheSkillRecord, NicheStyleProfile, SFX_DENSITIES, STYLE_STATUSES, database_error,
    normalize_keys, now_ms, serialization_error, text_between, text_list,
};
use crate::autopilot::AUTOPILOT_STAGES;
use rusqlite::{OptionalExtension, Row, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const CAPTION_MODES: [&str; 2] = ["srt_sidecar", "burned_kinetic"];
pub const VISUAL_GRAMMAR_PRESETS: [&str; 3] = ["bytebytego_codehead", "editorial_doc", "custom"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct DesignTokens {
    pub canvas_bg_hex: String,
    pub surface_bg_hex: String,
    pub border_subtle_hex: String,
    pub text_primary_hex: String,
    pub text_muted_hex: String,
    pub accent_primary_hex: String,
    pub accent_secondary_hex: String,
    pub accent_danger_hex: String,
    pub allow_neon_glow: bool,
    pub max_nested_boxes: u8,
    pub whitespace_min_pct: u8,
    pub bottom_safe_zone_px: u16,
    #[serde(rename = "captionMode16x9")]
    pub caption_mode_16x9: String,
    #[serde(rename = "captionMode9x16")]
    pub caption_mode_9x16: String,
    pub visual_grammar_preset: String,
    pub prefer_faceless_references: bool,
}

impl Default for DesignTokens {
    fn default() -> Self {
        Self {
            canvas_bg_hex: "#111318".to_owned(),
            surface_bg_hex: "#1A1D24".to_owned(),
            border_subtle_hex: "#2A2F3A".to_owned(),
            text_primary_hex: "#F8FAFC".to_owned(),
            text_muted_hex: "#94A3B8".to_owned(),
            accent_primary_hex: "#3B82F6".to_owned(),
            accent_secondary_hex: "#22C55E".to_owned(),
            accent_danger_hex: "#EF4444".to_owned(),
            allow_neon_glow: false,
            max_nested_boxes: 1,
            whitespace_min_pct: 50,
            bottom_safe_zone_px: 110,
            caption_mode_16x9: "srt_sidecar".to_owned(),
            caption_mode_9x16: "burned_kinetic".to_owned(),
            visual_grammar_preset: "bytebytego_codehead".to_owned(),
            prefer_faceless_references: true,
        }
    }
}

fn validate_hex_color(raw: &str, label: &str) -> ForgeResult<String> {
    let trimmed = raw.trim();
    let valid = trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if valid {
        Ok(trimmed.to_ascii_uppercase())
    } else {
        Err(ForgeError::invalid(format!(
            "{label} doit être une couleur hexadécimale #RRGGBB (reçu : {trimmed})."
        )))
    }
}

impl DesignTokens {
    pub fn normalize(mut self) -> ForgeResult<Self> {
        self.canvas_bg_hex = validate_hex_color(&self.canvas_bg_hex, "designTokens.canvasBgHex")?;
        self.surface_bg_hex =
            validate_hex_color(&self.surface_bg_hex, "designTokens.surfaceBgHex")?;
        self.border_subtle_hex =
            validate_hex_color(&self.border_subtle_hex, "designTokens.borderSubtleHex")?;
        self.text_primary_hex =
            validate_hex_color(&self.text_primary_hex, "designTokens.textPrimaryHex")?;
        self.text_muted_hex = validate_hex_color(&self.text_muted_hex, "designTokens.textMutedHex")?;
        self.accent_primary_hex =
            validate_hex_color(&self.accent_primary_hex, "designTokens.accentPrimaryHex")?;
        self.accent_secondary_hex =
            validate_hex_color(&self.accent_secondary_hex, "designTokens.accentSecondaryHex")?;
        self.accent_danger_hex =
            validate_hex_color(&self.accent_danger_hex, "designTokens.accentDangerHex")?;
        in_range_u32(
            u32::from(self.max_nested_boxes),
            0,
            2,
            "designTokens.maxNestedBoxes",
        )?;
        in_range_u32(
            u32::from(self.whitespace_min_pct),
            20,
            80,
            "designTokens.whitespaceMinPct",
        )?;
        in_range_u32(
            u32::from(self.bottom_safe_zone_px),
            0,
            240,
            "designTokens.bottomSafeZonePx",
        )?;
        self.caption_mode_16x9 = self.caption_mode_16x9.trim().to_owned();
        if !CAPTION_MODES.contains(&self.caption_mode_16x9.as_str()) {
            return Err(ForgeError::invalid(
                "designTokens.captionMode16x9 doit valoir srt_sidecar ou burned_kinetic.",
            ));
        }
        self.caption_mode_9x16 = self.caption_mode_9x16.trim().to_owned();
        if !CAPTION_MODES.contains(&self.caption_mode_9x16.as_str()) {
            return Err(ForgeError::invalid(
                "designTokens.captionMode9x16 doit valoir burned_kinetic ou srt_sidecar.",
            ));
        }
        self.visual_grammar_preset = self.visual_grammar_preset.trim().to_owned();
        if !VISUAL_GRAMMAR_PRESETS.contains(&self.visual_grammar_preset.as_str()) {
            return Err(ForgeError::invalid(
                "designTokens.visualGrammarPreset doit valoir bytebytego_codehead, editorial_doc ou custom.",
            ));
        }
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleSourceCreator {
    pub creator_id: String,
    pub creator_title: String,
    #[serde(default)]
    pub youtube_channel_id: String,
    #[serde(default)]
    pub studied_video_ids: Vec<String>,
    pub adopted_strengths: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleVariation {
    pub variation_id: String,
    pub title: String,
    #[serde(default)]
    pub world_id: Option<String>,
    #[serde(default)]
    pub accent_hex: String,
    #[serde(default)]
    pub mood_summary: String,
    #[serde(default)]
    pub preferred_format_ids: Vec<String>,
    #[serde(default)]
    pub avoid_format_ids: Vec<String>,
    #[serde(default)]
    pub when_to_use: String,
}

fn normalize_domain_archetype(raw: Option<String>) -> ForgeResult<String> {
    let val = raw
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "custom".to_owned());
    if crate::editing_studio::visual_formats::DOMAIN_ARCHETYPES.contains(&val.as_str()) {
        Ok(val)
    } else {
        Err(ForgeError::invalid(format!(
            "domainArchetype inconnu : {val}. Valeurs admises : {}.",
            crate::editing_studio::visual_formats::DOMAIN_ARCHETYPES.join(", ")
        )))
    }
}

fn normalize_style_variations(items: Vec<StyleVariation>) -> ForgeResult<Vec<StyleVariation>> {
    if items.len() > 10 {
        return Err(ForgeError::invalid(
            "styleVariations accepte au maximum 10 déclinaisons par niche.",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for mut item in items {
        item.variation_id = validate_slug(&item.variation_id, "styleVariations.variationId")?;
        if !seen.insert(item.variation_id.clone()) {
            return Err(ForgeError::invalid(format!(
                "styleVariations.variationId dupliqué : {}.",
                item.variation_id
            )));
        }
        item.title = text_between(&item.title, 1, 80, "styleVariations.title")?;
        item.accent_hex = free_text(&item.accent_hex, 16, "styleVariations.accentHex")?;
        item.mood_summary = free_text(&item.mood_summary, 240, "styleVariations.moodSummary")?;
        item.preferred_format_ids =
            text_list(&item.preferred_format_ids, 8, 64, "styleVariations.preferredFormatIds")?;
        item.avoid_format_ids =
            text_list(&item.avoid_format_ids, 8, 64, "styleVariations.avoidFormatIds")?;
        item.when_to_use = free_text(&item.when_to_use, 200, "styleVariations.whenToUse")?;
        out.push(item);
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct HookFormula {
    pub target_duration_sec: u32,
    pub opening_pattern: String,
    pub retention_triggers: Vec<String>,
    pub visual_proof_rule: String,
}

impl Default for HookFormula {
    fn default() -> Self {
        Self {
            target_duration_sec: 18,
            opening_pattern: String::new(),
            retention_triggers: Vec::new(),
            visual_proof_rule: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PacingRules {
    pub target_cut_interval_sec: f64,
    pub max_static_span_sec: f64,
    pub max_silence_ms: u32,
    pub chapter_beat_interval_sec: u32,
}

impl Default for PacingRules {
    fn default() -> Self {
        Self {
            target_cut_interval_sec: 3.5,
            max_static_span_sec: 4.5,
            max_silence_ms: 450,
            chapter_beat_interval_sec: 90,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualGrammar {
    pub default_world_id: Option<String>,
    pub broll_ratio_pct: u32,
    pub motion_ratio_pct: u32,
    pub stage25d_ratio_pct: u32,
    pub typography_notes: String,
    pub transition_rules: Vec<String>,
    pub design_tokens: DesignTokens,
    pub max_ai_video_share_pct: u8,
    pub max_ai_video_clips: u8,
    pub monetization_safe_only: bool,
}

impl Default for VisualGrammar {
    fn default() -> Self {
        Self {
            default_world_id: None,
            broll_ratio_pct: 0,
            motion_ratio_pct: 0,
            stage25d_ratio_pct: 0,
            typography_notes: String::new(),
            transition_rules: Vec::new(),
            design_tokens: DesignTokens::default(),
            max_ai_video_share_pct: 20,
            max_ai_video_clips: 8,
            monetization_safe_only: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioSignature {
    pub target_lufs: f64,
    pub voice_cadence_notes: String,
    pub music_ducking_db: f64,
    pub sfx_density: String,
    pub sfx_palette: Vec<String>,
}

impl Default for AudioSignature {
    fn default() -> Self {
        Self {
            target_lufs: -14.0,
            voice_cadence_notes: String::new(),
            music_ducking_db: -16.0,
            sfx_density: "medium".to_owned(),
            sfx_palette: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct NarrativeArc {
    pub act_structure: Vec<String>,
    pub rehook_cadence_sec: u32,
    pub closing_pattern: String,
}

impl Default for NarrativeArc {
    fn default() -> Self {
        Self {
            act_structure: Vec::new(),
            rehook_cadence_sec: 75,
            closing_pattern: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ThumbnailFormula {
    pub max_words: u32,
    pub composition_rule: String,
    pub contrast_palette: Vec<String>,
    pub focal_subject_rule: String,
}

impl Default for ThumbnailFormula {
    fn default() -> Self {
        Self {
            max_words: 4,
            composition_rule: String::new(),
            contrast_palette: Vec::new(),
            focal_subject_rule: String::new(),
        }
    }
}

fn in_range(value: f64, min: f64, max: f64, label: &str) -> ForgeResult<()> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(ForgeError::invalid(format!(
            "{label} doit être compris entre {min} et {max}."
        )))
    }
}

fn in_range_u32(value: u32, min: u32, max: u32, label: &str) -> ForgeResult<()> {
    in_range(f64::from(value), f64::from(min), f64::from(max), label)
}

impl HookFormula {
    fn normalize(mut self) -> ForgeResult<Self> {
        in_range_u32(self.target_duration_sec, 3, 90, "hookFormula.targetDurationSec")?;
        self.opening_pattern = free_text(&self.opening_pattern, 500, "hookFormula.openingPattern")?;
        self.retention_triggers =
            text_list(&self.retention_triggers, 10, 240, "hookFormula.retentionTriggers")?;
        self.visual_proof_rule = free_text(&self.visual_proof_rule, 400, "hookFormula.visualProofRule")?;
        Ok(self)
    }
}

impl PacingRules {
    fn normalize(self) -> ForgeResult<Self> {
        in_range(self.target_cut_interval_sec, 0.5, 30.0, "pacingRules.targetCutIntervalSec")?;
        in_range(self.max_static_span_sec, 1.0, 30.0, "pacingRules.maxStaticSpanSec")?;
        in_range_u32(self.max_silence_ms, 50, 3000, "pacingRules.maxSilenceMs")?;
        in_range_u32(self.chapter_beat_interval_sec, 15, 600, "pacingRules.chapterBeatIntervalSec")?;
        Ok(self)
    }
}

impl VisualGrammar {
    fn normalize(mut self) -> ForgeResult<Self> {
        self.default_world_id = match self.default_world_id.take() {
            Some(id) => Some(text_between(&id, 1, 120, "visualGrammar.defaultWorldId")?),
            None => None,
        };
        for (value, label) in [
            (self.broll_ratio_pct, "visualGrammar.brollRatioPct"),
            (self.motion_ratio_pct, "visualGrammar.motionRatioPct"),
            (self.stage25d_ratio_pct, "visualGrammar.stage25dRatioPct"),
        ] {
            in_range_u32(value, 0, 100, label)?;
        }
        self.typography_notes = free_text(&self.typography_notes, 500, "visualGrammar.typographyNotes")?;
        self.transition_rules = text_list(&self.transition_rules, 12, 240, "visualGrammar.transitionRules")?;
        self.design_tokens = self.design_tokens.normalize()?;
        Ok(self)
    }
}

impl AudioSignature {
    fn normalize(mut self) -> ForgeResult<Self> {
        in_range(self.target_lufs, -24.0, -8.0, "audioSignature.targetLufs")?;
        in_range(self.music_ducking_db, -40.0, 0.0, "audioSignature.musicDuckingDb")?;
        if !SFX_DENSITIES.contains(&self.sfx_density.as_str()) {
            return Err(ForgeError::invalid(
                "audioSignature.sfxDensity doit valoir low, medium ou high.",
            ));
        }
        self.voice_cadence_notes = free_text(&self.voice_cadence_notes, 500, "audioSignature.voiceCadenceNotes")?;
        self.sfx_palette = text_list(&self.sfx_palette, 15, 120, "audioSignature.sfxPalette")?;
        Ok(self)
    }
}

impl NarrativeArc {
    fn normalize(mut self) -> ForgeResult<Self> {
        in_range_u32(self.rehook_cadence_sec, 20, 300, "narrativeArc.rehookCadenceSec")?;
        self.act_structure = text_list(&self.act_structure, 10, 240, "narrativeArc.actStructure")?;
        self.closing_pattern = free_text(&self.closing_pattern, 400, "narrativeArc.closingPattern")?;
        Ok(self)
    }
}

impl ThumbnailFormula {
    fn normalize(mut self) -> ForgeResult<Self> {
        in_range_u32(self.max_words, 0, 10, "thumbnailFormula.maxWords")?;
        self.composition_rule = free_text(&self.composition_rule, 400, "thumbnailFormula.compositionRule")?;
        self.contrast_palette = text_list(&self.contrast_palette, 8, 60, "thumbnailFormula.contrastPalette")?;
        self.focal_subject_rule = free_text(&self.focal_subject_rule, 400, "thumbnailFormula.focalSubjectRule")?;
        Ok(self)
    }
}

fn free_text(value: &str, max: usize, label: &str) -> ForgeResult<String> {
    text_between(value, 0, max, label)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StyleRequest {
    title: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    editorial_identity: String,
    #[serde(default)]
    source_creators: Vec<StyleSourceCreator>,
    #[serde(default)]
    hook_formula: HookFormula,
    #[serde(default)]
    pacing_rules: PacingRules,
    #[serde(default)]
    visual_grammar: VisualGrammar,
    #[serde(default)]
    audio_signature: AudioSignature,
    #[serde(default)]
    narrative_arc: NarrativeArc,
    #[serde(default)]
    thumbnail_formula: ThumbnailFormula,
    #[serde(default)]
    avoid_rules: Vec<String>,
    #[serde(default)]
    review_policy: Option<ReviewPolicy>,
    #[serde(default)]
    domain_archetype: Option<String>,
    #[serde(default)]
    style_variations: Vec<StyleVariation>,
    #[serde(default)]
    synthesized_by_agent: String,
    #[serde(default)]
    allow_single_creator: Option<bool>,
}

fn normalize_sources(sources: Vec<StyleSourceCreator>) -> ForgeResult<Vec<StyleSourceCreator>> {
    if sources.len() > 10 {
        return Err(ForgeError::invalid("sourceCreators : 10 créateurs maximum."));
    }
    sources
        .into_iter()
        .map(|mut source| {
            source.creator_id = text_between(&source.creator_id, 1, 120, "sourceCreators.creatorId")?;
            source.creator_title = text_between(&source.creator_title, 1, 200, "sourceCreators.creatorTitle")?;
            source.youtube_channel_id = free_text(&source.youtube_channel_id, 64, "sourceCreators.youtubeChannelId")?;
            source.studied_video_ids = text_list(&source.studied_video_ids, 50, 64, "sourceCreators.studiedVideoIds")?;
            if source.adopted_strengths.is_empty() {
                return Err(ForgeError::invalid(
                    "Chaque créateur source doit apporter 1 à 8 forces adoptées.",
                ));
            }
            source.adopted_strengths = text_list(&source.adopted_strengths, 8, 240, "sourceCreators.adoptedStrengths")?;
            Ok(source)
        })
        .collect()
}

fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(index)?;
    serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(error))
    })
}

pub(super) const STYLE_COLUMNS: &str = "profile_id,account_id,channel_id,version,status,title,\
    editorial_identity,source_creators_json,hook_formula_json,pacing_rules_json,\
    visual_grammar_json,audio_signature_json,narrative_arc_json,thumbnail_formula_json,\
    avoid_rules_json,synthesized_by_agent,created_at_ms,updated_at_ms,review_policy_json,\
    domain_archetype,style_variations_json,golden_examples_json";

pub(super) fn style_from_row(row: &Row<'_>) -> rusqlite::Result<NicheStyleProfile> {
    let review_policy_raw: String = row.get(18).unwrap_or_else(|_| "{}".to_owned());
    let review_policy = if review_policy_raw.trim().is_empty() || review_policy_raw.trim() == "{}" {
        ReviewPolicy::default()
    } else {
        serde_json::from_str(&review_policy_raw).unwrap_or_default()
    };
    let domain_archetype: String = row.get(19).unwrap_or_else(|_| "custom".to_owned());
    let style_variations_raw: String = row.get(20).unwrap_or_else(|_| "[]".to_owned());
    let style_variations: Vec<StyleVariation> =
        serde_json::from_str(&style_variations_raw).unwrap_or_default();
    let golden_examples_raw: String = row.get(21).unwrap_or_else(|_| "[]".to_owned());
    let golden_examples: Vec<GoldenExampleEntry> =
        serde_json::from_str(&golden_examples_raw).unwrap_or_default();
    Ok(NicheStyleProfile {
        profile_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        version: row.get(3)?,
        status: row.get(4)?,
        title: row.get(5)?,
        editorial_identity: row.get(6)?,
        source_creators: json_column(row, 7)?,
        hook_formula: json_column(row, 8)?,
        pacing_rules: json_column(row, 9)?,
        visual_grammar: json_column(row, 10)?,
        audio_signature: json_column(row, 11)?,
        narrative_arc: json_column(row, 12)?,
        thumbnail_formula: json_column(row, 13)?,
        avoid_rules: json_column(row, 14)?,
        review_policy,
        domain_archetype,
        style_variations,
        golden_examples,
        synthesized_by_agent: row.get(15)?,
        created_at_ms: row.get(16)?,
        updated_at_ms: row.get(17)?,
    })
}

const SKILL_COLUMNS: &str = "skill_id,account_id,channel_id,slug,phase,title,objective,rules_json,\
    parameters_json,allowed_commands_json,auto_checks_json,source_creator_ids_json,priority,\
    enabled,created_at_ms,updated_at_ms,extends_global_skills_json";

pub(super) fn skill_from_row(row: &Row<'_>) -> rusqlite::Result<NicheSkillRecord> {
    Ok(NicheSkillRecord {
        skill_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        slug: row.get(3)?,
        phase: row.get(4)?,
        title: row.get(5)?,
        objective: row.get(6)?,
        rules: json_column(row, 7)?,
        parameters: json_column(row, 8)?,
        allowed_commands: json_column(row, 9)?,
        auto_checks: json_column(row, 10)?,
        source_creator_ids: json_column(row, 11)?,
        extends_global_skills: json_column(row, 16)?,
        priority: row.get(12)?,
        enabled: row.get::<_, i64>(13)? != 0,
        created_at_ms: row.get(14)?,
        updated_at_ms: row.get(15)?,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SkillRequest {
    slug: String,
    phase: String,
    title: String,
    objective: String,
    rules: Vec<String>,
    #[serde(default)]
    parameters: Option<Value>,
    #[serde(default)]
    allowed_commands: Vec<String>,
    #[serde(default)]
    auto_checks: Vec<AutoCheckSpec>,
    #[serde(default)]
    source_creator_ids: Vec<String>,
    #[serde(default)]
    extends_global_skills: Vec<String>,
    #[serde(default)]
    priority: Option<i64>,
    #[serde(default)]
    enabled: Option<bool>,
}

pub(super) fn validate_phase(phase: &str) -> ForgeResult<()> {
    if AUTOPILOT_STAGES.contains(&phase) {
        Ok(())
    } else {
        Err(ForgeError::invalid(format!(
            "Phase inconnue : {phase}. Valeurs admises : {}.",
            AUTOPILOT_STAGES.join(", ")
        )))
    }
}

pub(super) fn validate_slug(raw: &str, label: &str) -> ForgeResult<String> {
    let slug = raw.trim().to_lowercase();
    let valid = (2..=64).contains(&slug.chars().count())
        && slug
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if valid {
        Ok(slug)
    } else {
        Err(ForgeError::invalid(format!(
            "{label} doit compter 2 à 64 caractères parmi [a-z0-9_-]."
        )))
    }
}

pub(super) fn validate_checks(checks: Vec<AutoCheckSpec>) -> ForgeResult<Vec<AutoCheckSpec>> {
    if checks.len() > 10 {
        return Err(ForgeError::invalid("autoChecks : 10 contrôles maximum."));
    }
    checks
        .into_iter()
        .map(|mut check| {
            if !AUTO_CHECK_KINDS.contains(&check.kind.as_str()) {
                return Err(ForgeError::invalid(format!(
                    "autoChecks.kind inconnu : {}.",
                    check.kind
                )));
            }
            if !AUTO_CHECK_OPERATORS.contains(&check.operator.as_str()) {
                return Err(ForgeError::invalid(format!(
                    "autoChecks.operator inconnu : {}.",
                    check.operator
                )));
            }
            check.label = text_between(&check.label, 1, 160, "autoChecks.label")?;
            Ok(check)
        })
        .collect()
}

fn to_json(value: &impl Serialize) -> ForgeResult<String> {
    serde_json::to_string(value).map_err(serialization_error)
}

impl NicheForgeStore {
    pub fn style_get(&self, channel_id: Option<&str>) -> ForgeResult<Option<NicheStyleProfile>> {
        let context = self.active_context(channel_id)?;
        self.style_for(&context)
    }

    pub(super) fn style_for(&self, context: &ForgeContext) -> ForgeResult<Option<NicheStyleProfile>> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {STYLE_COLUMNS} FROM niche_style_profiles
                     WHERE account_id=?1 AND channel_id=?2"
                ),
                params![context.account_id, context.channel_id],
                style_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    pub fn save_style(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> ForgeResult<NicheStyleProfile> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: StyleRequest = serde_json::from_value(normalize_keys(payload))
            .map_err(|error| ForgeError::invalid(format!("Requête de style invalide : {error}")))?;
        let status = request.status.unwrap_or_else(|| "draft".to_owned());
        if !STYLE_STATUSES.contains(&status.as_str()) {
            return Err(ForgeError::invalid(
                "status doit valoir draft, ready ou needs_refresh.",
            ));
        }
        let sources = normalize_sources(request.source_creators)?;
        if status == "ready" && sources.len() < 2 && request.allow_single_creator != Some(true) {
            return Err(ForgeError::new(
                "multi_creator_required",
                "Un style de niche prêt à l'emploi doit synthétiser au moins 2 créateurs différents (ou préciser allowSingleCreator: true).",
            ));
        }
        let title = text_between(&request.title, 1, 120, "title")?;
        let identity = free_text(&request.editorial_identity, 1000, "editorialIdentity")?;
        let avoid = text_list(&request.avoid_rules, 20, 240, "avoidRules")?;
        let agent = free_text(&request.synthesized_by_agent, 120, "synthesizedByAgent")?;
        let columns = [
            to_json(&sources)?,
            to_json(&request.hook_formula.normalize()?)?,
            to_json(&request.pacing_rules.normalize()?)?,
            to_json(&request.visual_grammar.normalize()?)?,
            to_json(&request.audio_signature.normalize()?)?,
            to_json(&request.narrative_arc.normalize()?)?,
            to_json(&request.thumbnail_formula.normalize()?)?,
            to_json(&avoid)?,
        ];
        let review_policy_json = to_json(&request.review_policy.unwrap_or_default().normalize()?)?;
        let domain_archetype = normalize_domain_archetype(request.domain_archetype)?;
        let style_variations_json = to_json(&normalize_style_variations(request.style_variations)?)?;
        let now = now_ms();
        let updated = self
            .database
            .connection
            .execute(
                "UPDATE niche_style_profiles SET version=version+1,status=?1,title=?2,
                 editorial_identity=?3,source_creators_json=?4,hook_formula_json=?5,
                 pacing_rules_json=?6,visual_grammar_json=?7,audio_signature_json=?8,
                 narrative_arc_json=?9,thumbnail_formula_json=?10,avoid_rules_json=?11,
                 synthesized_by_agent=?12,updated_at_ms=?13,review_policy_json=?14,
                 domain_archetype=?15,style_variations_json=?16
                 WHERE account_id=?17 AND channel_id=?18",
                params![
                    status, title, identity, columns[0], columns[1], columns[2], columns[3],
                    columns[4], columns[5], columns[6], columns[7], agent, now, review_policy_json,
                    domain_archetype, style_variations_json,
                    context.account_id, context.channel_id
                ],
            )
            .map_err(database_error)?;
        if updated == 0 {
            self.database
                .connection
                .execute(
                    &format!(
                        "INSERT INTO niche_style_profiles ({STYLE_COLUMNS})
                         VALUES(?1,?2,?3,1,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?16,?17,?18,?19,'[]')"
                    ),
                    params![
                        format!("sty_{}", Uuid::new_v4().simple()),
                        context.account_id, context.channel_id, status, title, identity,
                        columns[0], columns[1], columns[2], columns[3], columns[4], columns[5],
                        columns[6], columns[7], agent, now, review_policy_json,
                        domain_archetype, style_variations_json
                    ],
                )
                .map_err(database_error)?;
        }
        let _ = self.sync_dna_for_context(&context)?;
        self.style_for(&context)?
            .ok_or_else(|| ForgeError::new("style_not_found", "Le style enregistré est introuvable."))
    }

    pub fn skills_list(
        &self,
        channel_id: Option<&str>,
        phase: Option<&str>,
        enabled_only: bool,
    ) -> ForgeResult<Vec<NicheSkillRecord>> {
        let context = self.active_context(channel_id)?;
        if let Some(phase) = phase {
            validate_phase(phase)?;
        }
        self.skills_for(&context, phase, enabled_only)
    }

    pub(super) fn skills_for(
        &self,
        context: &ForgeContext,
        phase: Option<&str>,
        enabled_only: bool,
    ) -> ForgeResult<Vec<NicheSkillRecord>> {
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {SKILL_COLUMNS} FROM niche_skills
                 WHERE account_id=?1 AND channel_id=?2 AND (?3 IS NULL OR phase=?3)
                 AND (?4=0 OR enabled=1)
                 ORDER BY priority DESC, slug ASC"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![context.account_id, context.channel_id, phase, i64::from(enabled_only)],
                skill_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error)).collect()
    }

    pub fn upsert_skill(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> ForgeResult<NicheSkillRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: SkillRequest = serde_json::from_value(normalize_keys(payload))
            .map_err(|error| ForgeError::invalid(format!("Requête de skill invalide : {error}")))?;
        let slug = validate_slug(&request.slug, "slug")?;
        validate_phase(&request.phase)?;
        let title = text_between(&request.title, 1, 100, "title")?;
        let objective = text_between(&request.objective, 1, 300, "objective")?;
        if request.rules.is_empty() {
            return Err(ForgeError::invalid("rules : 1 à 12 règles impératives requises."));
        }
        let rules = text_list(&request.rules, 12, 240, "rules")?;
        let commands = text_list(&request.allowed_commands, 10, 240, "allowedCommands")?;
        let checks = validate_checks(request.auto_checks)?;
        let creator_ids = text_list(&request.source_creator_ids, 20, 120, "sourceCreatorIds")?;
        if request.extends_global_skills.len() > 4 {
            return Err(ForgeError::invalid(
                "extendsGlobalSkills : 4 éléments maximum.",
            ));
        }
        let mut extends_global_skills = Vec::new();
        for raw in &request.extends_global_skills {
            let clean = validate_slug(raw, "extendsGlobalSkills")?;
            if !extends_global_skills.contains(&clean) {
                extends_global_skills.push(clean);
            }
        }
        let parameters = request.parameters.unwrap_or_else(|| serde_json::json!({}));
        if !parameters.is_object() || to_json(&parameters)?.len() > 8 * 1024 {
            return Err(ForgeError::invalid(
                "parameters doit être un objet JSON de moins de 8 Ko.",
            ));
        }
        let priority = request.priority.unwrap_or(50);
        if !(1..=100).contains(&priority) {
            return Err(ForgeError::invalid("priority doit être compris entre 1 et 100."));
        }
        let enabled = i64::from(request.enabled.unwrap_or(true));
        let now = now_ms();
        let existing: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT skill_id FROM niche_skills WHERE channel_id=?1 AND slug=?2",
                params![context.channel_id, slug],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        let skill_id = existing.clone().unwrap_or_else(|| format!("skl_{}", Uuid::new_v4().simple()));
        let values = (
            to_json(&rules)?,
            to_json(&parameters)?,
            to_json(&commands)?,
            to_json(&checks)?,
            to_json(&creator_ids)?,
            to_json(&extends_global_skills)?,
        );
        if existing.is_some() {
            self.database
                .connection
                .execute(
                    "UPDATE niche_skills SET phase=?1,title=?2,objective=?3,rules_json=?4,
                     parameters_json=?5,allowed_commands_json=?6,auto_checks_json=?7,
                     source_creator_ids_json=?8,priority=?9,enabled=?10,updated_at_ms=?11,
                     extends_global_skills_json=?12
                     WHERE skill_id=?13",
                    params![
                        request.phase, title, objective, values.0, values.1, values.2, values.3,
                        values.4, priority, enabled, now, values.5, skill_id
                    ],
                )
                .map_err(database_error)?;
        } else {
            self.database
                .connection
                .execute(
                    &format!(
                        "INSERT INTO niche_skills ({SKILL_COLUMNS})
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15,?16)"
                    ),
                    params![
                        skill_id, context.account_id, context.channel_id, slug, request.phase,
                        title, objective, values.0, values.1, values.2, values.3, values.4,
                        priority, enabled, now, values.5
                    ],
                )
                .map_err(database_error)?;
        }
        let saved = self
            .database
            .connection
            .query_row(
                &format!("SELECT {SKILL_COLUMNS} FROM niche_skills WHERE skill_id=?1"),
                [&skill_id],
                skill_from_row,
            )
            .map_err(database_error)?;
        let _ = self.sync_dna_for_context(&context)?;
        Ok(saved)
    }

    pub fn delete_skill(&mut self, skill_id: &str) -> ForgeResult<Value> {
        self.ensure_unlocked()?;
        let context = self.active_context(None)?;
        let deleted = self
            .database
            .connection
            .execute(
                "DELETE FROM niche_skills WHERE skill_id=?1 AND account_id=?2 AND channel_id=?3",
                params![skill_id.trim(), context.account_id, context.channel_id],
            )
            .map_err(database_error)?;
        if deleted == 0 {
            return Err(ForgeError::new(
                "skill_not_found",
                "Ce Niche Skill n’existe pas dans la niche active.",
            ));
        }
        let _ = self.sync_dna_for_context(&context)?;
        Ok(serde_json::json!({ "deleted": true, "skillId": skill_id.trim() }))
    }

    pub fn pack_export(&self, channel_id: Option<&str>) -> ForgeResult<NichePackExport> {
        let context = self.active_context(channel_id)?;
        Ok(NichePackExport {
            channel: self.channel_record(&context)?,
            style: self.style_for(&context)?,
            skills: self.skills_for(&context, None, false)?,
            template: self.template_for(&context)?,
            exported_at_ms: now_ms(),
        })
    }
}

pub const REVIEW_MODES: [&str; 3] = ["every_5min", "custom_interval", "full_auto_end_review"];
pub const DEFAULT_REVIEW_INTERVAL_SEC: u32 = 300;
pub const GLOBAL_REVIEW_POLICY_SETTING_KEY: &str = "active_planner_review_policy_default_v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewPolicy {
    pub mode: String,
    pub interval_sec: u32,
    pub full_auto_keep_initial_angle_gate: bool,
    pub silent_self_audit_hook_30s: bool,
    pub keep_final_export_gate: bool,
    pub pause_after_storyboard: bool,
    #[serde(default = "default_storyboard_pause_mode")]
    pub storyboard_pause_mode: String,
}

fn default_storyboard_pause_mode() -> String {
    "off".to_owned()
}

impl Default for ReviewPolicy {
    fn default() -> Self {
        Self {
            mode: "every_5min".to_owned(),
            interval_sec: DEFAULT_REVIEW_INTERVAL_SEC,
            full_auto_keep_initial_angle_gate: true,
            silent_self_audit_hook_30s: true,
            keep_final_export_gate: true,
            pause_after_storyboard: false,
            storyboard_pause_mode: "off".to_owned(),
        }
    }
}

impl ReviewPolicy {
    pub fn has_storyboard_pause(&self) -> bool {
        self.storyboard_pause_mode != "off" || self.pause_after_storyboard
    }

    pub fn normalize(mut self) -> ForgeResult<Self> {
        let mode = self.mode.trim().to_owned();
        if !REVIEW_MODES.contains(&mode.as_str()) {
            return Err(ForgeError::invalid(format!(
                "Mode de revue inconnu : {mode}."
            )));
        }
        self.mode = mode;
        match self.mode.as_str() {
            "every_5min" => self.interval_sec = DEFAULT_REVIEW_INTERVAL_SEC,
            "custom_interval" => {
                if !(60..=1800).contains(&self.interval_sec) {
                    return Err(ForgeError::invalid(
                        "intervalSec doit être compris entre 60 et 1800 secondes.",
                    ));
                }
            }
            "full_auto_end_review" => {
                self.interval_sec = DEFAULT_REVIEW_INTERVAL_SEC;
            }
            _ => {}
        }
        let sb_mode = self.storyboard_pause_mode.trim().to_owned();
        match sb_mode.as_str() {
            "" | "off" => {
                if self.pause_after_storyboard {
                    self.storyboard_pause_mode = "full_board".to_owned();
                } else {
                    self.storyboard_pause_mode = "off".to_owned();
                    self.pause_after_storyboard = false;
                }
            }
            "hook_only" | "full_board" => {
                self.storyboard_pause_mode = sb_mode;
                self.pause_after_storyboard = true;
            }
            other => {
                return Err(ForgeError::invalid(format!(
                    "Mode de pause storyboard inconnu : {other} (attendu off | hook_only | full_board)."
                )));
            }
        }
        self.silent_self_audit_hook_30s = true;
        Ok(self)
    }
}

#[cfg(test)]
mod design_tokens_tests {
    use super::{DesignTokens, VisualGrammar};

    #[test]
    fn visual_grammar_design_tokens_roundtrip_and_validation() {
        let legacy: VisualGrammar =
            serde_json::from_str(r#"{"defaultWorldId":"clean_studio"}"#).expect("legacy json");
        assert!(!legacy.design_tokens.allow_neon_glow);
        assert_eq!(legacy.design_tokens.caption_mode_16x9, "srt_sidecar");
        assert_eq!(legacy.design_tokens.canvas_bg_hex, "#111318");
        assert!(legacy.design_tokens.prefer_faceless_references);

        let serialized = serde_json::to_string(&legacy).expect("serialize");
        assert!(serialized.contains("\"captionMode16x9\":\"srt_sidecar\""));
        assert!(serialized.contains("\"captionMode9x16\":\"burned_kinetic\""));
        let decoded: VisualGrammar = serde_json::from_str(&serialized).expect("roundtrip");
        assert_eq!(decoded, legacy);

        let mut invalid = DesignTokens::default();
        invalid.canvas_bg_hex = "not-a-hex".to_owned();
        assert!(invalid.normalize().is_err());

        let mut bad_boxes = DesignTokens::default();
        bad_boxes.max_nested_boxes = 4;
        assert!(bad_boxes.normalize().is_err());
    }
}
