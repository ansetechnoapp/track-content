//! Hub Créateurs & Veille par niche (Lot N2).
//!
//! Chaque créateur, vidéo de référence et pattern technique horodaté est isolé
//! par `(account_id, channel_id)`. Aucun secret n'est persisté en SQLite : la clé
//! YouTube Data API v3 vit exclusivement dans le Gestionnaire d'informations
//! d'identification Windows (voir `keyring_store`).

pub mod keyring_store;
pub mod reference_pack;
pub mod store;
pub mod telemetry;
pub mod tiktok_oembed;
pub mod youtube;

pub use reference_pack::{
    NicheReferencePack, NicheReferenceVideo, resolve_prefer_faceless_for_channel,
    resolve_prefer_faceless_in_connection, select_niche_reference_pack,
    select_niche_reference_pack_with_options,
};

pub use telemetry::{CreatorHealthAlert, RadarHealthReport, TierHealthSummary};

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// Catégories strictes d'un pattern technique horodaté.
pub const PATTERN_CATEGORIES: [&str; 7] = [
    "hook",
    "pacing",
    "motion",
    "transition",
    "audio",
    "packaging",
    "narrative",
];

/// Statuts de triage d'une vidéo de référence.
pub const VIDEO_STATUSES: [&str; 4] = ["inbox", "to_study", "benchmarked", "dismissed"];

/// Pôles tri-tiers des chaînes de référence.
pub const REFERENCE_TIERS: [&str; 3] = ["local_leaders", "us_vanguard", "rising_challengers"];

/// Statuts de fraîcheur d'un créateur.
pub const FRESHNESS_STATUSES: [&str; 4] = ["fresh", "slow", "stale", "unknown"];

/// Fenêtre par défaut (en jours) pour l'étude multi-créateurs.
pub const DEFAULT_STUDY_WINDOW_DAYS: u32 = 180;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorRecord {
    pub creator_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub youtube_channel_id: String,
    pub handle: String,
    pub title: String,
    pub avatar_url: String,
    pub subscriber_count: Option<i64>,
    pub baseline_views: f64,
    pub notes: String,
    pub last_synced_at_ms: Option<i64>,
    pub reference_tier: String,
    pub market_lang: String,
    pub cadence_target_days: Option<u32>,
    pub last_upload_at_ms: Option<i64>,
    pub median_upload_interval_days: Option<f64>,
    pub uploads_last_30d: u32,
    pub uploads_last_90d: u32,
    pub freshness_status: String,
    pub growth_velocity_score: f64,
    #[serde(default)]
    pub is_faceless: bool,
    #[serde(default = "youtube_platform")]
    pub platform: String,
    #[serde(default)]
    pub external_creator_id: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

pub const PLATFORM_YOUTUBE: &str = "youtube";
pub const PLATFORM_TIKTOK: &str = "tiktok";
/// Les colonnes historiques `youtube_*` portent la clé unique d’une ligne dans sa niche :
/// ce préfixe y range TikTok sans jamais croiser un identifiant YouTube.
pub(crate) const TIKTOK_KEY_PREFIX: &str = "tiktok:";
pub(crate) const TIKTOK_PIN_SOURCE: &str = "tiktok_pin";

fn youtube_platform() -> String {
    PLATFORM_YOUTUBE.to_owned()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatorVideoRecord {
    pub video_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub creator_id: Option<String>,
    pub youtube_video_id: String,
    #[serde(default = "youtube_platform")]
    pub platform: String,
    /// Identifiant de la vidéo sur sa plateforme, sans préfixe de rangement.
    #[serde(default)]
    pub external_video_id: String,
    pub creator_title: String,
    pub title: String,
    pub description: String,
    pub thumbnail_url: String,
    pub video_url: String,
    pub published_at_ms: i64,
    pub duration_sec: u32,
    pub is_short: bool,
    pub view_count: i64,
    pub like_count: i64,
    pub comment_count: i64,
    pub outlier_ratio: f64,
    pub discovery_ratio: f64,
    pub source_kind: String,
    pub status: String,
    pub watched: bool,
    pub user_notes: String,
    pub sponsors: Vec<String>,
    pub synced_at_ms: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoPatternRecord {
    pub pattern_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub video_id: String,
    pub start_sec: u32,
    pub end_sec: u32,
    pub category: String,
    pub title: String,
    pub technique_notes: String,
    pub target_capability: String,
    #[serde(default)]
    pub visual_format_id: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarSummary {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
    pub creator_count: usize,
    pub followed_video_count: usize,
    pub outlier_video_count: usize,
    pub discovery_video_count: usize,
    pub to_study_count: usize,
    pub benchmarked_count: usize,
    pub api_key_configured: bool,
    pub last_synced_at_ms: Option<i64>,
    pub local_leaders_count: usize,
    pub us_vanguard_count: usize,
    pub rising_challengers_count: usize,
    pub fresh_creator_count: usize,
    pub slow_creator_count: usize,
    pub stale_creator_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub creator_count: usize,
    pub video_count: usize,
    pub enriched_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadarError {
    pub code: &'static str,
    pub message: String,
}

impl RadarError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for RadarError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

pub type RadarResult<T> = Result<T, RadarError>;

/// Convertit une erreur de stockage workspace en erreur radar.
pub(crate) fn from_hub(error: crate::workspace_hub::HubError) -> RadarError {
    RadarError::new(error.code, error.message)
}

pub(crate) fn database_error(error: impl std::fmt::Display) -> RadarError {
    RadarError::new(
        "database_error",
        format!("Erreur de stockage du hub créateurs : {error}"),
    )
}

pub(crate) fn serialization_error(error: impl std::fmt::Display) -> RadarError {
    RadarError::new(
        "serialization_error",
        format!("Données du hub créateurs invalides : {error}"),
    )
}

pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}
