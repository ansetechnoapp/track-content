//! Plan Éditorial de Chaîne (Lot R2) : piliers, file de sujets et lancement atomique.
//!
//! Toutes les lectures et mutations restent isolées par `(account_id, channel_id)`.
//! Aucune dépendance circulaire : `active_planner` écrit directement dans
//! `channel_plan_items` par SQL, jamais par un appel de module.

pub mod launch;
mod pillar_health;
mod published_link;
pub mod store;
pub mod store_items;

#[cfg(test)]
mod e2e_multi_episode_tests;
#[cfg(test)]
mod tests;

use crate::channel_analytics::{DriftStatus, PillarDriftReport};
use crate::niche_forge::AutoCheckSpec;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PILLAR_FORMATS: [&str; 5] = [
    "deep_dive",
    "case_study",
    "breakdown",
    "narrative",
    "comparison",
];

pub const ITEM_STATUSES: [&str; 8] = [
    "idea",
    "proposed",
    "approved",
    "scheduled",
    "in_production",
    "ready_to_publish",
    "published",
    "dropped",
];

pub const ITEM_CREATED_BY: [&str; 2] = ["agent", "human"];
pub const MAX_PILLARS_PER_CHANNEL: usize = 12;
pub const MAX_ITEMS_PER_CHANNEL: usize = 200;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TopicSkillSeed {
    pub title: String,
    pub objective: String,
    pub rules_add: Vec<String>,
    pub parameters_override: Value,
    pub allowed_commands_add: Vec<String>,
    pub auto_checks_override: Vec<AutoCheckSpec>,
}

