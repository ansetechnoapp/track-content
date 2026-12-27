pub mod auth;
pub mod store;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyMode {
    Autopilot,
    Guided,
    ReviewAll,
}

impl Default for AutonomyMode {
    fn default() -> Self {
        Self::Autopilot
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct CollaborationPreferences {
    #[serde(alias = "autonomy_mode")]
    pub autonomy_mode: AutonomyMode,
    #[serde(alias = "preferred_language")]
    pub preferred_language: String,
    #[serde(alias = "decision_style")]
    pub decision_style: String,
    #[serde(alias = "auto_open_review_timecode")]
    pub auto_open_review_timecode: bool,
    #[serde(alias = "agent_directives")]
    pub agent_directives: Vec<String>,
}

impl Default for CollaborationPreferences {
    fn default() -> Self {
        Self {
            autonomy_mode: AutonomyMode::Autopilot,
            preferred_language: "fr".to_owned(),
            decision_style: "concise".to_owned(),
            auto_open_review_timecode: true,
            agent_directives: Vec::new(),
        }
    }
}

/// Bornes communes à l’ADN d’une chaîne et aux sujets de son plan.
pub const MIN_VIDEO_DURATION_SEC: u32 = 10;
pub const MAX_VIDEO_DURATION_SEC: u32 = 7200;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ChannelDna {
    pub editorial_promise: String,
    pub target_audience: String,
    pub target_duration_sec: u32,
    pub target_cut_interval_sec: f32,
    pub target_lufs: f32,
    pub default_world_id: Option<String>,
    pub default_recipe_id: Option<String>,
    pub tone_keywords: Vec<String>,
    pub avoid_rules: Vec<String>,
    pub preferred_skills: Vec<String>,
    pub reference_notes: String,
    pub max_ai_video_share_pct: u8,
    pub max_ai_video_clips: u8,
    pub monetization_safe_only: bool,
}

impl Default for ChannelDna {
    fn default() -> Self {
        Self {
            editorial_promise: String::new(),
            target_audience: String::new(),
            target_duration_sec: 600,
            target_cut_interval_sec: 3.5,
            target_lufs: -14.0,
            default_world_id: None,
            default_recipe_id: None,
            tone_keywords: Vec::new(),
            avoid_rules: Vec::new(),
            preferred_skills: Vec::new(),
            reference_notes: String::new(),
            max_ai_video_share_pct: 20,
            max_ai_video_clips: 8,
            monetization_safe_only: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub account_id: String,
    pub handle: String,
    pub display_name: String,
    pub email: String,
    pub avatar_color: String,
    pub collab_preferences: CollaborationPreferences,
    pub has_pin: bool,
    pub is_default: bool,
}

pub const NICHE_LINK_ROLES: [&str; 3] = ["core", "adjacent", "experiment"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelNicheBinding {
    pub niche_id: String,
    pub niche_slug: String,
    pub niche_name: String,
    pub niche_topic: String,
    pub accent_color: String,
    pub role: String,
    pub share_pct: u32,
    pub is_primary: bool,
    pub position: u32,
    pub notes: String,
    pub project_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelParentBinding {
    pub channel_id: String,
    pub channel_slug: String,
    pub channel_name: String,
    pub platform: String,
    pub cef_session_id: Option<String>,
    pub external_channel_id: Option<String>,
    pub external_handle: Option<String>,
    pub role: String,
    pub share_pct: u32,
    pub is_primary: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelNicheLinkRecord {
    pub channel_id: String,
    pub niche_id: String,
    pub account_id: String,
    pub role: String,
    pub share_pct: u32,
    pub is_primary: bool,
    pub position: u32,
    pub notes: String,
    pub linked_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelRecord {
    pub channel_id: String,
    pub account_id: String,
    pub slug: String,
    pub name: String,
    pub niche_topic: String,
    pub language: String,
    pub target_format: String,
    pub description: String,
    pub accent_color: String,
    pub dna: ChannelDna,
    pub is_default: bool,
    pub archived: bool,
    pub project_count: usize,
    /// Une seule plateforme par chaîne : `youtube` ou `tiktok`.
    pub platform: String,
    /// Session du Navigateur réservée à la chaîne; absente si elle a été supprimée.
    pub cef_session_id: Option<String>,
    /// Identité publique sur la plateforme (`UC…`, `@pseudo`).
    pub external_channel_id: Option<String>,
    pub external_handle: Option<String>,
    /// Niches exploitées par cette chaîne (relation 1 chaîne -> N niches).
    #[serde(default)]
    pub linked_niches: Vec<ChannelNicheBinding>,
    /// Chaînes parentes qui exploitent cette niche.
    #[serde(default)]
    pub parent_channels: Vec<ChannelParentBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectChannelBinding {
    pub channel_id: String,
    pub account_id: String,
    pub role: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceBootstrapSummary {
    pub active_account: AccountSummary,
    pub active_channel: ChannelRecord,
    pub accounts: Vec<AccountSummary>,
    pub channels: Vec<ChannelRecord>,
    pub project_channel_map: BTreeMap<String, ProjectChannelBinding>,
    #[serde(default)]
    pub channel_niche_links: Vec<ChannelNicheLinkRecord>,
    pub locked: bool,
    pub account_count: usize,
    pub channel_count: usize,
    pub project_count: usize,
}

#[derive(Clone, Debug)]
pub struct HubError {
    pub code: &'static str,
    pub message: String,
}

impl HubError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for HubError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type HubResult<T> = Result<T, HubError>;

pub fn bootstrap_summary_json() -> Result<Value, String> {
    store::WorkspaceHubStore::open()
        .and_then(|store| store.bootstrap_summary())
        .and_then(|summary| {
            serde_json::to_value(summary)
                .map_err(|error| HubError::new("serialization_error", error.to_string()))
        })
        .map_err(|error| error.to_string())
}

pub fn assign_project_to_active_channel(project_id: &str, role: &str) -> Result<Value, String> {
    let mut store = store::WorkspaceHubStore::open().map_err(|error| error.to_string())?;
    store
        .assign_project_to_active_channel(project_id, role)
        .map_err(|error| error.to_string())?;
    serde_json::to_value(store.bootstrap_summary().map_err(|error| error.to_string())?)
        .map_err(|error| format!("Impossible de sérialiser l’état workspace : {error}"))
}
