//! Forge de Niche (Lot F1) : import express de groupes de chaînes, style
//! multi-créateurs, Niche Skills exécutables et Gabarit de Plan à 19 étapes.
//!
//! Tout est isolé par `(account_id, channel_id)` et respecte le verrou PIN du
//! hub workspace. Aucun secret n'est persisté.

pub mod bootstrap;
pub mod compiler;
pub mod golden_examples;
pub mod mandatory_checks;
pub mod store;
pub mod store_skills;
pub use bootstrap::NicheBootstrapReport;
pub use golden_examples::{GoldenExampleDetail, GoldenExampleEntry, MAX_GOLDEN_EXAMPLES};

#[cfg(test)]
mod tests;

use crate::creators_radar::{CreatorRecord, CreatorVideoRecord, VideoPatternRecord};
use crate::workspace_hub::{ChannelDna, ChannelRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
pub use store_skills::{
    AudioSignature, DEFAULT_REVIEW_INTERVAL_SEC, GLOBAL_REVIEW_POLICY_SETTING_KEY, HookFormula,
    NarrativeArc, PacingRules, REVIEW_MODES, ReviewPolicy, StyleSourceCreator, StyleVariation,
    ThumbnailFormula, VisualGrammar,
};

pub const STYLE_STATUSES: [&str; 3] = ["draft", "ready", "needs_refresh"];
pub const SFX_DENSITIES: [&str; 3] = ["low", "medium", "high"];
pub const AUTO_CHECK_KINDS: [&str; 29] = [
    "non_empty_artifact",
    "file_exists",
    "max_static_span_sec",
    "target_lufs_range",
    "has_world_applied",
    "zero_clip_overlap",
    "min_clip_count",
    "min_audio_clip_count",
    "composition_exists",
    "min_word_count",
    "human_decision_resolved",
    "custom_receipt_flag",
    "min_distinct_visual_assets",
    "min_motion_animations",
    "min_audio_layers",
    "preview_contact_sheet_clean",
    "min_recent_niche_references",
    "min_retention_score",
    "min_monetization_score",
    "zero_copyright_blockers",
    "synthetic_disclosure_checked",
    "shot_list_format_diversity",
    "shot_list_zero_cost_discipline",
    "packaging_audit_ready",
    "storyboard_intention_ready",
    "storyboard_illustrated_audited",
    "voice_image_contract_ready",
    "voice_image_on_screen",
    "voice_image_seen",
];
pub const AUTO_CHECK_OPERATORS: [&str; 5] = ["eq", "lte", "gte", "range", "exists"];
pub const MAX_BATCH_ENTRIES: usize = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoCheckSpec {
    pub kind: String,
    pub operator: String,
    pub value: Value,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheStyleProfile {
    pub profile_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub version: u32,
    pub status: String,
    pub title: String,
    pub editorial_identity: String,
    pub source_creators: Vec<StyleSourceCreator>,
    pub hook_formula: HookFormula,
    pub pacing_rules: PacingRules,
    pub visual_grammar: VisualGrammar,
    pub audio_signature: AudioSignature,
    pub narrative_arc: NarrativeArc,
    pub thumbnail_formula: ThumbnailFormula,
    pub avoid_rules: Vec<String>,
    #[serde(default)]
    pub review_policy: ReviewPolicy,
    #[serde(default = "default_domain_archetype")]
    pub domain_archetype: String,
    #[serde(default)]
    pub style_variations: Vec<StyleVariation>,
    #[serde(default)]
    pub golden_examples: Vec<GoldenExampleEntry>,
    pub synthesized_by_agent: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

fn default_domain_archetype() -> String {
    "custom".to_owned()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheSkillRecord {
    pub skill_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub slug: String,
    pub phase: String,
    pub title: String,
    pub objective: String,
    pub rules: Vec<String>,
    pub parameters: Value,
    pub allowed_commands: Vec<String>,
    pub auto_checks: Vec<AutoCheckSpec>,
    pub source_creator_ids: Vec<String>,
    #[serde(default)]
    pub extends_global_skills: Vec<String>,
    pub priority: u32,
    pub enabled: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanTemplateStep {
    pub step_key: String,
    #[serde(default)]
    pub order_index: u32,
    pub phase: String,
    pub title: String,
    #[serde(default)]
    pub objective: String,
    #[serde(default)]
    pub requires_human_gate: bool,
    #[serde(default)]
    pub decision_kind: Option<String>,
    #[serde(default)]
    pub skill_slug: Option<String>,
    #[serde(default)]
    pub allowed_commands: Vec<String>,
    #[serde(default)]
    pub auto_checks: Vec<AutoCheckSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NichePlanTemplate {
    pub template_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub version: u32,
    pub title: String,
    pub steps: Vec<PlanTemplateStep>,
    pub compiled_from_profile_version: u32,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyCreatorBundle {
    pub creator: CreatorRecord,
    pub top_videos: Vec<CreatorVideoRecord>,
    pub patterns: Vec<VideoPatternRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaleCreatorNotice {
    pub creator_id: String,
    pub title: String,
    pub reference_tier: String,
    pub last_upload_at_ms: Option<i64>,
    pub median_upload_interval_days: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyTierCoverage {
    pub local_leaders_count: usize,
    pub us_vanguard_count: usize,
    pub rising_challengers_count: usize,
    pub ready_for_tri_tier_synthesis: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyTierGroups {
    pub local_calibration_creator_ids: Vec<String>,
    pub us_vanguard_creator_ids: Vec<String>,
    pub rising_signals_creator_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheStudyPack {
    pub channel: ChannelRecord,
    pub creator_count: usize,
    pub creators_with_videos_count: usize,
    pub studied_pattern_count: usize,
    pub ready_for_multi_creator_synthesis: bool,
    pub synthesis_guidance: String,
    pub window_days_applied: u32,
    pub include_stale: bool,
    pub stale_creators_excluded: Vec<StaleCreatorNotice>,
    pub tier_coverage: StudyTierCoverage,
    pub tier_groups: StudyTierGroups,
    pub creators: Vec<StudyCreatorBundle>,
    pub current_style: Option<NicheStyleProfile>,
    pub current_skills_count: usize,
    pub has_compiled_template: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchImportItem {
    pub input: String,
    pub status: String,
    pub creator_id: Option<String>,
    pub title: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchImportReport {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub total_submitted: usize,
    pub added_count: usize,
    pub existing_count: usize,
    pub failed_count: usize,
    pub synced: bool,
    pub sync_warnings: Vec<String>,
    pub items: Vec<BatchImportItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheForgeSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
    pub creator_count: usize,
    pub ready_for_multi_creator_synthesis: bool,
    pub style_status: Option<String>,
    pub style_version: Option<u32>,
    pub skill_count: usize,
    pub enabled_skill_count: usize,
    pub has_compiled_template: bool,
    pub template_step_count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDnaReport {
    pub channel_id: String,
    pub profile_version: u32,
    pub synced_skill_slugs: Vec<String>,
    pub updated_dna: ChannelDna,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NichePackExport {
    pub channel: ChannelRecord,
    pub style: Option<NicheStyleProfile>,
    pub skills: Vec<NicheSkillRecord>,
    pub template: Option<NichePlanTemplate>,
    pub exported_at_ms: i64,
}

#[derive(Clone, Debug)]
pub struct ForgeError {
    pub code: &'static str,
    pub message: String,
}

impl ForgeError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_payload", message)
    }
}

impl std::fmt::Display for ForgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type ForgeResult<T> = Result<T, ForgeError>;

pub(crate) fn from_hub(error: crate::workspace_hub::HubError) -> ForgeError {
    ForgeError::new(error.code, error.message)
}

pub(crate) fn from_radar(error: crate::creators_radar::RadarError) -> ForgeError {
    ForgeError::new(error.code, error.message)
}

pub(crate) fn database_error(error: impl std::fmt::Display) -> ForgeError {
    ForgeError::new(
        "database_error",
        format!("Erreur de stockage de la Forge de niche : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> ForgeError {
    ForgeError::new(
        "serialization_error",
        format!("Données de la Forge de niche invalides : {error}"),
    )
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

fn camel_case(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    let mut upper = false;
    for character in key.chars() {
        if character == '_' && !out.is_empty() {
            upper = true;
        } else if upper {
            out.extend(character.to_uppercase());
            upper = false;
        } else {
            out.push(character);
        }
    }
    out
}

/// Convertit récursivement les clés `snake_case` en `camelCase` (sauf le
/// contenu libre de `parameters`, `value` et `recipe`), pour accepter les deux formes.
pub(crate) fn normalize_keys(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, item) in map {
                let key = camel_case(key);
                let item = if key == "parameters" || key == "value" || key == "recipe" {
                    item.clone()
                } else {
                    normalize_keys(item)
                };
                out.insert(key, item);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize_keys).collect()),
        other => other.clone(),
    }
}

/// Sépare `channelId` du reste d'une requête normalisée.
pub fn split_channel_id(payload: &Value) -> ForgeResult<(Option<String>, Value)> {
    let mut normalized = normalize_keys(payload);
    let Some(object) = normalized.as_object_mut() else {
        return Err(ForgeError::invalid("La requête doit être un objet JSON."));
    };
    let channel = match object.remove("channelId") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some(id),
        Some(_) => return Err(ForgeError::invalid("channelId doit être une chaîne.")),
    };
    Ok((channel, normalized))
}

pub(crate) fn text_between(
    value: &str,
    min: usize,
    max: usize,
    label: &str,
) -> ForgeResult<String> {
    let value = value.trim();
    let count = value.chars().count();
    if count < min || count > max {
        return Err(ForgeError::invalid(format!(
            "{label} doit compter entre {min} et {max} caractères."
        )));
    }
    Ok(value.to_owned())
}

pub(crate) fn text_list(
    values: &[String],
    max_items: usize,
    max_chars: usize,
    label: &str,
) -> ForgeResult<Vec<String>> {
    if values.len() > max_items {
        return Err(ForgeError::invalid(format!(
            "{label} : {max_items} éléments maximum."
        )));
    }
    values
        .iter()
        .map(|value| text_between(value, 1, max_chars, label))
        .collect()
}
