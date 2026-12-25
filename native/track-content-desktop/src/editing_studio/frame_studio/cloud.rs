//! Moteur Cloud 0 € (`gemini_vision_free` sur `v1beta` gratuit) & garde-fou strict `BILLING_REQUIRED_BLOCKED` sur `gemini_image_paid`.

use super::FrameCanvasDocument;
use crate::editing_studio::voice_studio::{self, keyring_store};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const DEFAULT_VISION_MODEL: &str = "gemini-3.8-flash";
pub const DEFAULT_PAID_IMAGE_MODEL: &str = "gemini-nano-banana-3";

/// Même ordre que la transcription : compte actif de Voice Studio, entrée `default`, puis
/// `GEMINI_API_KEY`.
pub fn read_gemini_api_key() -> Option<String> {
    let account_id = voice_studio::active_account_id();
    if let Ok(Some(key)) = keyring_store::load_keyring_key(&account_id)
        && keyring_store::validate_api_key(&key).is_ok()
    {
        return Some(key);
    }
    keyring_store::resolve_gemini_api_key("default").map(|(key, _source)| key)
}

pub fn has_gemini_api_key() -> bool {
    read_gemini_api_key().is_some()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiVisionAnalysis {
    pub subject_label: String,
    pub subject_bbox_norm: [f32; 4],
    pub safe_title_placement: String,
    pub flow_clean_plate_prompt: String,
    pub flow_subject_prompt: String,
}

pub fn parse_gemini_vision_json(raw_text: &str) -> Result<GeminiVisionAnalysis, String> {
    let trimmed = raw_text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let parsed: GeminiVisionAnalysis = serde_json::from_str(trimmed)
        .map_err(|e| format!("Réponse JSON Gemini Vision invalide : {e}"))?;
    Ok(parsed)
}

pub fn analyze_frame_with_gemini_vision_free(
    doc: &FrameCanvasDocument,
) -> Result<GeminiVisionAnalysis, String> {
    let api_key = read_gemini_api_key()
        .ok_or_else(|| "Clé GEMINI_API_KEY absente : repli automatique vers google_flow_cef + native_rust.".to_owned())?;
    let model = std::env::var("FRAME_STUDIO_VISION_MODEL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_VISION_MODEL.to_owned());

    let img_bytes = std::fs::read(&doc.source_frame_path)
        .map_err(|e| format!("Lecture frame source impossible : {e}"))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(img_bytes);
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
    );
    let prompt = "Analyze this video frame for 2.5D parallax decomposition. Return ONLY strict JSON with keys: subjectLabel (string), subjectBboxNorm ([x,y,w,h] in 0..1), safeTitlePlacement (\"behind_subject\"|\"top_left_safe\"|\"top_right_safe\"|\"bottom_left_safe\"), flowCleanPlatePrompt (string), flowSubjectPrompt (string).";
    let body = serde_json::json!({
        "contents": [{
            "parts": [
                { "text": prompt },
                { "inlineData": { "mimeType": "image/png", "data": b64 } }
            ]
        }],
        "generationConfig": { "responseMimeType": "application/json" }
    });

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Client HTTP Gemini Vision impossible : {e}"))?;
    let resp = client
        .post(&url)
        .header("x-goog-api-key", api_key)
        .json(&body)
        .send()
        .map_err(|e| format!("Requête Gemini Vision Free échouée : {}", e.without_url()))?;
    let status = resp.status();
    let payload: serde_json::Value = resp
        .json()
        .map_err(|e| format!("Décodage réponse Gemini Vision impossible : {e}"))?;
    if !status.is_success() {
        return Err(format!("Gemini Vision Free HTTP {status} : {payload}"));
    }
    let text = payload["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "Champ texte absent dans la réponse Gemini Vision Free.".to_owned())?;
    parse_gemini_vision_json(text)
}

pub fn try_paid_image_or_layered(
    _doc: &FrameCanvasDocument,
    _doc_dir: &Path,
    strategy: &str,
    allow_paid_image_api: bool,
) -> Result<(), String> {
    if strategy == "gemini_image_paid" {
        if !allow_paid_image_api {
            return Err("BILLING_REQUIRED_BLOCKED: API Gemini Image payante verrouillée (allowPaidImageApi=false).".to_owned());
        }
        if !has_gemini_api_key() {
            return Err("BILLING_REQUIRED_BLOCKED: Clé GEMINI_API_KEY absente pour API image payante.".to_owned());
        }
        let model = std::env::var("FRAME_STUDIO_IMAGE_MODEL")
            .unwrap_or_else(|_| DEFAULT_PAID_IMAGE_MODEL.to_owned());
        return Err(format!(
            "BILLING_REQUIRED_BLOCKED: Le modèle {model} exige un compte facturé. Utilisez Google Flow CEF (gratuit)."
        ));
    }
    let endpoint = std::env::var("FRAME_STUDIO_LAYERED_API_URL").unwrap_or_default();
    if endpoint.trim().is_empty() {
        return Err("FRAME_STUDIO_LAYERED_API_URL non configuré.".to_owned());
    }
    Err("Endpoint layered_rest indisponible hors-ligne.".to_owned())
}
