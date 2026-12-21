//! Client HTTP bloquant pour Google Gemini 3.8 TTS (AI Studio Free Tier 0 €).
//!
//! URL de base stricte : `https://generativelanguage.googleapis.com/v1beta`.
//! Interdiction absolue d'appeler `texttospeech.googleapis.com` ou tout endpoint facturé.

use super::{
    VoiceError, VoiceErrorKind, VoiceMode, VoiceResult, oralizer, validate_gemini_model,
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;

pub const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiSynthesisPart {
    pub text: String,
    pub style: Option<String>,
    #[serde(default)]
    pub speaker: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiSynthesisRequest {
    pub model: String,
    pub mode: VoiceMode,
    pub voice_id: String,
    pub secondary_voice_id: Option<String>,
    pub parts: Vec<GeminiSynthesisPart>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiVoiceDesignRequest {
    pub mode: String, // "prompted" | "remixed"
    pub prompt: String,
    pub base_voice: Option<String>,
    pub sample_text: String,
    pub store: bool,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub language_code: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiVoiceDesignResponse {
    pub voice_id: String,
    pub wav_bytes: Vec<u8>,
}

fn http_client() -> VoiceResult<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| {
            VoiceError::new(
                "http_client_error",
                format!("Initialisation client HTTP impossible : {e}"),
                VoiceErrorKind::NetworkError,
            )
        })
}

fn voice_config_json(voice_id: &str) -> Value {
    if voice_id.starts_with("voice_") {
        json!({ "voiceId": voice_id })
    } else {
        json!({ "prebuiltVoiceConfig": { "voiceName": voice_id } })
    }
}

pub fn build_generate_content_payload(req: &GeminiSynthesisRequest) -> VoiceResult<Value> {
    let _ = validate_gemini_model(Some(&req.model))?;
    if req.parts.is_empty() {
        return Err(VoiceError::invalid("Aucun texte à synthétiser."));
    }

    let speech_config = match req.mode {
        VoiceMode::Solo => json!({
            "voiceConfig": voice_config_json(&req.voice_id),
        }),
        VoiceMode::Duo => {
            let second = req
                .secondary_voice_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Charon");
            json!({
                "multiSpeakerVoiceConfig": {
                    "speakerVoiceConfigs": [
                        { "speaker": "Locuteur 1", "voiceConfig": voice_config_json(&req.voice_id) },
                        { "speaker": "Locuteur 2", "voiceConfig": voice_config_json(second) }
                    ]
                }
            })
        }
    };

    let mut expanded_parts = Vec::new();
    for part in &req.parts {
        if req.mode == VoiceMode::Duo && part.speaker.is_none() {
            expanded_parts.extend(split_duo_text_into_parts(
                &part.text,
                part.style.as_deref(),
            ));
        } else {
            expanded_parts.push(part.clone());
        }
    }
    let parts_json: Vec<Value> = expanded_parts
        .iter()
        .map(|part| {
            let mut obj = json!({ "text": part.text });
            let mut metadata = json!({});
            if let Some(speaker) = part.speaker.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                metadata["speaker"] = json!(speaker);
            }
            if let Some(style) = part.style.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                metadata["style"] = json!(style);
            }
            if !metadata.as_object().is_some_and(serde_json::Map::is_empty) {
                obj["speechMetadata"] = metadata;
            }
            obj
        })
        .collect();

    Ok(json!({
        "contents": [{
            "role": "user",
            "parts": parts_json
        }],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": speech_config
        }
    }))
}

pub fn check_billing_or_quota_error(status: u16, body: &str) -> Option<VoiceError> {
    let lower = body.to_ascii_lowercase();
    if matches!(status, 400 | 403)
        && (lower.contains("billing")
            || lower.contains("paid tier")
            || lower.contains("tier 1")
            || lower.contains("tier1")
            || lower.contains("credit card")
            || lower.contains("voice replication"))
    {
        return Some(VoiceError::billing_blocked(
            "Requête bloquée par la politique stricte 0 € : Gemini indique que cette opération (notamment le Voice Remixing) peut exiger le Tier 1 ou un compte avec facturation.",
        ));
    }
    if status == 429 || lower.contains("resource_exhausted") {
        return Some(VoiceError::rate_limited(
            10_000,
            "Quota Free Tier Gemini temporairement atteint (HTTP 429). Reprise automatique ou manuelle disponible.",
        ));
    }
    None
}

pub fn split_duo_text_into_parts(
    text: &str,
    style: Option<&str>,
) -> Vec<GeminiSynthesisPart> {
    oralizer::split_duo_text_into_parts(text, style)
}

