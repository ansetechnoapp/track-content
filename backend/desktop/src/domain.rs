use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeManifest {
    pub schema_version: u32,
    pub id: String,
    pub version: u32,
    pub title: String,
    pub content_family: String,
    pub production_approach: String,
    pub media_mode: MediaMode,
    pub summary: String,
    pub inputs: Vec<InputDefinition>,
    pub tasks: Vec<TaskDefinition>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct InputDefinition {
    pub id: String,
    pub label: String,
    pub description: String,
    pub required: bool,
    pub kind: InputKind,
    pub agent_can_create: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    File,
    Directory,
    FileOrDirectory,
    Text,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskDefinition {
    pub id: String,
    pub title: String,
    pub executor: ExecutorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_contract: Option<AgentOutputContract>,
    pub depends_on: Vec<String>,
    pub resource_locks: Vec<String>,
    #[serde(default)]
    pub resource_estimate: Option<ResourceEstimate>,
    #[serde(default)]
    pub local_operation: Option<LocalOperation>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceEstimate {
    pub memory_mib: u32,
    pub cpu_threads: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecutorKind {
    AgentPlan,
    ReadOnlyTool,
    HumanReview,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentOutputContract {
    ClassificationV1,
    ProductionPlanV1,
    ProductionPlanV2,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaMode {
    UserSourceRequired,
    AgentCreatesOriginal,
    UserSourcePlusAgentGaps,
}

impl Default for MediaMode {
    fn default() -> Self {
        Self::UserSourceRequired
    }
}

impl std::fmt::Display for MediaMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            Self::UserSourceRequired => "Source(s) de départ à fournir par l’utilisateur",
            Self::AgentCreatesOriginal => {
                "Création originale prévue par l’agent (agent non connecté dans ce prototype)"
            }
            Self::UserSourcePlusAgentGaps => {
                "Sources utilisateur + créations d’appoint prévues par l’agent"
            }
        };
        f.write_str(label)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalOperation {
    ProbeMedia,
    InventoryMedia,
    InspectDataFile,
}

impl std::fmt::Display for LocalOperation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            Self::ProbeMedia => "Probe média avec FFprobe",
            Self::InventoryMedia => "Inventaire des médias locaux",
            Self::InspectDataFile => "Inspection locale des données",
        };
        f.write_str(label)
    }
}

impl std::fmt::Display for ExecutorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            Self::AgentPlan => "Plan préparé par l’agent",
            Self::ReadOnlyTool => "Outil en lecture seule",
            Self::HumanReview => "Revue avant action",
        };
        f.write_str(label)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PlannedTask {
    pub sequence: u32,
    pub id: String,
    pub title: String,
    pub executor: ExecutorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_contract: Option<AgentOutputContract>,
    pub depends_on: Vec<String>,
    pub resource_locks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_estimate: Option<ResourceEstimate>,
    pub local_operation: Option<LocalOperation>,
    pub status: String,
    pub result: Option<String>,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RunPlan {
    pub run_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub project_title: String,
    pub recipe_id: String,
    pub recipe_version: u32,
    pub content_family: String,
    pub production_approach: String,
    #[serde(default)]
    pub media_mode: MediaMode,
    pub brief: String,
    pub inputs: BTreeMap<String, String>,
    pub tasks: Vec<PlannedTask>,
    pub status: String,
    pub created_at_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_pid: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunSummary {
    pub run_id: String,
    pub project_id: Option<String>,
    pub project_title: String,
    pub recipe_id: String,
    pub recipe_version: u32,
    pub status: String,
    pub created_at_ms: i64,
}
