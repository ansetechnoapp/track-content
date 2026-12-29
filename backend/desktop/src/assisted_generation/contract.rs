//! Contrats SSOT et garde-fous de la File Multi-Projets « Prompts & Génération Assistée » (Lot C).
//!
//! Règles non négociables :
//! 1. `NO_RESEARCH_DELEGATION` : un agent ne peut JAMAIS déposer une tâche de recherche web,
//!    de fact-check, d'archives publiques ou de B-roll stock dans la file humaine.
//! 2. `NON_COMMERCIAL_PROVIDER_BLOCKED` : les domaines blacklistés (Movoa, Dreamina, PixVerse,
//!    Pavo, Vidou...) et modèles interdits (`minimax-h3`, `hailuo`) sont bloqués dès l'enfilement.

use crate::editing_studio::ai_video_pool::{
    HostClassification, classify_url_provider, load_builtin_registry,
};
use serde::{Deserialize, Serialize};
use url::Url;

pub const ASSISTED_SCHEMA_VERSION: u32 = 1;
pub const ASSISTED_INBOX_FOLDER: &str = "_assisted_inbox";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistedJobKind {
    AiVideoClip,
    AiImageEscalated,
    AiVideoUpscale,
    AudioOrVoiceExternal,
}

impl AssistedJobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AiVideoClip => "ai_video_clip",
            Self::AiImageEscalated => "ai_image_escalated",
            Self::AiVideoUpscale => "ai_video_upscale",
            Self::AudioOrVoiceExternal => "audio_or_voice_external",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ai_video_clip" | "ai_video" | "video" => Some(Self::AiVideoClip),
            "ai_image_escalated" | "ai_image" | "flow_image" | "image" => {
                Some(Self::AiImageEscalated)
            }
            "ai_video_upscale" | "upscale" => Some(Self::AiVideoUpscale),
            "audio_or_voice_external" | "audio" | "voice" => Some(Self::AudioOrVoiceExternal),
            _ => None,
        }
    }

    pub fn media_subfolder(self) -> &'static str {
        match self {
            Self::AiVideoClip | Self::AiVideoUpscale => "02_generations/ai_videos",
            Self::AiImageEscalated => "02_generations/flow_images",
            Self::AudioOrVoiceExternal => "02_generations/audio_external",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistedJobState {
    Queued,
    Armed,
    Completed,
    Cancelled,
}

impl AssistedJobState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Armed => "armed",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "queued" => Some(Self::Queued),
            "armed" => Some(Self::Armed),
            "completed" | "done" => Some(Self::Completed),
            "cancelled" | "canceled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedJobCreateRequest {
    pub project_id: String,
    #[serde(default)]
    pub project_title: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub passage_id: Option<String>,
    pub kind: AssistedJobKind,
    pub provider_id: String,
    #[serde(default)]
    pub target_url: Option<String>,
    #[serde(default)]
    pub model_hint: Option<String>,
    #[serde(default = "default_aspect")]
    pub aspect_ratio: String,
    #[serde(default = "default_dispatch_strategy")]
    pub dispatch_strategy: String,
    pub prompt_text: String,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    #[serde(default)]
    pub anchor_image_path: Option<String>,
    #[serde(default)]
    pub expected_resolution: Option<String>,
    #[serde(default)]
    pub needs_upscale: bool,
    #[serde(default)]
    pub recommended_upscaler: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

fn default_aspect() -> String {
    "16:9".to_owned()
}

fn default_dispatch_strategy() -> String {
    "on_demand".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedPromptJob {
    pub job_id: String,
    pub project_id: String,
    pub project_title: String,
    pub folder_id: String,
    pub channel_id: String,
    pub passage_id: Option<String>,
    pub kind: AssistedJobKind,
    pub provider_id: String,
    pub provider_label: String,
    pub target_url: String,
    pub allowed_hosts: Vec<String>,
    pub model_hint: Option<String>,
    pub aspect_ratio: String,
    pub dispatch_strategy: String,
    pub prompt_text: String,
    pub negative_prompt: Option<String>,
    pub anchor_image_path: Option<String>,
    pub expected_resolution: Option<String>,
    pub needs_upscale: bool,
    pub recommended_upscaler: Option<String>,
    pub needs_endcard_trim_ms: u32,
    pub state: AssistedJobState,
    pub armed_page_id: Option<i32>,
    pub armed_at_ms: Option<i64>,
    pub delivered_path: Option<String>,
    pub delivered_sha256: Option<String>,
    pub delivery_origin: Option<String>,
    pub notes: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedBatchCopyResult {
    pub provider_id: String,
    pub provider_label: String,
    pub target_url: String,
    pub job_ids: Vec<String>,
    pub count: usize,
    pub copy_text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedDeliveryReport {
    pub job: AssistedPromptJob,
    pub destination_path: String,
    pub sha256: String,
    pub origin: String,
    pub provenance_sealed: bool,
    pub quota_recorded: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedQueueSummary {
    pub queued_count: usize,
    pub armed_count: usize,
    pub pending_count: usize,
    pub completed_count: usize,
    pub armed_job_id: Option<String>,
    pub armed_project_title: Option<String>,
    pub armed_provider_label: Option<String>,
}

const RESEARCH_FORBIDDEN_PROVIDERS: &[&str] = &[
    "pexels",
    "pixabay",
    "mixkit",
    "coverr",
    "wikimedia",
    "wikipedia",
    "internet-archive",
    "internet_archive",
    "archive",
    "nasa",
    "met-museum",
    "art-institute-chicago",
    "loc",
    "openverse",
    "iconify",
    "duckduckgo",
    "bing",
    "google_search",
    "web_research",
    "cloudflare_flux",
    "cf_flux",
];

const RESEARCH_FORBIDDEN_HOSTS: &[&str] = &[
    "pexels.com",
    "pixabay.com",
    "mixkit.co",
    "coverr.co",
    "wikimedia.org",
    "wikipedia.org",
    "archive.org",
    "nasa.gov",
    "openverse.org",
    "metmuseum.org",
    "artic.edu",
    "loc.gov",
    "iconify.design",
    "duckduckgo.com",
    "google.com",
];

const RESEARCH_FORBIDDEN_PHRASES: &[&str] = &[
    "cherche sur pexels",
    "chercher sur pexels",
    "cherche sur pixabay",
    "cherche sur wikimedia",
    "cherche sur google",
    "trouve des images libres",
    "trouver des b-roll stock",
    "trouver des archives",
    "fact-check",
    "vérifie l'article",
    "verifie l'article",
    "search stock video",
    "find free stock",
];

#[derive(Clone, Debug)]
pub struct ResolvedProviderTarget {
    pub provider_id: String,
    pub provider_label: String,
    pub target_url: String,
    pub allowed_hosts: Vec<String>,
    pub needs_endcard_trim_ms: u32,
    pub default_resolution: Option<String>,
}

pub fn normalize_host(raw_url: &str) -> Option<String> {
    let parsed = Url::parse(raw_url.trim()).ok()?;
    let host = parsed.host_str()?.trim().to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

pub fn host_matches_allowed(url_str: &str, allowed_hosts: &[String]) -> bool {
    let Some(host) = normalize_host(url_str) else {
        return false;
    };
    allowed_hosts.iter().any(|allowed| {
        let clean = allowed.trim().to_ascii_lowercase();
        host == clean || host.ends_with(&format!(".{clean}"))
    })
}

/// Valide la frontière stricte :
/// - `NO_RESEARCH_DELEGATION` : aucune recherche stock/web/archive/API 0 € ne peut être confiée à l'humain.
/// - `NON_COMMERCIAL_PROVIDER_BLOCKED` : aucun domaine blacklisté ni modèle interdit (`minimax-h3`, `hailuo`).
pub fn validate_and_resolve_request(
    req: &AssistedJobCreateRequest,
) -> Result<ResolvedProviderTarget, String> {
    if req.project_id.trim().is_empty() {
        return Err("INVALID_REQUEST: `projectId` est obligatoire.".to_owned());
    }
    let prompt_clean = req.prompt_text.trim();
    if prompt_clean.is_empty() {
        return Err("INVALID_REQUEST: `promptText` est obligatoire.".to_owned());
    }
    if prompt_clean.chars().count() > 4_000 {
        return Err("INVALID_REQUEST: `promptText` dépasse 4 000 caractères.".to_owned());
    }

    let pid = req.provider_id.trim().to_ascii_lowercase();
    if RESEARCH_FORBIDDEN_PROVIDERS.contains(&pid.as_str()) {
        return Err(format!(
            "NO_RESEARCH_DELEGATION: le fournisseur '{pid}' relève du sourcing autonome de l'agent (video:scene-media / media-archive-search / frame-studio) et ne doit JAMAIS être délégué à l'humain."
        ));
    }

    if let Some(ref raw_url) = req.target_url
        && let Some(host) = normalize_host(raw_url)
        && RESEARCH_FORBIDDEN_HOSTS
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
    {
        return Err(format!(
            "NO_RESEARCH_DELEGATION: l'hôte '{host}' est une source de recherche/stock autonome ; l'agent doit l'exécuter seul."
        ));
    }

    let prompt_low = prompt_clean.to_ascii_lowercase();
    if let Some(phrase) = RESEARCH_FORBIDDEN_PHRASES
        .iter()
        .find(|p| prompt_low.contains(**p))
    {
        return Err(format!(
            "NO_RESEARCH_DELEGATION: demande de recherche détectée ('{phrase}'). La File Prompts Assistés accepte uniquement des générations IA externes ou upscales."
        ));
    }

    let registry = load_builtin_registry()?;

    // Vérifier d'abord toute URL explicite contre la liste noire commerciale.
    if let Some(ref raw_url) = req.target_url
        && !raw_url.trim().is_empty()
        && let HostClassification::Blacklisted(bad) = classify_url_provider(&registry, raw_url)
    {
        return Err(format!(
            "NON_COMMERCIAL_PROVIDER_BLOCKED: '{}' est interdit en monétisation ({}).",
            bad.id, bad.reason
        ));
    }

    // Vérifier si `provider_id` lui-même est dans la liste noire.
    if let Some(bad) = registry.blacklisted_providers.iter().find(|b| b.id == pid) {
        return Err(format!(
            "NON_COMMERCIAL_PROVIDER_BLOCKED: '{}' est interdit en monétisation ({}).",
            bad.id, bad.reason
        ));
    }

    // Résolution dans le registre officiel `ai-video-providers.v1.json`.
    if let Some(spec) = registry.providers.iter().find(|p| p.id == pid) {
        if let Some(ref model) = req.model_hint
            && spec.is_model_denied(model)
        {
            return Err(format!(
                "DENIED_MODEL_BLOCKED: le modèle '{model}' est interdit en monétisation sur '{}'.",
                spec.id
            ));
        }
        let target_url = req
            .target_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&spec.url)
            .to_owned();
        return Ok(ResolvedProviderTarget {
            provider_id: spec.id.clone(),
            provider_label: spec.label.clone(),
            target_url,
            allowed_hosts: spec.hosts.clone(),
            needs_endcard_trim_ms: spec.default_trim_tail_ms,
            default_resolution: Some(spec.max_resolution.clone()),
        });
    }

    // Cas particuliers autorisés : Google Flow Images (`google_flow_image`) ou Voix/Audio externe.
    if pid == "google_flow_image" || pid == "flow_image" {
        return Ok(ResolvedProviderTarget {
            provider_id: "google_flow".to_owned(),
            provider_label: "Google Flow (Images)".to_owned(),
            target_url: req
                .target_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("https://labs.google/fx/tools/flow")
                .to_owned(),
            allowed_hosts: vec!["labs.google".to_owned(), "flow.google.com".to_owned()],
            needs_endcard_trim_ms: 0,
            default_resolution: Some("1080p".to_owned()),
        });
    }

    if req.kind == AssistedJobKind::AudioOrVoiceExternal {
        let target_url = req
            .target_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("https://aistudio.google.com/")
            .to_owned();
        let allowed_hosts = normalize_host(&target_url).into_iter().collect();
        return Ok(ResolvedProviderTarget {
            provider_id: if pid.is_empty() {
                "external_audio".to_owned()
            } else {
                pid
            },
            provider_label: "Audio / Voix externe".to_owned(),
            target_url,
            allowed_hosts,
            needs_endcard_trim_ms: 0,
            default_resolution: None,
        });
    }

    Err(format!(
        "NON_COMMERCIAL_OR_UNKNOWN_PROVIDER: '{pid}' n'appartient pas aux fournisseurs commerciaux vérifiés (google_flow, loremotion, hf_zerogpu, adobe_firefly, vheer, taaft, zsky, upsampler, colab_gpu_notebook)."
    ))
}
