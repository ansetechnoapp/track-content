use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const AUTOPILOT_STAGES: &[&str] = &[
    "ideation",
    "script",
    "audio",
    "visuals",
    "assembly",
    "benchmark_audit",
    "delivery",
];
pub const AUTOPILOT_RUN_STATUSES: &[&str] = &[
    "idle",
    "running",
    "waiting_human",
    "completed",
    "paused",
    "failed",
];
pub const DECISION_KINDS: &[&str] = &["choice", "review_segment", "provide_asset", "unlock_gate"];
pub const DECISION_STATUSES: &[&str] = &["pending", "resolved", "dismissed"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutopilotRunRecord {
    pub run_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub reference_video_id: Option<String>,
    pub benchmark_id: Option<String>,
    pub autonomy_mode: String,
    pub current_stage: String,
    pub status: String,
    pub goal_summary: String,
    pub stage_checkpoints: Vec<StageCheckpoint>,
    pub last_agent_id: String,
    pub last_note: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageCheckpoint {
    pub stage: String,
    pub completed_at_ms: i64,
    pub agent_id: String,
    pub summary: String,
    pub artifacts: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionOption {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(
        default,
        alias = "voice_session_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub voice_session_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanDecisionCard {
    pub decision_id: String,
    pub run_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub stage: String,
    pub kind: String,
    pub title: String,
    pub prompt: String,
    pub options: Vec<DecisionOption>,
    pub target_screen: String,
    pub target_studio_view: String,
    pub target_timecode_sec: Option<f64>,
    pub expected_asset_kind: String,
    pub blocking: bool,
    pub status: String,
    pub requested_by_agent: String,
    pub selected_option_id: String,
    pub response_text: String,
    pub provided_path: String,
    pub remembered_directive: String,
    pub created_at_ms: i64,
    pub resolved_at_ms: Option<i64>,
    pub updated_at_ms: i64,
    #[serde(default)]
    pub audio_session_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutopilotSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub run_count: usize,
    pub pending_decision_count: usize,
    pub active_run: Option<AutopilotRunRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NextActionBrief {
    pub account_id: String,
    pub autonomy_mode: String,
    pub agent_directives: Vec<String>,
    pub channel_id: String,
    pub channel_name: String,
    pub channel_dna: crate::workspace_hub::ChannelDna,
    pub project_id: Option<String>,
    pub run: Option<AutopilotRunRecord>,
    pub pending_decisions: Vec<HumanDecisionCard>,
    pub recently_resolved_decisions: Vec<HumanDecisionCard>,
    pub recommended_mode: String,
}

#[derive(Clone, Debug)]
pub struct AutopilotError {
    pub code: &'static str,
    pub message: String,
}

impl AutopilotError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AutopilotError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type AutopilotResult<T> = Result<T, AutopilotError>;

pub mod store;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSkillCandidate {
    pub project_id: String,
    pub decision_id: String,
    pub stage: String,
    pub scope_kind: String,
    pub scope_value: String,
    pub directive_text: String,
}

#[cfg(test)]
mod tests;