impl TopicSkillSeed {
    pub fn is_empty(&self) -> bool {
        self.rules_add.is_empty()
            && self.allowed_commands_add.is_empty()
            && self.auto_checks_override.is_empty()
            && self
                .parameters_override
                .as_object()
                .is_none_or(|object| object.is_empty())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPillarRecord {
    pub pillar_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub target_share_pct: u32,
    pub default_format: String,
    #[serde(default)]
    pub default_style_variation_id: String,
    pub priority: u32,
    pub archived: bool,
    pub item_count: usize,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

pub const MONETIZATION_MODES: [&str; 3] = [
    "adsense_only",
    "adsense_plus_affiliate",
    "adsense_plus_sponsor",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct MonetizationPlan {
    pub mode: String,
    pub offer_name: String,
    pub affiliate_url_or_note: String,
    pub target_slot_sec: Option<u32>,
    pub disclosure_text: String,
}

impl Default for MonetizationPlan {
    fn default() -> Self {
        Self {
            mode: "adsense_only".to_owned(),
            offer_name: String::new(),
            affiliate_url_or_note: String::new(),
            target_slot_sec: None,
            disclosure_text: String::new(),
        }
    }
}

/// En dessous, une vidéo est courte : son accroche tient en trois secondes.
pub const SHORT_VIDEO_MAX_SEC: u32 = 90;

/// Premier instant où une mention commerciale ne coupe plus l’accroche.
pub const fn min_slot_sec(target_duration_sec: u32) -> u32 {
    if target_duration_sec < SHORT_VIDEO_MAX_SEC {
        5
    } else {
        45
    }
}

impl MonetizationPlan {
    pub fn normalize(mut self, target_duration_sec: u32) -> PlanResult<Self> {
        let mode = self.mode.trim().to_owned();
        if !MONETIZATION_MODES.contains(&mode.as_str()) {
            return Err(PlanError::invalid(format!(
                "Mode de monétisation inconnu : {mode}."
            )));
        }
        self.mode = mode;
        self.offer_name = self.offer_name.trim().to_owned();
        self.affiliate_url_or_note = self.affiliate_url_or_note.trim().to_owned();
        self.disclosure_text = self.disclosure_text.trim().to_owned();
        if self.mode != "adsense_only" {
            if let Some(slot) = self.target_slot_sec {
                let short = target_duration_sec < SHORT_VIDEO_MAX_SEC;
                if slot < min_slot_sec(target_duration_sec) {
                    return Err(PlanError::invalid(if short {
                        "targetSlotSec doit être >= 5 s dans une vidéo de moins de 90 s (zéro interruption de l’accroche)."
                    } else {
                        "targetSlotSec doit être >= 45 s (zéro interruption du Hook 0-30 s)."
                    }));
                }
                if short && slot >= target_duration_sec {
                    return Err(PlanError::invalid(format!(
                        "targetSlotSec doit tomber avant la fin de la vidéo ({target_duration_sec} s)."
                    )));
                }
            }
            if self.disclosure_text.is_empty() {
                self.disclosure_text =
                    "Lien affilié / partenariat en description — sans surcoût pour vous.".to_owned();
            }
        }
        Ok(self)
    }

    /// Emplacement et consigne donnés au montage, même si la durée cible a
    /// changé depuis la saisie de l’emplacement.
    pub fn slot_guidance(&self, target_duration_sec: u32) -> (u32, &'static str) {
        let minimum = min_slot_sec(target_duration_sec);
        if target_duration_sec < SHORT_VIDEO_MAX_SEC {
            let latest = target_duration_sec.saturating_sub(1).max(minimum);
            let slot = self.target_slot_sec.unwrap_or(target_duration_sec / 2);
            (
                slot.clamp(minimum, latest),
                "durée 3-6 s, jamais dans l’accroche 0-3 s",
            )
        } else {
            (
                self.target_slot_sec.unwrap_or(60).max(minimum),
                "durée 15-25 s, jamais dans le Hook 0-30 s",
            )
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPlanItemRecord {
    pub item_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub pillar_id: Option<String>,
    pub title: String,
    pub angle: String,
    pub hook_seed: String,
    pub target_audience_promise: String,
    pub thumbnail_concept: String,
    pub target_duration_sec: u32,
    pub source_video_ids: Vec<String>,
    pub source_gap_ids: Vec<String>,
    pub project_skill_seed: TopicSkillSeed,
    #[serde(default)]
    pub monetization_plan: MonetizationPlan,
    #[serde(default)]
    pub style_variation_id: String,
    pub priority: u32,
    pub status: String,
    pub planned_publish_date: Option<String>,
    pub linked_project_id: Option<String>,
    pub linked_decision_id: Option<String>,
    #[serde(default)]
    pub published_external_id: Option<String>,
    #[serde(default)]
    pub published_url: Option<String>,
    #[serde(default)]
    pub published_at_ms: Option<i64>,
    pub created_by: String,
    pub notes: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPlanStatusCounts {
    pub idea: usize,
    pub proposed: usize,
    pub approved: usize,
    pub scheduled: usize,
    pub in_production: usize,
    pub ready_to_publish: usize,
    pub published: usize,
    pub dropped: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPlanSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub pillar_count: usize,
    pub total_items: usize,
    pub open_gaps_count: usize,
    pub status_counts: ChannelPlanStatusCounts,
    pub next_ready_item: Option<ChannelPlanItemRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pillar_alerts: Vec<PillarAlert>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PillarAlert {
    pub pillar_id: String,
    pub title: String,
    pub status: DriftStatus,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPlanGapBrief {
    pub gap_id: String,
    pub title: String,
    pub severity: String,
    pub layer: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelPlanBoard {
    pub summary: ChannelPlanSummary,
    pub pillars: Vec<ChannelPillarRecord>,
    pub items: Vec<ChannelPlanItemRecord>,
    pub open_gaps: Vec<ChannelPlanGapBrief>,
    #[serde(default)]
    pub pillar_drifts: Vec<PillarDriftReport>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchItemReport {
    pub item: ChannelPlanItemRecord,
    pub project_id: String,
    pub folder_id: Option<String>,
    pub created_new_project: bool,
    pub plan: crate::active_planner::ActivePlanRecord,
    pub step_count: usize,
    pub contextualized_steps: Vec<String>,
    pub topic_seed_skill: Option<crate::active_planner::ProjectSkillRecord>,
}

#[derive(Clone, Debug)]
pub struct PlanError {
    pub code: &'static str,
    pub message: String,
}

impl PlanError {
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

impl std::fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type PlanResult<T> = Result<T, PlanError>;

pub(crate) fn from_hub(error: crate::workspace_hub::HubError) -> PlanError {
    PlanError::new(error.code, error.message)
}

pub(crate) fn from_radar(error: crate::creators_radar::RadarError) -> PlanError {
    PlanError::new(error.code, error.message)
}

pub(crate) fn from_lab(error: crate::capability_lab::LabError) -> PlanError {
    PlanError::new(error.code, error.message)
}

pub(crate) fn from_planner(error: crate::active_planner::PlannerError) -> PlanError {
    PlanError::new(error.code, error.message)
}

pub(crate) fn database_error(error: impl std::fmt::Display) -> PlanError {
    PlanError::new(
        "database_error",
        format!("Erreur de stockage du plan de chaîne : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> PlanError {
    PlanError::new(
        "serialization_error",
        format!("Données du plan de chaîne invalides : {error}"),
    )
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

pub(crate) fn clip(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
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

/// Accepte `camelCase` et `snake_case` ; préserve les clés libres des objets métier.
pub(crate) fn normalize_keys(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                let normalized = camel_case(key);
                let item = if matches!(
                    normalized.as_str(),
                    "parameters" | "parametersOverride" | "value"
                ) {
                    item.clone()
                } else {
                    normalize_keys(item)
                };
                out.insert(normalized, item);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize_keys).collect()),
        other => other.clone(),
    }
}

pub(crate) fn payload_object(payload: Option<&Value>) -> Value {
    match payload {
        None | Some(Value::Null) => Value::Object(serde_json::Map::new()),
        Some(value) => normalize_keys(value),
    }
}

pub(crate) fn parse_payload<T: for<'de> Deserialize<'de>>(
    payload: Option<&Value>,
    label: &str,
) -> PlanResult<T> {
    let object = payload_object(payload);
    serde_json::from_value(object)
        .map_err(|error| PlanError::invalid(format!("Requête {label} invalide : {error}")))
}

/// Sépare `channelId` du corps de requête pour ne jamais le livrer à
/// `deny_unknown_fields`.
pub fn extract_channel_id(payload: &Value) -> PlanResult<(Option<String>, Value)> {
    let normalized = normalize_keys(payload);
    let Value::Object(mut map) = normalized else {
        return Err(PlanError::invalid("La requête doit être un objet JSON."));
    };
    let extracted = match map.remove("channelId") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => split_channel_id(Some(&id)),
        Some(_) => {
            return Err(PlanError::invalid("channelId doit être une chaîne."));
        }
    };
    Ok((extracted, Value::Object(map)))
}

pub(crate) fn split_channel_id(channel_id: Option<&str>) -> Option<String> {
    channel_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

pub(crate) fn validate_slug(raw: &str, field: &str) -> PlanResult<String> {
    let slug = raw.trim().to_ascii_lowercase();
    if !(2..=64).contains(&slug.len())
        || !slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(PlanError::invalid(format!(
            "{field} doit correspondre à ^[a-z0-9_-]{{2,64}}$."
        )));
    }
    Ok(slug)
}

pub(crate) fn text_between(raw: &str, min: usize, max: usize, field: &str) -> PlanResult<String> {
    let text = raw.trim();
    let count = text.chars().count();
    if count < min || count > max {
        return Err(PlanError::invalid(format!(
            "{field} doit contenir entre {min} et {max} caractères."
        )));
    }
    Ok(text.to_owned())
}

pub(crate) fn text_list(
    values: &[String],
    max_items: usize,
    max_len: usize,
    field: &str,
) -> PlanResult<Vec<String>> {
    if values.len() > max_items {
        return Err(PlanError::invalid(format!(
            "{field} accepte {max_items} éléments maximum."
        )));
    }
    let mut out: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        let text = value.trim();
        if text.is_empty() || text.chars().count() > max_len {
            return Err(PlanError::invalid(format!(
                "{field} doit contenir des chaînes de 1 à {max_len} caractères."
            )));
        }
        if !out.iter().any(|existing| existing == text) {
            out.push(text.to_owned());
        }
    }
    Ok(out)
}

/// Vérifie une date ISO `YYYY-MM-DD` en ASCII, mois et jour inclus.
pub(crate) fn validate_iso_date(raw: &str) -> PlanResult<String> {
    let date = raw.trim();
    let shaped = date.len() == 10
        && date.is_ascii()
        && date.as_bytes()[4] == b'-'
        && date.as_bytes()[7] == b'-'
        && date
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    let valid = shaped && {
        let year: i32 = date.get(0..4).and_then(|part| part.parse().ok()).unwrap_or(0);
        let month: u32 = date
            .get(5..7)
            .and_then(|part| part.parse().ok())
            .unwrap_or(0);
        let day: u32 = date
            .get(8..10)
            .and_then(|part| part.parse().ok())
            .unwrap_or(0);
        (1..=12).contains(&month) && (1..=max_day_for_month(year, month)).contains(&day)
    };
    if !valid {
        return Err(PlanError::invalid(
            "plannedPublishDate doit respecter le format YYYY-MM-DD et une date réelle.",
        ));
    }
    Ok(date.to_owned())
}

fn max_day_for_month(year: i32, month: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    }
}