/// Encapsule du PCM L16 24 kHz mono brut en conteneur RIFF/WAVE valide (pur Rust).
pub fn wrap_pcm_l16_24khz_mono_to_wav(pcm: &[u8]) -> Vec<u8> {
    let sample_rate: u32 = 24_000;
    let channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate: u32 = sample_rate * u32::from(channels) * u32::from(bits_per_sample / 8);
    let block_align: u16 = channels * (bits_per_sample / 8);
    let data_size: u32 = pcm.len() as u32;
    let riff_size: u32 = 36u32.saturating_add(data_size);

    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&block_align.to_le_bytes());
    wav.extend_from_slice(&bits_per_sample.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());
    wav.extend_from_slice(pcm);
    wav
}

pub fn decode_audio_inline_data(mime_type: &str, b64: &str) -> VoiceResult<Vec<u8>> {
    let raw = BASE64.decode(b64.trim()).map_err(|e| {
        VoiceError::new(
            "invalid_audio_base64",
            format!("Décodage base64 audio Gemini impossible : {e}"),
            VoiceErrorKind::NetworkError,
        )
    })?;
    if raw.len() >= 12 && &raw[..4] == b"RIFF" && &raw[8..12] == b"WAVE" {
        return Ok(raw);
    }
    if mime_type.to_ascii_lowercase().contains("l16") || mime_type.to_ascii_lowercase().contains("pcm") {
        return Ok(wrap_pcm_l16_24khz_mono_to_wav(&raw));
    }
    Ok(raw)
}

pub fn synthesize_audio(api_key: &str, req: &GeminiSynthesisRequest) -> VoiceResult<Vec<u8>> {
    let model = validate_gemini_model(Some(&req.model))?;
    let payload = build_generate_content_payload(req)?;
    let url = format!("{GEMINI_API_BASE}/models/{model}:generateContent");

    let resp = http_client()?
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&payload)
        .send()
        .map_err(|e| {
            VoiceError::new(
                "gemini_network_error",
                format!("Appel Gemini TTS échoué : {e}"),
                VoiceErrorKind::NetworkError,
            )
        })?;

    let status = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if let Some(err) = check_billing_or_quota_error(status, &body) {
        return Err(err);
    }
    if !(200..300).contains(&status) {
        return Err(VoiceError::new(
            "gemini_http_error",
            format!("Erreur Gemini TTS HTTP {status} : {body}"),
            VoiceErrorKind::NetworkError,
        ));
    }

    let json: Value = serde_json::from_str(&body).map_err(|e| {
        VoiceError::new(
            "gemini_invalid_json",
            format!("Réponse JSON Gemini invalide : {e}"),
            VoiceErrorKind::NetworkError,
        )
    })?;

    let parts = json
        .pointer("/candidates/0/content/parts")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            VoiceError::new(
                "gemini_empty_audio",
                "Réponse Gemini sans bloc audio.",
                VoiceErrorKind::NetworkError,
            )
        })?;

    for part in parts {
        if let Some(inline) = part.get("inlineData") {
            let mime = inline
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or("audio/L16;codec=pcm;rate=24000");
            if let Some(data) = inline.get("data").and_then(Value::as_str) {
                return decode_audio_inline_data(mime, data);
            }
        }
    }

    Err(VoiceError::new(
        "gemini_empty_audio",
        "Aucun flux inlineData audio trouvé dans la réponse Gemini.",
        VoiceErrorKind::NetworkError,
    ))
}

pub fn list_extended_voices(api_key: &str) -> VoiceResult<Value> {
    let url = format!("{GEMINI_API_BASE}/voices");
    let resp = http_client()?
        .get(&url)
        .header("x-goog-api-key", api_key)
        .send()
        .map_err(|e| {
            VoiceError::new(
                "gemini_network_error",
                format!("Lecture bibliothèque Gemini impossible : {e}"),
                VoiceErrorKind::NetworkError,
            )
        })?;
    let status = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if let Some(err) = check_billing_or_quota_error(status, &body) {
        return Err(err);
    }
    if !(200..300).contains(&status) {
        return Err(VoiceError::new(
            "gemini_http_error",
            format!("Erreur Gemini /voices HTTP {status} : {body}"),
            VoiceErrorKind::NetworkError,
        ));
    }
    serde_json::from_str(&body).map_err(|e| {
        VoiceError::new(
            "gemini_invalid_json",
            format!("JSON bibliothèque Gemini invalide : {e}"),
            VoiceErrorKind::NetworkError,
        )
    })
}

