//! Planificateur actif (Lot F2) : rails d'exécution bornés pour petits agents.
//!
//! Un plan actif est instancié depuis le Gabarit de Plan de la Forge de niche,
//! puis un petit agent boucle uniquement sur `next_mission` → `complete_step`.
//! Chaque clôture d'étape est vérifiée de façon déterministe en Rust, et toute
//! boucle d'échec escalade automatiquement vers une décision humaine de
//! l'autopilote. Tout reste isolé par `(account_id, channel_id)`.

pub mod mission;
pub mod plan_evolution;
pub mod plan_init;
pub mod project_skills;
pub mod review_batch;
pub mod review_policy;
pub mod skill_resolver;
pub mod store;
pub mod store_ops;
pub mod verifier;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod project_skills_tests;

#[cfg(test)]
mod benchmark_e2e_tests;

#[cfg(test)]
mod verifier_studio_first_tests;

use crate::niche_forge::{AutoCheckSpec, NichePlanTemplate, NicheSkillRecord};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PLAN_STATUSES: [&str; 5] = [
    "active",
    "waiting_human",
    "paused",
    "completed",
    "cancelled",
];
pub const STEP_STATUSES: [&str; 6] = [
    "pending",
    "active",
    "waiting_human",
    "blocked",
    "done",
    "skipped",
];
/// Plafond strict du nombre d'étapes d'un plan actif.
pub const MAX_STEPS_PER_PLAN: usize = 40;
/// Budget strict du colis de mission pour un petit agent.
pub const MISSION_BUDGET_BYTES: usize = 6_000;
pub const DEFAULT_MAX_ATTEMPTS: u32 = 3;
pub const MAX_ATTEMPTS_LIMIT: u32 = 6;
pub const COMPLETE_COMMAND_PREFIX: &str = "track-content-desktop active-planner complete";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlanRecord {
    pub plan_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub run_id: Option<String>,
    pub template_id: String,
    pub template_version: u32,
    pub style_profile_version: u32,
    pub title: String,
    pub status: String,
    pub current_step_id: Option<String>,
    pub total_steps: u32,
    pub completed_steps: u32,
    pub last_agent_id: String,
    pub last_note: String,
    #[serde(default)]
    pub review_policy: crate::niche_forge::ReviewPolicy,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlanStepRecord {
    pub step_id: String,
    pub plan_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub step_key: String,
    pub order_index: u32,
    pub phase: String,
    pub title: String,
    pub objective: String,
    pub status: String,
    pub requires_human_gate: bool,
    pub decision_kind: Option<String>,
    pub linked_decision_id: Option<String>,
    pub skill_slug: Option<String>,
    pub allowed_commands: Vec<String>,
    pub auto_checks: Vec<AutoCheckSpec>,
    pub attempt_count: u32,
    pub max_attempts: u32,
    pub last_check_results: Vec<PlanCheckResult>,
    pub last_error: String,
    pub artifact_summary: String,
    pub artifact_paths: Vec<String>,
    pub preview_meta: Value,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCheckResult {
    pub kind: String,
    pub operator: String,
    pub label: String,
    pub passed: bool,
    /// Valeur réellement mesurée sur la composition, le disque ou le reçu.
    pub measured: Value,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepReceiptRecord {
    pub receipt_id: String,
    pub plan_id: String,
    pub step_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub attempt_number: u32,
    pub agent_id: String,
    pub outcome: String,
    pub summary: String,
    pub metrics: Value,
    pub check_results: Vec<PlanCheckResult>,
    pub artifacts: Vec<String>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlanDetail {
    pub plan: ActivePlanRecord,
    pub steps: Vec<ActivePlanStepRecord>,
    pub receipts: Vec<StepReceiptRecord>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePlannerSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub plan_count: usize,
    pub pending_human_count: usize,
    pub active_plan: Option<ActivePlanRecord>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionProgress {
    pub completed_steps: u32,
    pub total_steps: u32,
    pub progress_pct: u32,
    pub current_phase: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionStep {
    pub step_id: String,
    pub step_key: String,
    pub order_index: u32,
    pub phase: String,
    pub title: String,
    pub objective: String,
    pub status: String,
    pub attempt_count: u32,
    pub max_attempts: u32,
    pub requires_human_gate: bool,
    pub decision_kind: Option<String>,
    pub linked_decision_id: Option<String>,
    pub last_error: String,
    pub last_check_results: Vec<PlanCheckResult>,
}

/// Digeste compact d'un seul Niche Skill : jamais la liste globale.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionSkillDigest {
    pub slug: String,
    pub title: String,
    pub objective: String,
    pub rules: Vec<String>,
    pub parameters: Value,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionStyleHints {
    pub style_title: String,
    pub target_cut_interval_sec: f64,
    pub max_static_span_sec: f64,
    pub target_lufs: f64,
    pub default_world_id: Option<String>,
    pub hook_target_duration_sec: u32,
    pub thumbnail_max_words: u32,
    pub avoid_rules: Vec<String>,
    pub max_ai_video_share_pct: u8,
    pub max_ai_video_clips: u8,
    pub monetization_safe_only: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub golden_example_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviousStepContext {
    pub step_key: String,
    pub title: String,
    pub artifact_summary: String,
    pub artifact_paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDecisionSummary {
    pub decision_id: String,
    pub title: String,
    pub kind: String,
    pub blocking: bool,
}

pub const PROJECT_SKILL_SCOPES: [&str; 3] = ["project", "phase", "step"];
pub const PROJECT_SKILL_ORIGINS: [&str; 3] =
    ["topic_seed", "agent_discovered", "human_decision"];
pub const MAX_PROJECT_SKILLS_PER_PROJECT: usize = 24;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSkillRecord {
    pub project_skill_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub slug: String,
    pub scope_kind: String,
    pub scope_value: String,
    pub base_niche_skill_slug: Option<String>,
    pub title: String,
    pub objective: String,
    pub rules_add: Vec<String>,
    pub rules_replace: Vec<String>,
    pub parameters_override: Value,
    pub allowed_commands_add: Vec<String>,
    pub auto_checks_override: Vec<AutoCheckSpec>,
    pub origin: String,
    pub origin_decision_id: Option<String>,
    pub promoted_to_niche_skill_id: Option<String>,
    pub priority: u32,
    pub enabled: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveRuleItem {
    pub text: String,
    pub source: String,
    pub source_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSkillHintDigest {
    pub id: String,
    pub section: String,
    pub title: String,
    pub summary: String,
    pub use_when: String,
    #[serde(default)]
    pub not_when: String,
    #[serde(default)]
    pub entry_command: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveStepSkill {
    pub project_id: String,
    pub step_id: String,
    pub step_key: String,
    pub phase: String,
    pub base_niche_skill_slug: Option<String>,
    pub base_niche_skill_title: Option<String>,
    pub objective: String,
    pub global_hints: Vec<GlobalSkillHintDigest>,
    pub rules: Vec<EffectiveRuleItem>,
    pub parameters: Value,
    pub allowed_commands: Vec<String>,
    pub auto_checks: Vec<AutoCheckSpec>,
    pub applied_project_skill_ids: Vec<String>,
    pub applied_project_skill_slugs: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteSkillReport {
    pub project_skill: ProjectSkillRecord,
    pub niche_skill: NicheSkillRecord,
    pub created_new_niche_skill: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PromoteStepReport {
    pub step: ActivePlanStepRecord,
    pub template: NichePlanTemplate,
    pub created_new_template_step: bool,
}

/// Colis de mission borné : tout ce qu'un petit agent doit savoir en un appel.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionPacket {
    pub plan_id: String,
    pub project_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub plan_status: String,
    pub progress: MissionProgress,
    pub step: Option<MissionStep>,
    pub niche_skill: Option<MissionSkillDigest>,
    pub global_skill_hints: Vec<GlobalSkillHintDigest>,
    pub applied_project_skill_ids: Vec<String>,
    pub style_hints: MissionStyleHints,
    pub allowed_commands: Vec<String>,
    pub auto_checks: Vec<AutoCheckSpec>,
    pub previous_step_summary: Option<PreviousStepContext>,
    pub pending_human_decisions: Vec<PendingDecisionSummary>,
    #[serde(default)]
    pub review_policy: crate::niche_forge::ReviewPolicy,
    pub complete_command_hint: String,
    pub budget_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepCompletionReport {
    pub passed: bool,
    pub escalated: bool,
    pub decision_id: Option<String>,
    pub step: ActivePlanStepRecord,
    pub next_step: Option<ActivePlanStepRecord>,
    pub plan: ActivePlanRecord,
    pub check_results: Vec<PlanCheckResult>,
    pub diagnostic: String,
}

#[derive(Clone, Debug)]
pub struct PlannerError {
    pub code: &'static str,
    pub message: String,
}

impl PlannerError {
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

impl std::fmt::Display for PlannerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type PlannerResult<T> = Result<T, PlannerError>;

pub(crate) fn from_forge(error: crate::niche_forge::ForgeError) -> PlannerError {
    PlannerError::new(error.code, error.message)
}

pub(crate) fn from_hub(error: crate::workspace_hub::HubError) -> PlannerError {
    PlannerError::new(error.code, error.message)
}

pub(crate) fn from_autopilot(error: crate::autopilot::AutopilotError) -> PlannerError {
    PlannerError::new(error.code, error.message)
}

pub(crate) fn database_error(error: impl std::fmt::Display) -> PlannerError {
    PlannerError::new(
        "database_error",
        format!("Erreur de stockage du planificateur actif : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> PlannerError {
    PlannerError::new(
        "serialization_error",
        format!("Données du planificateur actif invalides : {error}"),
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

/// Accepte les deux formes `camelCase` et `snake_case` pour les requêtes agent.
pub(crate) fn normalize_keys(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                let key = camel_case(key);
                let item = if key == "parameters"
                    || key == "parametersOverride"
                    || key == "parameters_override"
                    || key == "flags"
                    || key == "metrics"
                {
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

/// Convertit une charge utile optionnelle en objet normalisé.
pub(crate) fn payload_object(payload: Option<&Value>) -> Value {
    match payload {
        None | Some(Value::Null) => Value::Object(serde_json::Map::new()),
        Some(value) => normalize_keys(value),
    }
}

pub(crate) fn clip(text: &str, max: usize) -> String {
    text.trim().chars().take(max).collect()
}

pub(crate) fn parse_payload<T: for<'de> Deserialize<'de>>(
    payload: Option<&Value>,
    label: &str,
) -> PlannerResult<T> {
    let object = payload_object(payload);
    serde_json::from_value(object)
        .map_err(|error| PlannerError::invalid(format!("Requête {label} invalide : {error}")))
}

pub(crate) fn valid_project_id(project_id: &str) -> PlannerResult<&str> {
    let project_id = project_id.trim();
    if project_id.is_empty() || project_id.chars().count() > 128 {
        return Err(PlannerError::new(
            "invalid_project_id",
            "L'identifiant du projet doit contenir entre 1 et 128 caractères.",
        ));
    }
    Ok(project_id)
}
