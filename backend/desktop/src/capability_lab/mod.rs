pub mod skill_proposals;
pub mod store;
mod store_ops;
pub mod tech_watch;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub const BENCHMARK_STATUSES: [&str; 4] = ["planned", "running", "evaluated", "archived"];
pub const BENCHMARK_VERDICTS: [&str; 4] = ["pending", "mastered", "fragile", "missing_gap"];
pub const GAP_LAYERS: [&str; 7] = ["rust", "webgl", "cli", "ui", "audio", "assets", "workflow"];
pub const GAP_SEVERITIES: [&str; 4] = ["critical", "high", "medium", "low"];
pub const GAP_STATUSES: [&str; 4] = ["open", "planned", "resolved", "wont_fix"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceBlueprintRecord {
    pub blueprint_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub video_id: String,
    pub youtube_video_id: String,
    pub reference_title: String,
    pub creator_title: String,
    pub hook_analysis: String,
    pub pacing_avg_cut_sec: f64,
    pub visual_density_score: i64,
    pub motion_style: String,
    pub audio_design_notes: String,
    pub packaging_notes: String,
    pub required_capabilities: Vec<String>,
    pub upgrade_opportunities: Vec<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityBenchmarkRecord {
    pub benchmark_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub video_id: Option<String>,
    pub blueprint_id: Option<String>,
    pub pattern_id: Option<String>,
    pub project_id: Option<String>,
    pub title: String,
    pub segment_start_sec: i64,
    pub segment_end_sec: i64,
    pub target_capability: String,
    pub status: String,
    pub verdict: String,
    pub agent_commands_used: Vec<String>,
    pub comparison_bundle_path: String,
    pub score_visual: Option<i64>,
    pub score_pacing: Option<i64>,
    pub score_audio: Option<i64>,
    pub score_overall: Option<i64>,
    pub findings: String,
    pub reusable_asset_ref: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftwareGapRecord {
    pub gap_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub benchmark_id: Option<String>,
    pub video_id: Option<String>,
    pub pattern_id: Option<String>,
    pub title: String,
    pub layer: String,
    pub severity: String,
    pub status: String,
    pub reference_timecode: String,
    pub evidence_path: String,
    pub symptom: String,
    pub proposed_solution: String,
    pub target_lot: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityLabSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
    pub blueprint_count: usize,
    pub benchmark_count: usize,
    pub mastered_count: usize,
    pub fragile_count: usize,
    pub missing_gap_count: usize,
    pub open_gap_count: usize,
    pub critical_gap_count: usize,
    pub new_tech_watch_count: usize,
    #[serde(default)]
    pub pending_skill_proposal_count: usize,
    pub recent_benchmarks: Vec<CapabilityBenchmarkRecord>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacklogExport {
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
    pub generated_at_ms: i64,
    pub total_gaps: usize,
    pub counts_by_severity: std::collections::BTreeMap<String, usize>,
    pub counts_by_layer: std::collections::BTreeMap<String, usize>,
    pub gaps: Vec<SoftwareGapRecord>,
    pub markdown: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabError {
    pub code: &'static str,
    pub message: String,
}

impl LabError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for LabError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type LabResult<T> = Result<T, LabError>;

pub(crate) fn database_error(error: impl std::fmt::Display) -> LabError {
    LabError::new(
        "database_error",
        format!("Erreur de stockage du Capability Lab : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> LabError {
    LabError::new(
        "serialization_error",
        format!("Données du Capability Lab invalides : {error}"),
    )
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}
