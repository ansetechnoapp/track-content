//! Cascade STT Cloud 0 € : Gemini Transcribe 1, Groq, Cloudflare, puis Whisper local.
//!
//! Ce module choisit l'ordre des moteurs et enchaîne les replis. Il ne connaît ni la timeline ni
//! Whisper local : `auto_captions` reste propriétaire de l'enregistrement et du dernier repli.

pub mod chunker;
pub mod keyring;
pub mod providers;
pub mod quota;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use self::chunker::PreparedAudio;
use self::keyring::{CloudProviderProbe, CloudSttCredentials};
use self::quota::CloudSttQuotaStore;
use super::auto_captions::CaptionSegment;

const MAX_VOCABULARY_TERMS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SttEnginePreference {
    #[default]
    Auto,
    Gemini,
    Groq,
    Cloudflare,
    Local,
}

impl SttEnginePreference {
    /// Une valeur absente vaut `auto`. Une valeur inconnue est refusée : un repli muet pourrait
    /// envoyer la voix à un moteur que l'utilisateur n'a pas choisi.
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|value| !value.is_empty()) {
            None | Some("auto") => Ok(Self::Auto),
            Some("gemini") => Ok(Self::Gemini),
            Some("groq") => Ok(Self::Groq),
            Some("cloudflare") => Ok(Self::Cloudflare),
            Some("local") => Ok(Self::Local),
            Some(other) => Err(format!(
                "Moteur STT inconnu : {other} (attendu : auto, gemini, groq, cloudflare ou local)."
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SttPrivacyMode {
    #[default]
    Standard,
    PrivateZdr,
}

impl SttPrivacyMode {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|value| !value.is_empty()) {
            None | Some("standard") => Ok(Self::Standard),
            Some("private_zdr") => Ok(Self::PrivateZdr),
            Some(other) => Err(format!(
                "Mode de confidentialité inconnu : {other} (attendu : standard ou private_zdr)."
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::PrivateZdr => "private_zdr",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudSttProviderKind {
    GeminiTranscribe1,
    GroqWhisperTurbo,
    CloudflareWhisperTurbo,
}

impl CloudSttProviderKind {
    pub const ALL: [Self; 3] = [
        Self::GeminiTranscribe1,
        Self::GroqWhisperTurbo,
        Self::CloudflareWhisperTurbo,
    ];

    pub fn engine_id(self) -> &'static str {
        match self {
            Self::GeminiTranscribe1 => "gemini",
            Self::GroqWhisperTurbo => "groq",
            Self::CloudflareWhisperTurbo => "cloudflare",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GeminiTranscribe1 => "Gemini Transcribe 1",
            Self::GroqWhisperTurbo => "Groq Whisper Turbo",
            Self::CloudflareWhisperTurbo => "Cloudflare Workers AI",
        }
    }

    pub fn free_model(self) -> &'static str {
        match self {
            Self::GeminiTranscribe1 => quota::FREE_GEMINI_STT_MODEL,
            Self::GroqWhisperTurbo => quota::FREE_GROQ_STT_MODEL,
            Self::CloudflareWhisperTurbo => quota::FREE_CLOUDFLARE_STT_MODEL,
        }
    }

    /// Le Free Tier Gemini peut réutiliser les données envoyées : il est exclu du mode privé.
    pub fn zdr_compatible(self) -> bool {
        self != Self::GeminiTranscribe1
    }

    fn max_chunk_ms(self) -> i64 {
        match self {
            Self::CloudflareWhisperTurbo => chunker::CLOUDFLARE_CHUNK_MS,
            _ => chunker::LONG_CHUNK_MS,
        }
    }
}

impl CloudSttCredentials {
    pub fn provider(&self) -> CloudSttProviderKind {
        match self {
            Self::Gemini { .. } => CloudSttProviderKind::GeminiTranscribe1,
            Self::Groq { .. } => CloudSttProviderKind::GroqWhisperTurbo,
            Self::Cloudflare { .. } => CloudSttProviderKind::CloudflareWhisperTurbo,
        }
    }
}

/// Mot horodaté, relatif au début de sa tranche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudSttWord {
    pub text: String,
    pub start_us: i64,
    pub end_us: i64,
    pub speaker: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CloudSttTranscript {
    pub provider: CloudSttProviderKind,
    pub segments: Vec<CaptionSegment>,
    /// Journal court des tentatives, y compris celle qui a réussi.
    pub fallback_trace: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CloudSttOptions {
    pub engine: SttEnginePreference,
    pub privacy: SttPrivacyMode,
    pub language: String,
    pub max_chars: usize,
    pub diarize: bool,
    pub vocabulary: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudSttErrorKind {
    BillingRequired,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudSttError {
    pub kind: CloudSttErrorKind,
    pub message: String,
}

impl CloudSttError {
    pub fn new(kind: CloudSttErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    fn unavailable(message: impl Into<String>) -> Self {
        Self::new(CloudSttErrorKind::Unavailable, message)
    }
}

/// Échec de toute la cascade : message complet et journal pour le repli local.
#[derive(Debug, Clone)]
pub struct CloudSttFailure {
    pub message: String,
    pub fallback_trace: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSttProbeSummary {
    pub cloud_ready: bool,
    pub cloud_providers: Vec<CloudProviderProbe>,
    pub utc_day: String,
}

/// Refuse la seule combinaison contradictoire : Gemini gratuit en mode privé.
pub fn validate_engine_privacy(
    pref: SttEnginePreference,
    privacy: SttPrivacyMode,
) -> Result<(), String> {
    if pref == SttEnginePreference::Gemini && privacy == SttPrivacyMode::PrivateZdr {
        return Err("Mode Privé (ZDR) incompatible avec Gemini Free Tier : utilisez Auto, Groq, Cloudflare ou Local.".to_owned());
    }
    Ok(())
}

/// Ordre des moteurs cloud. Whisper local n'y figure pas : c'est le repli de l'appelant.
pub fn resolve_cascade_order(
    pref: SttEnginePreference,
    privacy: SttPrivacyMode,
) -> Vec<CloudSttProviderKind> {
    CloudSttProviderKind::ALL
        .into_iter()
        .filter(|kind| match pref {
            SttEnginePreference::Auto => true,
            SttEnginePreference::Gemini => *kind == CloudSttProviderKind::GeminiTranscribe1,
            SttEnginePreference::Groq => *kind == CloudSttProviderKind::GroqWhisperTurbo,
            SttEnginePreference::Cloudflare => {
                *kind == CloudSttProviderKind::CloudflareWhisperTurbo
            }
            SttEnginePreference::Local => false,
        })
        .filter(|kind| privacy == SttPrivacyMode::Standard || kind.zdr_compatible())
        .collect()
}

/// Essaie chaque moteur une seule fois, dans l'ordre. `attempt` porte les effets de bord.
pub fn run_cascade(
    pref: SttEnginePreference,
    order: &[CloudSttProviderKind],
    mut attempt: impl FnMut(CloudSttProviderKind) -> Result<Vec<CaptionSegment>, CloudSttError>,
) -> Result<CloudSttTranscript, CloudSttFailure> {
    let mut trace = Vec::with_capacity(order.len());
    let mut last_error = None;
    for &provider in order {
        match attempt(provider) {
            Ok(segments) => {
                trace.push(format!("{} : réussi", provider.engine_id()));
                return Ok(CloudSttTranscript {
                    provider,
                    segments,
                    fallback_trace: trace,
                });
            }
            Err(error) => {
                trace.push(format!("{} : {}", provider.engine_id(), error.message));
                last_error = Some((provider, error));
            }
        }
    }
    let message = match last_error {
        Some((_, error))
            if pref != SttEnginePreference::Auto
                && error.kind == CloudSttErrorKind::BillingRequired =>
        {
            error.message
        }
        Some((provider, error)) if pref != SttEnginePreference::Auto => format!(
            "{} indisponible : {}. Aucune bascule automatique, car ce moteur est imposé ; choisissez Auto pour l'activer.",
            provider.label(),
            error.message
        ),
        _ => format!("Aucun moteur cloud gratuit disponible ({}).", trace.join(" ; ")),
    };
    Err(CloudSttFailure {
        message,
        fallback_trace: trace,
    })
}

struct CascadeSession<'a> {
    source: &'a Path,
    options: &'a CloudSttOptions,
    quota: CloudSttQuotaStore,
    /// Un seul pré-encodage par cascade, échec compris.
    audio: Option<Result<PreparedAudio, String>>,
}

impl CascadeSession<'_> {
    fn attempt(
        &mut self,
        provider: CloudSttProviderKind,
    ) -> Result<Vec<CaptionSegment>, CloudSttError> {
        let credentials = keyring::resolve_credentials(provider)
            .ok_or_else(|| CloudSttError::unavailable("clé non configurée"))?;
        // Premier contrôle sans durée : inutile d'encoder pour un moteur déjà en pause.
        self.quota
            .check_available(provider, 1, 0.0, quota::now_epoch_sec())
            .map_err(CloudSttError::unavailable)?;

        let source = self.source;
        let audio = self
            .audio
            .get_or_insert_with(|| PreparedAudio::encode(source))
            .as_ref()
            .map_err(|error| CloudSttError::unavailable(format!("pré-encodage : {error}")))?;
        let chunks = audio
            .plan(provider.max_chunk_ms())
            .map_err(CloudSttError::unavailable)?;
        let billed =
            |ms: i64| quota::billed_seconds(provider, ms as f64 / 1_000.0);
        self.quota
            .check_available(
                provider,
                u32::try_from(chunks.len()).unwrap_or(u32::MAX),
                chunks.iter().map(|chunk| billed(chunk.duration_ms())).sum(),
                quota::now_epoch_sec(),
            )
            .map_err(CloudSttError::unavailable)?;

        let mut parts = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            let seconds = billed(chunk.duration_ms());
            // La réponse précédente a pu poser une pause.
            self.quota
                .check_available(provider, 1, seconds, quota::now_epoch_sec())
                .map_err(CloudSttError::unavailable)?;
            let bytes = audio
                .chunk_bytes(chunk)
                .map_err(CloudSttError::unavailable)?;
            let call = providers::transcribe_chunk(
                &credentials,
                &providers::ChunkRequest {
                    audio: &bytes,
                    file_name: audio.codec.file_name(),
                    mime_type: audio.codec.mime_type(),
                    duration_ms: chunk.duration_ms(),
                    language: &self.options.language,
                    max_chars: self.options.max_chars,
                    diarize: self.options.diarize,
                    vocabulary: &self.options.vocabulary,
                },
            );
            if let Some(rate) = call.rate {
                let transcribed = (200..300).contains(&rate.http_status);
                let counted = if transcribed { seconds } else { 0.0 };
                // Une transcription obtenue n'est pas jetée si le compteur ne s'écrit pas :
                // `record_response` garde alors le décompte en mémoire.
                let _ = self.quota.record_response(
                    provider,
                    counted,
                    &rate,
                    quota::now_epoch_sec(),
                );
            }
            parts.push((chunk.start_ms * 1_000, call.result?));
        }
        Ok(chunker::merge_chunk_segments(&parts))
    }
}

/// Transcrit un fichier avec les moteurs cloud autorisés.
pub fn transcribe_with_cascade(
    source: &Path,
    options: &CloudSttOptions,
) -> Result<CloudSttTranscript, CloudSttFailure> {
    let failure = |message: String| CloudSttFailure {
        fallback_trace: vec![message.clone()],
        message,
    };
    validate_engine_privacy(options.engine, options.privacy).map_err(failure)?;
    let mut session = CascadeSession {
        source,
        options,
        quota: CloudSttQuotaStore::load().map_err(failure)?,
        audio: None,
    };
    let order = resolve_cascade_order(options.engine, options.privacy);
    let mut outcome = run_cascade(options.engine, &order, |provider| session.attempt(provider))?;
    if options.diarize && outcome.provider != CloudSttProviderKind::GeminiTranscribe1 {
        outcome.fallback_trace.push(format!(
            "diarisation ignorée : {} ne la propose pas",
            outcome.provider.engine_id()
        ));
    }
    Ok(outcome)
}

/// Statut masqué des trois fournisseurs. Lecture seule, sans réseau.
pub fn probe_cloud_stt() -> CloudSttProbeSummary {
    let now = quota::now_epoch_sec();
    let quota_store = CloudSttQuotaStore::load().ok();
    let cloud_providers = keyring::probe_providers(quota_store.as_ref(), now);
    CloudSttProbeSummary {
        cloud_ready: cloud_providers.iter().any(|provider| provider.configured),
        cloud_providers,
        utc_day: quota::utc_day(now),
    }
}

/// Premier moteur utilisable dans l'ordre Auto standard.
pub fn recommend_engine(providers: &[CloudProviderProbe], local_ready: bool) -> String {
    providers
        .iter()
        .find(|provider| provider.configured && !provider.in_cooldown)
        .map(|provider| provider.id.clone())
        .unwrap_or_else(|| if local_ready { "local" } else { "none" }.to_owned())
}

#[derive(Default)]
pub struct CloudSttConfigRequest {
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub account_id: Option<String>,
    pub delete: bool,
}

/// Lit, enregistre ou supprime les clés Groq et Cloudflare. La réponse ne contient que des
/// valeurs masquées.
pub fn apply_cloud_config(request: &CloudSttConfigRequest) -> Result<Value, String> {
    let api_key = request.api_key.as_deref();
    let account_id = request.account_id.as_deref();
    let saves = api_key.is_some() || account_id.is_some();
    if request.delete && saves {
        return Err("Choisissez soit l'enregistrement, soit la suppression.".to_owned());
    }
    let action = match (request.provider.as_deref(), request.delete, saves) {
        (_, false, false) => "status",
        (Some("groq"), true, _) => {
            keyring::delete_groq_api_key()?;
            "deleted"
        }
        (Some("cloudflare"), true, _) => {
            keyring::delete_cloudflare_credentials()?;
            "deleted"
        }
        (Some("groq"), ..) => {
            let key = api_key.ok_or("Groq attend une clé API (apiKey).")?;
            keyring::save_groq_api_key(key)?;
            "saved"
        }
        (Some("cloudflare"), ..) => {
            keyring::save_cloudflare_credentials(account_id, api_key)?;
            "saved"
        }
        (Some("gemini"), ..) => {
            return Err("La clé Gemini se gère dans Voice Studio (editing-studio voice api-key-save).".to_owned());
        }
        _ => return Err("Fournisseur requis : groq ou cloudflare.".to_owned()),
    };
    let summary = probe_cloud_stt();
    Ok(json!({
        "ok": true,
        "action": action,
        "cloudReady": summary.cloud_ready,
        "cloudProviders": summary.cloud_providers,
        "utcDay": summary.utc_day,
    }))
}

/// Noms propres et sigles d'un texte éditorial (`SaaS`, `n8n`, `Zapier`), 100 au plus.
pub fn extract_vocabulary_terms(texts: &[&str]) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for text in texts {
        let mut sentence_start = true;
        for token in text.split_whitespace() {
            let word = token.trim_matches(|c: char| !c.is_alphanumeric());
            let starts_sentence = sentence_start;
            sentence_start = token.ends_with(['.', '!', '?', ':', '…']);
            if !(2..=50).contains(&word.chars().count()) || word.contains(['\'', '’']) {
                continue;
            }
            let has_letter = word.chars().any(char::is_alphabetic);
            let distinctive = word.chars().skip(1).any(char::is_uppercase)
                || (has_letter && word.chars().any(|c| c.is_ascii_digit()));
            let capitalized = word.chars().next().is_some_and(char::is_uppercase);
            if (distinctive || (capitalized && !starts_sentence))
                && !terms
                    .iter()
                    .any(|known| known.to_lowercase() == word.to_lowercase())
            {
                terms.push(word.to_owned());
                if terms.len() == MAX_VOCABULARY_TERMS {
                    return terms;
                }
            }
        }
    }
    terms
}

/// Vocabulaire tiré de l'ADN de la chaîne du projet. Liste vide si la chaîne est inconnue.
pub fn project_vocabulary(project_id: &str) -> Vec<String> {
    let Some(summary) = crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
    else {
        return Vec::new();
    };
    let Some(binding) = summary.project_channel_map.get(project_id) else {
        return Vec::new();
    };
    summary
        .channels
        .iter()
        .find(|channel| channel.channel_id == binding.channel_id)
        .map(|channel| {
            extract_vocabulary_terms(&[
                &channel.dna.editorial_promise,
                &channel.dna.target_audience,
                &channel.dna.reference_notes,
                &channel.description,
            ])
        })
        .unwrap_or_default()
}