pub fn design_or_remix_voice(
    api_key: &str,
    req: &GeminiVoiceDesignRequest,
) -> VoiceResult<GeminiVoiceDesignResponse> {
    if req.mode == "replicated" {
        return Err(VoiceError::deferred_tier1());
    }
    if req.mode != "prompted" && req.mode != "remixed" {
        return Err(VoiceError::invalid(
            "Mode Voice Design invalide. Attendu : prompted ou remixed.",
        ));
    }
    let payload = build_voice_design_payload(req)?;

    let url = format!("{GEMINI_API_BASE}/voices");
    let resp = http_client()?
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&payload)
        .send()
        .map_err(|e| {
            VoiceError::new(
                "gemini_network_error",
                format!("Création Voice Design/Remix échouée : {e}"),
                VoiceErrorKind::NetworkError,
            )
        })?;
    let status = resp.status().as_u16();
    let body = resp.text().unwrap_or_default();
    if let Some(err) = check_billing_or_quota_error(status, &body) {
        return Err(err);
    }
    if !(200..300).contains(&status) {
        return Err(VoiceError::new(
            "gemini_http_error",
            format!("Erreur Gemini POST /voices HTTP {status} : {body}"),
            VoiceErrorKind::NetworkError,
        ));
    }
    let json: Value = serde_json::from_str(&body).map_err(|e| {
        VoiceError::new(
            "gemini_invalid_json",
            format!("Réponse Voice Design invalide : {e}"),
            VoiceErrorKind::NetworkError,
        )
    })?;

    parse_voice_design_response(&json)
}

pub fn build_voice_design_payload(req: &GeminiVoiceDesignRequest) -> VoiceResult<Value> {
    if req.mode != "prompted" && req.mode != "remixed" {
        return Err(VoiceError::invalid(
            "Mode Voice Design invalide. Attendu : prompted ou remixed.",
        ));
    }
    let mut prompted = json!({
        "input": req.prompt.trim(),
    });
    if req.mode == "remixed"
        && let Some(base) = req.base_voice.as_deref().map(str::trim).filter(|s| !s.is_empty())
    {
        prompted["base_voice"] = json!(base);
    }
    let mut voice_obj = json!({
        "type": "prompted",
        "prompted": prompted,
    });
    if let Some(name) = req.display_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        voice_obj["display_name"] = json!(name);
    }
    let language = req
        .language_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("fr-FR");
    voice_obj["language_code"] = json!(language);
    Ok(json!({
        "store": req.store,
        "voice": voice_obj,
    }))
}

pub fn parse_voice_design_response(json: &Value) -> VoiceResult<GeminiVoiceDesignResponse> {
    let voice_id = [
        json.get("id"),
        json.pointer("/voice/id"),
        json.get("voiceId"),
        json.get("name"),
    ]
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .map(str::trim)
    .find(|id| !id.is_empty())
    .ok_or_else(|| {
        VoiceError::new(
            "gemini_invalid_response",
            "Réponse Voice Design sans voiceId.",
            VoiceErrorKind::NetworkError,
        )
    })?
    .to_owned();
    let b64 = [
        json.pointer("/sample_audio/data"),
        json.pointer("/voice/sample_audio/data"),
        json.pointer("/sampleAudio/data"),
        json.get("sampleAudioBase64"),
    ]
    .into_iter()
    .flatten()
    .filter_map(Value::as_str)
    .find(|data| !data.is_empty())
    .unwrap_or_default();
    let mime_type = json
        .pointer("/sample_audio/mime_type")
        .or_else(|| json.pointer("/sampleAudio/mimeType"))
        .and_then(Value::as_str)
        .unwrap_or("audio/wav");
    let wav_bytes = if b64.is_empty() {
        Vec::new()
    } else {
        decode_audio_inline_data(mime_type, b64)?
    };
    Ok(GeminiVoiceDesignResponse { voice_id, wav_bytes })
}

pub fn delete_remote_voice(api_key: &str, voice_id: &str) -> VoiceResult<()> {
    let url = format!("{GEMINI_API_BASE}/voices/{voice_id}");
    let resp = http_client()?
        .delete(&url)
        .header("x-goog-api-key", api_key)
        .send()
        .map_err(|e| {
            VoiceError::new(
                "gemini_network_error",
                format!("Suppression voix Gemini échouée : {e}"),
                VoiceErrorKind::NetworkError,
            )
        })?;
    let status = resp.status().as_u16();
    if status == 404 || (200..300).contains(&status) {
        return Ok(());
    }
    let body = resp.text().unwrap_or_default();
    Err(VoiceError::new(
        "gemini_http_error",
        format!("Erreur suppression voix Gemini HTTP {status} : {body}"),
        VoiceErrorKind::NetworkError,
    ))
}
