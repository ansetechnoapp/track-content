//! Voice Studio Natif 0 € (Google Gemini 3.8 TTS Free Tier + Edge TTS local).
//!
//! Politique stricte 0 EUR :
//! - Gemini 3.8 (`gemini-3.8-flash-tts`, `gemini-3.8-flash-lite-tts`) via AI Studio Free Tier
//! - Edge TTS local gratuit illimité (`tts_catalog.rs`)
//! - Aucun endpoint payant (`texttospeech.googleapis.com` interdit, clonage `replicated` différé en V2)

pub mod edge_runner;
pub mod gemini_client;
pub mod governance_sync;
pub mod keyring_store;
pub mod oralizer;
pub mod pipeline;
pub mod queue;
pub mod retention;
pub mod store;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

pub const GEMINI_MODEL_FLASH: &str = "gemini-3.8-flash-tts";
pub const GEMINI_MODEL_FLASH_LITE: &str = "gemini-3.8-flash-lite-tts";
pub const DEFAULT_CHUNK_TARGET_CHARS: usize = 1_800;
pub const MIN_CHUNK_TARGET_CHARS: usize = 400;
pub const MAX_CHUNK_TARGET_CHARS: usize = 3_200;
pub const DEFAULT_PACING_MS: u64 = 4_500;

/// Plafonds de calibration adaptative (Lot V2).
pub const SAFE_NARRATION_MAX_CHUNK_CHARS: usize = 2_600;
pub const DUO_CHUNK_TARGET_CHARS: usize = 1_200;
pub const DUO_MAX_CHUNK_CHARS: usize = 1_800;
pub const AUDITION_RECOMMENDED_MAX_CHARS: usize = 600;
pub const GEMINI_FREE_BATCH_PACING_MS: u64 = 4_000;
pub const MIN_BATCH_PACING_MS: u64 = 2_000;
pub const MAX_BATCH_PACING_MS: u64 = 10_000;
pub const EDGE_BATCH_PACING_MS: u64 = 350;
pub const EDGE_MAX_CONCURRENCY: usize = 2;
pub const MAX_VOICES_PER_BATCH: usize = 10;
pub const GEMINI_RECOMMENDED_AUDITION_VOICES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMasteringProfile {
    DocumentaryWarm,
    PodcastClose,
    CleanBroadcast,
    Raw,
}

impl VoiceMasteringProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DocumentaryWarm => "documentary_warm",
            Self::PodcastClose => "podcast_close",
            Self::CleanBroadcast => "clean_broadcast",
            Self::Raw => "raw",
        }
    }
}

