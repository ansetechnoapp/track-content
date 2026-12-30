//! Superviseur Rust événementiel (`dispatch_jobs`) : 0 polling au repos,
//! reprise crash `effect_indeterminate`, baux CEF/WebView2 à TTL dur et Disk Guard 25 Go.

pub mod disk_guard;
pub mod store;
pub mod supervisor;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const DEFAULT_STARTUP_GRACE_MS: u64 = 5_000;
pub const MAX_LLM_AGENT_SLOTS: usize = 2;
pub const MAX_API_LIGHT_SLOTS: usize = 3;
pub const MAX_CEF_BOUND_SLOTS: usize = 1;
pub const MAX_MEDIA_HEAVY_SLOTS: usize = 1;
pub const MAX_BACKGROUND_INDEX_SLOTS: usize = 1;
pub const MAX_INTERACTIVE_SLOTS: usize = 2;
pub const DEFAULT_MAX_WIP_PROJECTS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupervisorMode {
    Active,
    Drain,
    #[default]
    Paused,
}

impl SupervisorMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Drain => "drain",
            Self::Paused => "paused",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "active" | "running" => Ok(Self::Active),
            "drain" | "draining" => Ok(Self::Drain),
            "paused" | "pause" | "stopped" => Ok(Self::Paused),
            other => Err(format!(
                "Mode superviseur inconnu : '{other}'. Valeurs valides : active, drain, paused."
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueLane {
    Interactive,
    LlmAgent,
    ApiLight,
    CefBound,
    MediaHeavy,
    BackgroundIndex,
}

impl QueueLane {
    pub const ALL: [Self; 6] = [
        Self::Interactive,
        Self::LlmAgent,
        Self::ApiLight,
        Self::CefBound,
        Self::MediaHeavy,
        Self::BackgroundIndex,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Interactive => "interactive",
            Self::LlmAgent => "llm_agent",
            Self::ApiLight => "api_light",
            Self::CefBound => "cef_bound",
            Self::MediaHeavy => "media_heavy",
            Self::BackgroundIndex => "background_index",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "interactive" => Ok(Self::Interactive),
            "llm_agent" | "cli_agent" => Ok(Self::LlmAgent),
            "api_light" => Ok(Self::ApiLight),
            "cef_bound" => Ok(Self::CefBound),
            "media_heavy" => Ok(Self::MediaHeavy),
            "background_index" => Ok(Self::BackgroundIndex),
            other => Err(format!("Couloir de file inconnu : '{other}'.")),
        }
    }

    pub fn max_concurrency(self) -> usize {
        match self {
            Self::Interactive => MAX_INTERACTIVE_SLOTS,
            Self::LlmAgent => MAX_LLM_AGENT_SLOTS,
            Self::ApiLight => MAX_API_LIGHT_SLOTS,
            Self::CefBound => MAX_CEF_BOUND_SLOTS,
            Self::MediaHeavy => MAX_MEDIA_HEAVY_SLOTS,
            Self::BackgroundIndex => MAX_BACKGROUND_INDEX_SLOTS,
        }
    }

    pub fn label_fr(self) -> &'static str {
        match self {
            Self::Interactive => "Interactif",
            Self::LlmAgent => "Agents CLI",
            Self::ApiLight => "API / Voix",
            Self::CefBound => "Navigateur CEF",
            Self::MediaHeavy => "Rendu FFmpeg / OSR",
            Self::BackgroundIndex => "Indexation Mémoire",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    WaitingResources,
    WaitingZoneLease,
    WaitingHuman,
    WaitingQuota,
    WaitingAccountUnlock,
    Running,
    Completed,
    Failed,
    Cancelled,
    EffectIndeterminate,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::WaitingResources => "waiting_resources",
            Self::WaitingZoneLease => "waiting_zone_lease",
            Self::WaitingHuman => "waiting_human",
            Self::WaitingQuota => "waiting_quota",
            Self::WaitingAccountUnlock => "waiting_account_unlock",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::EffectIndeterminate => "effect_indeterminate",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "queued" => Self::Queued,
            "waiting_resources" => Self::WaitingResources,
            "waiting_zone_lease" => Self::WaitingZoneLease,
            "waiting_human" => Self::WaitingHuman,
            "waiting_quota" => Self::WaitingQuota,
            "waiting_account_unlock" => Self::WaitingAccountUnlock,
            "running" => Self::Running,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "effect_indeterminate" => Self::EffectIndeterminate,
            _ => Self::Failed,
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::EffectIndeterminate
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchJobRecord {
    pub job_id: String,
    pub idempotency_key: String,
    pub kind: String,
    pub queue_lane: QueueLane,
    pub account_id: String,
    pub channel_id: String,
    pub project_id: String,
    pub step_key: Option<String>,
    pub priority: i32,
    pub status: JobStatus,
    pub idempotent_retry: bool,
    pub requires_cef: bool,
    pub requires_ui_webview: bool,
    pub resource_memory_mib: u32,
    pub resource_cpu_threads: u32,
    pub wait_reason_fr: String,
    pub payload_json: Value,
    pub result_json: Option<Value>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub attempt: u32,
    pub max_attempts: u32,
    pub not_before_ms: i64,
    pub owner_pid: Option<u32>,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchEnqueueRequest {
    pub idempotency_key: String,
    pub kind: String,
    pub queue_lane: QueueLane,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub channel_id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub step_key: Option<String>,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default)]
    pub idempotent_retry: bool,
    #[serde(default)]
    pub requires_cef: bool,
    #[serde(default)]
    pub requires_ui_webview: bool,
    #[serde(default = "default_memory_mib")]
    pub resource_memory_mib: u32,
    #[serde(default = "default_cpu_threads")]
    pub resource_cpu_threads: u32,
    #[serde(default = "default_max_attempts")]
    pub max_attempts: u32,
    #[serde(default)]
    pub not_before_ms: i64,
    #[serde(default)]
    pub payload_json: Value,
}

fn default_priority() -> i32 {
    50
}

fn default_memory_mib() -> u32 {
    512
}

fn default_cpu_threads() -> u32 {
    1
}

fn default_max_attempts() -> u32 {
    3
}

/// Priorité Kanban « Stop starting, start finishing » : les étapes proches de la livraison
/// passent systématiquement devant les nouveaux lancements.
pub fn kanban_priority_for_phase(phase: &str) -> i32 {
    match phase.trim() {
        "delivery" => 100,
        "benchmark_audit" => 90,
        "assembly" => 80,
        "visuals" => 70,
        "audio" => 60,
        "script" => 50,
        "ideation" => 40,
        _ => 50,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneSummary {
    pub lane: QueueLane,
    pub label_fr: String,
    pub running: usize,
    pub queued: usize,
    pub waiting: usize,
    pub capacity: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootRecoveryReport {
    pub checked_at_ms: i64,
    pub requeued_idempotent: usize,
    pub marked_indeterminate: usize,
    pub recovered_job_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchSummary {
    pub mode: SupervisorMode,
    pub grace_active: bool,
    pub grace_remaining_ms: u64,
    pub running_count: usize,
    pub queued_count: usize,
    pub waiting_count: usize,
    pub waiting_human_count: usize,
    pub waiting_quota_count: usize,
    pub indeterminate_count: usize,
    pub completed_today_count: usize,
    pub active_wip_projects: usize,
    pub max_wip_projects: usize,
    pub has_active_cef_jobs: bool,
    pub has_active_ui_jobs: bool,
    pub lanes: Vec<LaneSummary>,
    pub disk_guard: disk_guard::DiskGuardStatus,
    pub last_boot_recovery: Option<BootRecoveryReport>,
    pub updated_at_ms: i64,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

// ---------------------------------------------------------------------------
// Baux vivants CEF / WebView2 à TTL dur + routage explicite target_id -> project_id
// ---------------------------------------------------------------------------

static CEF_LIVE_LEASES: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
static UI_LIVE_LEASES: OnceLock<Mutex<HashMap<String, i64>>> = OnceLock::new();
static CEF_TARGET_BINDINGS: OnceLock<Mutex<HashMap<String, (String, i64)>>> = OnceLock::new();

fn cef_leases() -> &'static Mutex<HashMap<String, i64>> {
    CEF_LIVE_LEASES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn ui_leases() -> &'static Mutex<HashMap<String, i64>> {
    UI_LIVE_LEASES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cef_target_bindings() -> &'static Mutex<HashMap<String, (String, i64)>> {
    CEF_TARGET_BINDINGS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn register_cef_lease(job_id: &str, ttl_ms: i64) {
    let expires_at = now_ms().saturating_add(ttl_ms.clamp(5_000, 900_000));
    let mut guard = cef_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.insert(job_id.to_owned(), expires_at);
}

pub fn release_cef_lease(job_id: &str) {
    let mut guard = cef_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.remove(job_id);
}

/// Retourne `true` uniquement si au moins un bail `cef_bound` est encore vivant (TTL non expiré).
/// Protège `CefIdleReaper` sans jamais risquer de bloquer CEF en RAM après un crash.
pub fn has_active_cef_jobs() -> bool {
    let now = now_ms();
    let mut guard = cef_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.retain(|_, exp| *exp > now);
    !guard.is_empty()
}

pub fn register_ui_lease(job_id: &str, ttl_ms: i64) {
    let expires_at = now_ms().saturating_add(ttl_ms.clamp(5_000, 900_000));
    let mut guard = ui_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.insert(job_id.to_owned(), expires_at);
}

pub fn release_ui_lease(job_id: &str) {
    let mut guard = ui_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.remove(job_id);
}

/// Retourne `true` uniquement si au moins un job UI/CanvasRenderer détient un bail vivant.
pub fn has_active_ui_jobs() -> bool {
    let now = now_ms();
    let mut guard = ui_leases()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.retain(|_, exp| *exp > now);
    !guard.is_empty()
}

/// Associe explicitement un onglet CEF (`target_id`) à un `project_id` autonome (TTL dur)
/// pour empêcher les téléchargements CEF de dériver vers `active_project_id` de l'UI.
pub fn bind_cef_target_to_project(target_id: &str, project_id: &str, ttl_ms: i64) {
    let tid = target_id.trim();
    let pid = project_id.trim();
    if tid.is_empty() || pid.is_empty() {
        return;
    }
    let expires_at = now_ms().saturating_add(ttl_ms.clamp(10_000, 3_600_000));
    let mut guard = cef_target_bindings()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.insert(tid.to_owned(), (pid.to_owned(), expires_at));
}

pub fn resolve_cef_target_project(target_id: &str) -> Option<String> {
    let now = now_ms();
    let mut guard = cef_target_bindings()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.retain(|_, (_, exp)| *exp > now);
    guard.get(target_id.trim()).map(|(pid, _)| pid.clone())
}

pub fn unbind_cef_target(target_id: &str) {
    let mut guard = cef_target_bindings()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.remove(target_id.trim());
}

pub fn notify_global_wake() {
    supervisor::notify_global_wake();
}
