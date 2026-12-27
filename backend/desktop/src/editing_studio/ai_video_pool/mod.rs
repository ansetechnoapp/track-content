//! Pool Vidéo IA 0 € Monétisable, Provenance SHA-256 & Planification A-roll/B-roll (Lots L1-L3).

pub mod planner;
pub mod provenance_store;
pub mod quota;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use url::Url;

pub const AI_VIDEO_PROVIDERS_JSON: &str =
    include_str!("../../../resources/editing-studio/ai-video-providers.v1.json");
pub const DEFAULT_MAX_AI_VIDEO_SHARE_PCT: u8 = 20;
pub const DEFAULT_HARD_BLOCK_AI_VIDEO_SHARE_PCT: u8 = 25;
pub const DEFAULT_MAX_AI_VIDEO_CLIPS: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginKind {
    #[default]
    RealFootage,
    NativeMotion,
    AiImage,
    AiVideo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommercialStatus {
    VerifiedCommercial,
    NonCommercial,
    #[default]
    Unverified,
}

impl CommercialStatus {
    /// Retourne le statut le plus restrictif (anti-blanchiment sur upscale).
    pub fn most_restrictive(self, other: Self) -> Self {
        match (self, other) {
            (Self::NonCommercial, _) | (_, Self::NonCommercial) => Self::NonCommercial,
            (Self::Unverified, _) | (_, Self::Unverified) => Self::Unverified,
            (Self::VerifiedCommercial, Self::VerifiedCommercial) => Self::VerifiedCommercial,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatermarkStatus {
    #[default]
    Clean,
    InvisibleC2paSynthid,
    VisibleEndcard,
    VisibleBurned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiVideoRole {
    ARollHero,
    BRollInsert,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiVideoMode {
    #[default]
    FirstFrameI2v,
    StartEndI2v,
    TextToVideo,
}

impl AiVideoMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FirstFrameI2v => "first_frame_i2v",
            Self::StartEndI2v => "start_end_i2v",
            Self::TextToVideo => "text_to_video",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiVideoBeatState {
    Planned,
    AnchorReady,
    Imported,
    Transferred,
}

/// Spécification d'un beat vidéo IA dans le plan de montage (table compagnon SSOT).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AiVideoBeatSpec {
    pub role: Option<AiVideoRole>,
    pub mode: AiVideoMode,
    pub format_id: Option<String>,
    pub preferred_provider: Option<String>,
    pub start_frame_candidate_id: Option<String>,
    pub end_frame_candidate_id: Option<String>,
    pub motion_prompt: String,
    pub target_duration_sec: Option<u8>,
}

/// Provenance commerciale globale d'un média indexée par SHA-256.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaProvenanceV1 {
    pub schema_version: u32,
    pub provider_id: String,
    pub model_id: String,
    pub origin_kind: OriginKind,
    pub commercial_status: CommercialStatus,
    pub license_spdx: String,
    pub ai_role: Option<AiVideoRole>,
    pub generation_method: String,
    pub has_embedded_ai_audio: bool,
    pub needs_endcard_trim_ms: u32,
    pub watermark_status: WatermarkStatus,
    pub source_url: String,
    pub anchor_frame_sha256: Option<String>,
    pub input_sha256: Option<String>,
    pub output_sha256: Option<String>,
    pub passage_id: Option<String>,
    pub notes: String,
}

impl Default for MediaProvenanceV1 {
    fn default() -> Self {
        Self {
            schema_version: 1,
            provider_id: String::new(),
            model_id: String::new(),
            origin_kind: OriginKind::RealFootage,
            commercial_status: CommercialStatus::Unverified,
            license_spdx: String::new(),
            ai_role: None,
            generation_method: String::new(),
            has_embedded_ai_audio: false,
            needs_endcard_trim_ms: 0,
            watermark_status: WatermarkStatus::Clean,
            source_url: String::new(),
            anchor_frame_sha256: None,
            input_sha256: None,
            output_sha256: None,
            passage_id: None,
            notes: String::new(),
        }
    }
}

impl MediaProvenanceV1 {
    pub fn is_ai_generated(&self) -> bool {
        matches!(self.origin_kind, OriginKind::AiImage | OriginKind::AiVideo)
    }

    pub fn is_ai_video(&self) -> bool {
        self.origin_kind == OriginKind::AiVideo
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeAiCaps {
    pub max_ai_video_share_pct: u8,
    pub hard_block_ai_video_share_pct: u8,
    pub max_ai_video_clips: u8,
    pub max_a_roll_hero_clips: u8,
    pub max_b_roll_insert_clips: u8,
    pub monetization_safe_only: bool,
    pub mute_ai_audio_by_default: bool,
}

impl Default for EpisodeAiCaps {
    fn default() -> Self {
        Self {
            max_ai_video_share_pct: DEFAULT_MAX_AI_VIDEO_SHARE_PCT,
            hard_block_ai_video_share_pct: DEFAULT_HARD_BLOCK_AI_VIDEO_SHARE_PCT,
            max_ai_video_clips: DEFAULT_MAX_AI_VIDEO_CLIPS,
            max_a_roll_hero_clips: 3,
            max_b_roll_insert_clips: 5,
            monetization_safe_only: true,
            mute_ai_audio_by_default: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiVideoProviderSpec {
    pub id: String,
    pub label: String,
    pub priority: u8,
    pub tier: String,
    pub execution_lane: String,
    pub url: String,
    pub hosts: Vec<String>,
    pub commercial_status: CommercialStatus,
    #[serde(default)]
    pub license_note: String,
    pub daily_clip_limit: u32,
    pub reset_mode: String,
    pub reset_utc_hour: Option<u8>,
    pub peak_pause_utc_start_hour: Option<u8>,
    pub peak_pause_utc_end_hour: Option<u8>,
    pub supports_16x9: bool,
    pub supports_9x16: bool,
    pub supported_modes: Vec<String>,
    pub allowed_roles: Vec<String>,
    pub allowed_models: Vec<String>,
    pub denied_models: Vec<String>,
    pub max_resolution: String,
    pub default_duration_sec: u8,
    pub watermark_status: WatermarkStatus,
    pub has_embedded_ai_audio: bool,
    pub default_trim_tail_ms: u32,
    pub retention_purge_hours: Option<u32>,
    #[serde(default)]
    pub notes: String,
}

impl AiVideoProviderSpec {
    pub fn is_model_denied(&self, model_id: &str) -> bool {
        let lower = model_id.trim().to_ascii_lowercase();
        if lower.is_empty() {
            return false;
        }
        self.denied_models
            .iter()
            .any(|denied| lower.contains(&denied.to_ascii_lowercase()))
    }

    pub fn supports_mode(&self, mode: AiVideoMode) -> bool {
        self.supported_modes.iter().any(|m| m == mode.as_str())
    }

    pub fn supports_role(&self, role: AiVideoRole) -> bool {
        let key = match role {
            AiVideoRole::ARollHero => "a_roll_hero",
            AiVideoRole::BRollInsert => "b_roll_insert",
        };
        self.allowed_roles.iter().any(|r| r == key)
    }

    pub fn is_in_peak_pause_utc(&self, utc_hour: u8) -> bool {
        match (self.peak_pause_utc_start_hour, self.peak_pause_utc_end_hour) {
            (Some(start), Some(end)) if start < end => utc_hour >= start && utc_hour < end,
            (Some(start), Some(end)) if start > end => utc_hour >= start || utc_hour < end,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlacklistedProviderSpec {
    pub id: String,
    pub hosts: Vec<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiVideoRegistry {
    pub schema_version: u32,
    pub updated_at: String,
    #[serde(default)]
    pub timezone_reference: String,
    pub default_episode_caps: EpisodeAiCaps,
    pub providers: Vec<AiVideoProviderSpec>,
    pub blacklisted_providers: Vec<BlacklistedProviderSpec>,
}

pub fn load_builtin_registry() -> Result<AiVideoRegistry, String> {
    serde_json::from_str(AI_VIDEO_PROVIDERS_JSON)
        .map_err(|err| format!("Registre ai-video-providers.v1.json invalide : {err}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostClassification {
    Whitelisted(Box<AiVideoProviderSpec>),
    Blacklisted(BlacklistedProviderSpec),
    Unknown,
}

fn host_matches(host: &str, pattern: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    let p = pattern.trim().to_ascii_lowercase();
    h == p || h.ends_with(&format!(".{p}"))
}

/// Classe une URL de page source contre la liste blanche et la liste noire monétisation.
pub fn classify_url_provider(registry: &AiVideoRegistry, raw_url: &str) -> HostClassification {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return HostClassification::Unknown;
    };
    let Some(host) = parsed.host_str() else {
        return HostClassification::Unknown;
    };
    // La liste noire prévaut toujours pour éviter toute fuite commerciale (ex. Pavo).
    for blocked in &registry.blacklisted_providers {
        if blocked.hosts.iter().any(|h| host_matches(host, h)) {
            return HostClassification::Blacklisted(blocked.clone());
        }
    }
    for provider in &registry.providers {
        if provider.hosts.iter().any(|h| host_matches(host, h)) {
            return HostClassification::Whitelisted(Box::new(provider.clone()));
        }
    }
    HostClassification::Unknown
}

/// Construit une fiche `MediaProvenanceV1` à partir d'une URL source, du type de média et d'un modèle optionnel.
pub fn build_provenance_from_url(
    registry: &AiVideoRegistry,
    source_url: &str,
    origin_kind: OriginKind,
    model_id: Option<&str>,
    ai_role: Option<AiVideoRole>,
) -> Option<MediaProvenanceV1> {
    let model = model_id.unwrap_or("").trim().to_owned();
    match classify_url_provider(registry, source_url) {
        HostClassification::Blacklisted(blocked) => Some(MediaProvenanceV1 {
            schema_version: 1,
            provider_id: blocked.id,
            model_id: model,
            origin_kind,
            commercial_status: CommercialStatus::NonCommercial,
            license_spdx: "NON_COMMERCIAL".to_owned(),
            ai_role,
            generation_method: "ai_generative".to_owned(),
            has_embedded_ai_audio: origin_kind == OriginKind::AiVideo,
            needs_endcard_trim_ms: 0,
            watermark_status: WatermarkStatus::VisibleBurned,
            source_url: source_url.trim().to_owned(),
            notes: blocked.reason,
            ..MediaProvenanceV1::default()
        }),
        HostClassification::Whitelisted(spec) => {
            let denied = spec.is_model_denied(&model);
            let commercial_status = if denied {
                CommercialStatus::NonCommercial
            } else {
                spec.commercial_status
            };
            let notes = if denied {
                format!(
                    "Modèle '{}' interdit en monétisation internationale sur {} ({}).",
                    model, spec.id, spec.license_note
                )
            } else {
                spec.license_note.clone()
            };
            Some(MediaProvenanceV1 {
                schema_version: 1,
                provider_id: spec.id,
                model_id: if model.is_empty() {
                    spec.allowed_models.first().cloned().unwrap_or_default()
                } else {
                    model
                },
                origin_kind,
                commercial_status,
                license_spdx: if denied {
                    "NON_COMMERCIAL".to_owned()
                } else {
                    "COMMERCIAL_VERIFIED".to_owned()
                },
                ai_role,
                generation_method: "ai_generative".to_owned(),
                has_embedded_ai_audio: origin_kind == OriginKind::AiVideo
                    && spec.has_embedded_ai_audio,
                needs_endcard_trim_ms: if origin_kind == OriginKind::AiVideo {
                    spec.default_trim_tail_ms
                } else {
                    0
                },
                watermark_status: spec.watermark_status,
                source_url: source_url.trim().to_owned(),
                notes,
                ..MediaProvenanceV1::default()
            })
        }
        HostClassification::Unknown => None,
    }
}

/// Vérifie si un chemin ou nom de fichier contient un marqueur connu de fournisseur liste noire.
pub fn detect_blacklisted_provider_hint(registry: &AiVideoRegistry, text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for blocked in &registry.blacklisted_providers {
        if lower.contains(&blocked.id)
            || blocked
                .hosts
                .iter()
                .any(|h| lower.contains(&h.to_ascii_lowercase()))
        {
            return Some(blocked.id.clone());
        }
    }
    if lower.contains("minimax_h3") || lower.contains("minimax-h3") {
        return Some("minimax_h3_restricted".to_owned());
    }
    None
}