impl Default for VoiceMasteringProfile {
    fn default() -> Self {
        Self::DocumentaryWarm
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoiceErrorKind {
    InvalidInput,
    MissingApiKey,
    KeyringError,
    StoreError,
    RateLimited { retry_after_ms: u64 },
    BillingRequiredBlocked,
    FeatureDeferredTier1,
    EdgeUnavailable,
    ForbiddenVoice,
    NetworkError,
    FfmpegError,
    NotFound,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct VoiceError {
    pub code: &'static str,
    pub message: String,
    pub kind: VoiceErrorKind,
}

impl VoiceError {
    pub fn new(code: &'static str, message: impl Into<String>, kind: VoiceErrorKind) -> Self {
        Self {
            code,
            message: message.into(),
            kind,
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message, VoiceErrorKind::InvalidInput)
    }

    pub fn missing_key() -> Self {
        Self::new(
            "missing_gemini_api_key",
            "Aucune clé API Google AI Studio configurée. Ouvre Studio Voix → Clé AI Studio (0 €) pour en enregistrer une.",
            VoiceErrorKind::MissingApiKey,
        )
    }

    pub fn rate_limited(retry_after_ms: u64, message: impl Into<String>) -> Self {
        Self::new(
            "gemini_rate_limited",
            message,
            VoiceErrorKind::RateLimited { retry_after_ms },
        )
    }

    pub fn billing_blocked(message: impl Into<String>) -> Self {
        Self::new(
            "billing_required_blocked",
            message,
            VoiceErrorKind::BillingRequiredBlocked,
        )
    }

    pub fn cancelled() -> Self {
        Self::new(
            "voice_generation_cancelled",
            "Génération annulée par l'utilisateur.",
            VoiceErrorKind::Cancelled,
        )
    }

    pub fn deferred_tier1() -> Self {
        Self::new(
            "FEATURE_DEFERRED_TIER1",
            "Le clonage vocal requiert un compte API Gemini Tier 1 Payant (prévu en Lot V3). Utilise Voice Design / Remix gratuitement en V1/V2.",
            VoiceErrorKind::FeatureDeferredTier1,
        )
    }
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

pub type VoiceResult<T> = Result<T, VoiceError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceProvider {
    Gemini,
    EdgeTts,
}

impl VoiceProvider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gemini => "gemini",
            Self::EdgeTts => "edge_tts",
        }
    }

    pub fn parse(raw: &str) -> VoiceResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gemini" | "google_gemini" => Ok(Self::Gemini),
            "edge" | "edge_tts" | "edge-tts" => Ok(Self::EdgeTts),
            other => Err(VoiceError::invalid(format!(
                "Fournisseur vocal inconnu : {other}. Attendu : gemini ou edge_tts."
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceMode {
    Solo,
    Duo,
}

impl Default for VoiceMode {
    fn default() -> Self {
        Self::Solo
    }
}

/// Construit le libellé affiché dans le chutier et le panneau Jobs :
/// en mode Solo, le nom de la voix ; en mode Duo, `Locuteur1 / Locuteur2`.
pub fn format_voice_display_label(
    mode: VoiceMode,
    voice_id: &str,
    secondary_voice_id: Option<&str>,
) -> String {
    let primary = voice_id.trim();
    match mode {
        VoiceMode::Solo => primary.to_owned(),
        VoiceMode::Duo => {
            let secondary = secondary_voice_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Charon");
            format!("{primary} / {secondary}")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenerationPurpose {
    Audition,
    FullNarration,
    Segment,
}

impl Default for GenerationPurpose {
    fn default() -> Self {
        Self::Audition
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioVoicePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub gender: &'static str,
    pub tone: &'static str,
    pub recommended_for: &'static str,
    pub default_tag: &'static str,
}

pub const GEMINI_STUDIO_VOICES: &[StudioVoicePreset] = &[
    StudioVoicePreset { id: "Kore", name: "Kore", gender: "F", tone: "Chaleureuse, posée, documentaire", recommended_for: "Narration FR claire & posée", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Leda", name: "Leda", gender: "F", tone: "Douce, intime, narrative", recommended_for: "Récits sensibles & portraits", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Zephyr", name: "Zephyr", gender: "F", tone: "Lumineuse, fluide, moderne", recommended_for: "Explainers & tech", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Aoede", name: "Aoede", gender: "F", tone: "Expressive, mélodique", recommended_for: "Storytelling & culture", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Achernar", name: "Achernar", gender: "F", tone: "Claire, articulée, journalistique", recommended_for: "Enquêtes & analyses", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Callirrhoe", name: "Callirrhoe", gender: "F", tone: "Calme, fluide, posée", recommended_for: "Documentaires longs", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Despina", name: "Despina", gender: "F", tone: "Vive, engageante", recommended_for: "Hooks & intros", default_tag: "Energetic hook" },
    StudioVoicePreset { id: "Erinome", name: "Erinome", gender: "F", tone: "Grave, sérieuse, sobre", recommended_for: "Investigation & géopolitique", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Laomedeia", name: "Laomedeia", gender: "F", tone: "Chaude, rassurante", recommended_for: "Vulgarisation", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Pulcherrima", name: "Pulcherrima", gender: "F", tone: "Élégante, théâtrale", recommended_for: "Histoire & essais", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Schedar", name: "Schedar", gender: "F", tone: "Directe, précise", recommended_for: "Synthèses & chiffres", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Sulafat", name: "Sulafat", gender: "F", tone: "Veloutée, mystérieuse", recommended_for: "Suspense & tension", default_tag: "Tense whisper" },
    StudioVoicePreset { id: "Vindemiatrix", name: "Vindemiatrix", gender: "F", tone: "Mature, autoritaire", recommended_for: "Éditoriaux", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Puck", name: "Puck", gender: "M", tone: "Dynamique, malicieux, proche", recommended_for: "YouTube storytelling & hooks", default_tag: "Energetic hook" },
    StudioVoicePreset { id: "Charon", name: "Charon", gender: "M", tone: "Profond, posé, cinématique", recommended_for: "Documentaires & enquêtes", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Fenrir", name: "Fenrir", gender: "M", tone: "Intense, grave, dramatique", recommended_for: "True crime & tension", default_tag: "Tense whisper" },
    StudioVoicePreset { id: "Algieba", name: "Algieba", gender: "M", tone: "Chaleureux, assuré", recommended_for: "Narration générale", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Alnilam", name: "Alnilam", gender: "M", tone: "Clair, structuré, pédagogique", recommended_for: "Tutoriels & analyses", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Enceladus", name: "Enceladus", gender: "M", tone: "Doux, murmuré, immersif", recommended_for: "Récits nocturnes", default_tag: "Tense whisper" },
    StudioVoicePreset { id: "Iapetus", name: "Iapetus", gender: "M", tone: "Solide, crédible, sobre", recommended_for: "Reportages", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Orus", name: "Orus", gender: "M", tone: "Ferme, incisif", recommended_for: "Débats & essais", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Rasalgethi", name: "Rasalgethi", gender: "M", tone: "Riche, posé, littéraire", recommended_for: "Biographies", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Sadachbia", name: "Sadachbia", gender: "M", tone: "Fluide, accessible", recommended_for: "Formats courts", default_tag: "Energetic hook" },
    StudioVoicePreset { id: "Sadaltager", name: "Sadaltager", gender: "M", tone: "Calme, analytique", recommended_for: "Tech & économie", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Umbriel", name: "Umbriel", gender: "M", tone: "Sombre, feutré", recommended_for: "Mystères", default_tag: "Tense whisper" },
    StudioVoicePreset { id: "Zubenelgenubi", name: "Zubenelgenubi", gender: "M", tone: "Autoritaire, grave", recommended_for: "Bandes-annonces", default_tag: "Investigative serious" },
    StudioVoicePreset { id: "Achird", name: "Achird", gender: "M", tone: "Jeune, vif, spontané", recommended_for: "Vlogs & intros", default_tag: "Energetic hook" },
    StudioVoicePreset { id: "Algenib", name: "Algenib", gender: "M", tone: "Chaleureux, posé", recommended_for: "Documentaires doux", default_tag: "Warm storyteller" },
    StudioVoicePreset { id: "Autonoe", name: "Autonoe", gender: "F", tone: "Sereine, contemplative", recommended_for: "Essais visuels", default_tag: "Documentary calm" },
    StudioVoicePreset { id: "Gacrux", name: "Gacrux", gender: "F", tone: "Assurée, expressive", recommended_for: "Chroniques", default_tag: "Warm storyteller" },
];

pub const STYLE_PRESETS: &[(&str, &str)] = &[
    ("Naturel pur (recommandé)", ""),
    ("Documentaire posé", "Calm, measured, clear French narrator"),
    ("Récit chaleureux", "Warm, sincere storyteller, natural pacing"),
    ("Enquête sérieuse", "Focused, credible investigative narrator"),
    ("Tension retenue", "Low, tense, hushed dramatic delivery"),
    ("Accroche dynamique", "Crisp, engaging, present opening hook"),
];

pub fn validate_gemini_model(raw: Option<&str>) -> VoiceResult<String> {
    let model = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(GEMINI_MODEL_FLASH);
    match model {
        GEMINI_MODEL_FLASH | GEMINI_MODEL_FLASH_LITE => Ok(model.to_owned()),
        other if other.starts_with("gemini-2.5") || other.starts_with("gemini-3.1") => {
            Err(VoiceError::invalid(format!(
                "Modèle Gemini retiré ou non autorisé en V1 : {other}. Utilise '{GEMINI_MODEL_FLASH}' ou '{GEMINI_MODEL_FLASH_LITE}'."
            )))
        }
        other => Err(VoiceError::invalid(format!(
            "Modèle Gemini non supporté : {other}. Modèles autorisés : {GEMINI_MODEL_FLASH}, {GEMINI_MODEL_FLASH_LITE}."
        ))),
    }
}

/// Nettoie les marqueurs Markdown/éditoriaux avant synthèse TTS.
pub fn clean_script_for_tts(raw: &str, provider: VoiceProvider) -> String {
    oralizer::prepare_text_for_provider(raw, provider)
}

/// Détecte les balises expressives `<...>` et transcriptions `/IPA/` présentes dans un texte.
#[cfg(test)]
pub fn detect_expressive_markers(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel_end) = text[i..].find('>') {
                let tag = &text[i..=i + rel_end];
                if !tag.contains('\n') && tag.len() <= 32 {
                    found.push(tag.to_owned());
                    i += rel_end + 1;
                    continue;
                }
            }
        } else if bytes[i] == b'/'
            && i + 1 < bytes.len()
            && !bytes[i + 1].is_ascii_whitespace()
            && let Some(rel_end) = text[i + 1..].find('/')
        {
            let ipa = &text[i..=i + 1 + rel_end];
            if !ipa.contains('\n') && ipa.len() >= 3 && ipa.len() <= 48 {
                found.push(ipa.to_owned());
                i += rel_end + 2;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// Retourne vrai si l'index octet `idx` tombe à l'intérieur d'une balise `<...>` ou `/IPA/`.
fn is_inside_protected_span(text: &str, idx: usize) -> bool {
    let prefix = &text[..idx];
    if let Some(open_lt) = prefix.rfind('<') {
        let close_lt = prefix.rfind('>');
        if close_lt.is_none_or(|c| c < open_lt) && text[open_lt..].contains('>') {
            return true;
        }
    }
    let slash_count = prefix.bytes().filter(|&b| b == b'/').count();
    if slash_count % 2 == 1
        && let Some(next_slash) = text[idx..].find('/')
        && !text[idx..idx + next_slash].contains('\n')
        && next_slash <= 48
    {
        return true;
    }
    false
}

/// Découpe un script en macro-blocs Quota-Safe sans couper au milieu d'une phrase,
/// d'une balise `<...>` ou d'une transcription `/IPA/`.
pub fn split_into_quota_safe_chunks(text: &str, target_chars: usize) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let target = target_chars.clamp(MIN_CHUNK_TARGET_CHARS, MAX_CHUNK_TARGET_CHARS);
    if trimmed.chars().count() <= target {
        return vec![trimmed.to_owned()];
    }

    let mut chunks = Vec::new();
    let mut start = 0usize;
    let total_len = trimmed.len();

    while start < total_len {
        let remaining = &trimmed[start..];
        if remaining.chars().count() <= target {
            let tail = remaining.trim();
            if !tail.is_empty() {
                chunks.push(tail.to_owned());
            }
            break;
        }

        // Trouver l'offset octet correspondant approximativement à `target` chars
        let mut max_byte = remaining
            .char_indices()
            .nth(target)
            .map_or(remaining.len(), |(idx, _)| idx);
        let min_byte = remaining
            .char_indices()
            .nth(target / 3)
            .map_or(0, |(idx, _)| idx);

        let window = &remaining[..max_byte];
        let mut split_at = None;

        // 1. Double saut de ligne (paragraphe / acte)
        if let Some(pos) = window.rfind("\n\n")
            && pos >= min_byte
            && !is_inside_protected_span(remaining, pos)
        {
            split_at = Some(pos + 2);
        }
        // 2. Fin de phrase (. ? !)
        if split_at.is_none() {
            for (idx, ch) in window.char_indices().rev() {
                if idx < min_byte {
                    break;
                }
                if matches!(ch, '.' | '?' | '!') {
                    let after = idx + ch.len_utf8();
                    let next_ok = remaining[after..]
                        .chars()
                        .next()
                        .is_none_or(|c| c.is_whitespace());
                    if next_ok && !is_inside_protected_span(remaining, after) {
                        split_at = Some(after);
                        break;
                    }
                }
            }
        }
        // 3. Saut de ligne simple ou espace
        if split_at.is_none() {
            for (idx, ch) in window.char_indices().rev() {
                if idx < min_byte {
                    break;
                }
                if ch == '\n' || ch == ' ' {
                    let after = idx + ch.len_utf8();
                    if !is_inside_protected_span(remaining, after) {
                        split_at = Some(after);
                        break;
                    }
                }
            }
        }
        // 4. Fallback sûr hors balise
        if split_at.is_none() {
            while max_byte < remaining.len() && is_inside_protected_span(remaining, max_byte) {
                max_byte += remaining[max_byte..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
            }
            split_at = Some(max_byte);
        }

        let cut = split_at.unwrap_or(remaining.len()).min(remaining.len());
        let piece = remaining[..cut].trim();
        if !piece.is_empty() {
            chunks.push(piece.to_owned());
        }
        start += cut;
        while start < total_len && trimmed[start..].starts_with(char::is_whitespace) {
            start += trimmed[start..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
        }
    }

    chunks
}

/// Résout la taille de bloc adaptée au but et au mode demandés.
pub fn resolve_chunk_target_chars(
    purpose: GenerationPurpose,
    mode: VoiceMode,
    override_chars: Option<usize>,
) -> usize {
    let default_target = match (mode, purpose) {
        (VoiceMode::Duo, _) => DUO_CHUNK_TARGET_CHARS,
        (VoiceMode::Solo, GenerationPurpose::FullNarration) => DEFAULT_CHUNK_TARGET_CHARS,
        (VoiceMode::Solo, GenerationPurpose::Audition | GenerationPurpose::Segment) => {
            DEFAULT_CHUNK_TARGET_CHARS
        }
    };
    let requested = override_chars.unwrap_or(default_target);
    match mode {
        VoiceMode::Duo => requested.clamp(MIN_CHUNK_TARGET_CHARS, DUO_MAX_CHUNK_CHARS),
        VoiceMode::Solo => requested.clamp(MIN_CHUNK_TARGET_CHARS, SAFE_NARRATION_MAX_CHUNK_CHARS),
    }
}

fn is_speaker_turn_start(line: &str) -> bool {
    let lower = line.trim_start().to_ascii_lowercase();
    [
        "locuteur 1:",
        "locuteur 2:",
        "speaker 1:",
        "speaker 2:",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

/// Regroupe des tours de parole complets sans jamais couper une réplique.
fn pack_speaker_turns(text: &str, target: usize) -> Vec<String> {
    let mut turns: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if is_speaker_turn_start(line) && !current.trim().is_empty() {
            turns.push(current.trim().to_owned());
            current.clear();
        }
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(line);
    }
    if !current.trim().is_empty() {
        turns.push(current.trim().to_owned());
    }
    if turns.is_empty() {
        return split_into_quota_safe_chunks(text, target);
    }

    let mut out: Vec<String> = Vec::new();
    let mut buffer = String::new();
    for turn in turns {
        if turn.chars().count() > target {
            if !buffer.trim().is_empty() {
                out.push(buffer.trim().to_owned());
                buffer.clear();
            }
            out.extend(split_into_quota_safe_chunks(&turn, target));
            continue;
        }
        if buffer.is_empty() {
            buffer = turn;
        } else if buffer.chars().count() + 1 + turn.chars().count() <= target {
            buffer.push('\n');
            buffer.push_str(&turn);
        } else {
            out.push(buffer.trim().to_owned());
            buffer = turn;
        }
    }
    if !buffer.trim().is_empty() {
        out.push(buffer.trim().to_owned());
    }
    out
}

/// Découpe adaptative selon fournisseur, but et mode (tours de parole respectés en duo).
pub fn split_for_generation(
    text: &str,
    provider: VoiceProvider,
    purpose: GenerationPurpose,
    mode: VoiceMode,
    override_chars: Option<usize>,
) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if provider == VoiceProvider::EdgeTts {
        return vec![trimmed.to_owned()];
    }
    let target = resolve_chunk_target_chars(purpose, mode, override_chars);
    match mode {
        VoiceMode::Duo => pack_speaker_turns(trimmed, target),
        VoiceMode::Solo => split_into_quota_safe_chunks(trimmed, target),
    }
}

/// Dédoublonne en conservant l'ordre et en ignorant les entrées vides.
pub fn dedup_non_empty(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoicePlanRequest {
    pub provider: VoiceProvider,
    pub model: Option<String>,
    pub mode: Option<VoiceMode>,
    pub purpose: Option<GenerationPurpose>,
    pub text: String,
    pub voice_ids: Vec<String>,
    #[serde(default)]
    pub style: Option<String>,
    pub clean_markdown: Option<bool>,
    pub chunk_target_chars: Option<usize>,
    pub pacing_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceGenerationPlan {
    pub provider: String,
    pub model: String,
    pub purpose: GenerationPurpose,
    pub mode: VoiceMode,
    pub voice_count: usize,
    pub char_count: usize,
    pub word_count: usize,
    pub estimated_duration_sec: f64,
    pub chunk_target_chars: usize,
    pub chunks_per_voice: usize,
    pub total_requests: usize,
    pub concurrency: usize,
    pub pacing_ms: u64,
    pub estimated_wait_sec: u64,
    pub audition_text_too_long: bool,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub oral_audit: oralizer::VoiceOralAudit,
}

/// Estimateur déterministe pré-lancement (0 requête réseau, 0 €).
pub fn estimate_generation_plan(req: &VoicePlanRequest) -> VoiceResult<VoiceGenerationPlan> {
    let purpose = req.purpose.unwrap_or_default();
    let mode = req.mode.unwrap_or_default();
    let provider = req.provider;
    let model = match provider {
        VoiceProvider::Gemini => validate_gemini_model(req.model.as_deref())?,
        VoiceProvider::EdgeTts => "edge-tts-local".to_owned(),
    };
    let cleaned = if req.clean_markdown.unwrap_or(true) {
        clean_script_for_tts(&req.text, provider)
    } else {
        req.text.trim().to_owned()
    };
    let char_count = cleaned.chars().count();
    let word_count = cleaned.split_whitespace().count();
    let raw_duration = if char_count > 0 {
        ((char_count as f64) / 15.5).max(1.0)
    } else {
        0.0
    };
    let estimated_duration_sec = (raw_duration * 10.0).round() / 10.0;

    let voices = dedup_non_empty(&req.voice_ids);
    if voices.len() > MAX_VOICES_PER_BATCH {
        return Err(VoiceError::invalid("Maximum 10 voix par lot."));
    }
    let voice_count = voices.len().max(1);
    let chunk_target_chars = resolve_chunk_target_chars(purpose, mode, req.chunk_target_chars);
    let chunks_per_voice = if cleaned.is_empty() {
        0
    } else {
        split_for_generation(&cleaned, provider, purpose, mode, req.chunk_target_chars).len()
    };
    let total_requests = chunks_per_voice.saturating_mul(voice_count);
    let concurrency = match provider {
        VoiceProvider::Gemini => 1,
        VoiceProvider::EdgeTts => EDGE_MAX_CONCURRENCY,
    };
    let pacing_ms = match provider {
        VoiceProvider::Gemini => req
            .pacing_ms
            .unwrap_or(GEMINI_FREE_BATCH_PACING_MS)
            .clamp(MIN_BATCH_PACING_MS, MAX_BATCH_PACING_MS),
        VoiceProvider::EdgeTts => EDGE_BATCH_PACING_MS,
    };
    let estimated_wait_sec = match provider {
        VoiceProvider::Gemini => {
            (total_requests as u64) * 6
                + (total_requests.saturating_sub(1) as u64) * (pacing_ms / 1_000)
        }
        VoiceProvider::EdgeTts => total_requests.div_ceil(concurrency) as u64 * 3,
    };

    let mut warnings = Vec::new();
    let audition_text_too_long =
        purpose == GenerationPurpose::Audition && char_count > AUDITION_RECOMMENDED_MAX_CHARS;
    if audition_text_too_long {
        warnings.push(format!(
            "Texte d'audition de {char_count} caractères (> {AUDITION_RECOMMENDED_MAX_CHARS}) : teste les 2 premières phrases, ou bascule en Narration complète pour économiser ton quota Free Tier."
        ));
    }
    if provider == VoiceProvider::Gemini && voice_count > GEMINI_RECOMMENDED_AUDITION_VOICES {
        warnings.push(format!(
            "{voice_count} voix sélectionnées (> {GEMINI_RECOMMENDED_AUDITION_VOICES}) : chaque voix consomme son propre quota Gemini Free Tier."
        ));
    }

    Ok(VoiceGenerationPlan {
        provider: provider.as_str().to_owned(),
        model,
        purpose,
        mode,
        voice_count,
        char_count,
        word_count,
        estimated_duration_sec,
        chunk_target_chars,
        chunks_per_voice,
        total_requests,
        concurrency,
        pacing_ms,
        estimated_wait_sec,
        audition_text_too_long,
        warnings,
        oral_audit: oralizer::audit_text_for_voice(
            &req.text,
            req.style.as_deref(),
            provider,
        ),
    })
}

/// Empreinte SHA-256 déterministe d'une configuration de génération.
pub fn compute_generation_fingerprint(
    provider: VoiceProvider,
    model: &str,
    mode: VoiceMode,
    voice_id: &str,
    secondary_voice_id: Option<&str>,
    style: Option<&str>,
    cleaned_text: &str,
    edge_profile: Option<&str>,
    edge_rate_percent: Option<i32>,
    trim_silences_ms: u64,
    normalize_lufs: bool,
    mastering_profile: VoiceMasteringProfile,
) -> String {
    use sha2::{Digest, Sha256};
    let mode_str = match mode {
        VoiceMode::Solo => "solo",
        VoiceMode::Duo => "duo",
    };
    let normalized = [
        provider.as_str().to_owned(),
        model.trim().to_owned(),
        mode_str.to_owned(),
        voice_id.trim().to_owned(),
        secondary_voice_id.unwrap_or("").trim().to_owned(),
        style.unwrap_or("").trim().to_owned(),
        cleaned_text.trim().to_owned(),
        edge_profile.unwrap_or("").trim().to_owned(),
        edge_rate_percent.map(|v| v.to_string()).unwrap_or_default(),
        trim_silences_ms.to_string(),
        normalize_lufs.to_string(),
        mastering_profile.as_str().to_owned(),
    ]
    .join("\u{1f}");
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

static ORPHAN_RECOVERY_DONE: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// Répare une seule fois par processus les sessions laissées `running`/`queued`.
pub fn recover_orphaned_sessions_once() {
    ORPHAN_RECOVERY_DONE.get_or_init(|| {
        if let Ok(store) = store::VoiceStudioStore::open() {
            let _ = store.mark_orphaned_running_sessions_interrupted();
        }
    });
}

pub(crate) use crate::system_command::background_command as system_command;

pub fn active_account_id() -> String {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_account.account_id)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| "acc_default".to_owned())
}

/// Niche (chaîne) active du bureau, si le Workspace Hub est lisible.
pub fn active_channel_id() -> Option<String> {
    crate::workspace_hub::store::WorkspaceHubStore::open()
        .ok()
        .and_then(|hub| hub.bootstrap_summary().ok())
        .map(|summary| summary.active_channel.channel_id)
        .filter(|id| !id.trim().is_empty())
}

/// Résumé live pour `studio_audio::audio_state_json` et `studio.audio.voice.status`.
pub fn status_summary_json() -> Value {
    let account_id = active_account_id();
    let key_status = keyring_store::gemini_key_status(&account_id);
    let edge_available = edge_runner::is_edge_tts_available();
    let daily_gemini_requests = store::VoiceStudioStore::open()
        .ok()
        .and_then(|s| s.today_gemini_request_count().ok())
        .unwrap_or(0);
    let channel_id = active_channel_id();
    let casting = store::VoiceStudioStore::open()
        .ok()
        .zip(channel_id.as_deref())
        .and_then(|(s, channel)| s.list_channel_presets(&account_id, channel).ok())
        .unwrap_or_default();
    let (primary, fallback): (Vec<_>, Vec<_>) = casting
        .into_iter()
        .partition(|preset| preset.role == store::ROLE_PRIMARY);
    let active_channel_voice_id = primary.first().map(|p| p.voice_id.clone()).or_else(|| {
        store::VoiceStudioStore::open()
            .ok()
            .and_then(|s| s.default_profile_for_account(&account_id).ok().flatten())
            .map(|p| p.voice_id)
    });

    let available = edge_available || key_status.configured;
    let notice = if available {
        "Voice Studio 0 € prêt (Edge TTS local et/ou Gemini 3.8 Free Tier).".to_owned()
    } else {
        "Configure une clé gratuite Google AI Studio (0 €) ou installe edge-tts pour activer la synthèse vocale.".to_owned()
    };

    json!({
        "available": available,
        "edgeAvailable": edge_available,
        "geminiKeyConfigured": key_status.configured,
        "geminiKeySource": key_status.source,
        "geminiKeyMaskedHint": key_status.masked_hint,
        "dailyGeminiRequests": daily_gemini_requests,
        "activeChannelId": channel_id,
        "activeChannelVoiceId": active_channel_voice_id,
        "channelVoicePrimary": primary,
        "channelVoiceFallback": fallback.into_iter().next(),
        "channelVoiceMaxPrimary": store::CHANNEL_VOICE_MAX_PRIMARY,
        "notice": notice,
    })
}
