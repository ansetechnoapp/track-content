//! Moteur 1 (`gemini_api_free`) : appel direct Rust sur `generativelanguage.googleapis.com/v1beta`.
//!
//! Prend en charge :
//! - URLs YouTube publiques (`fileData.fileUri`),
//! - MP4 locaux et MP4 TikTok `< 14 Mo` en `inlineData`,
//! - MP4 locaux jusqu'à 2 Go via **Gemini File API** (`/upload/v1beta/files`).
//!
//! Exige un consentement opt-in explicite (`policy.gemini_api_consent == true`)
//! et respecte la liste fermée de modèles 0 € (`BILLING_REQUIRED_BLOCKED`).

use super::assembly::SLICE_MS;
use super::contract::{MissionVideoRef, PartKind, SourceKind};
use super::inbox_watcher::strip_json_wrapping;
use super::policy::VisionPolicy;
use super::quota::{DEFAULT_VISION_VIDEO_MODEL, VisionQuotaState, assert_free_vision_model};
use super::rubric::BuiltRubric;
use super::{VisionError, VisionResult, now_ms};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::blocking::Client;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

const GEMINI_V1BETA_BASE: &str = "https://generativelanguage.googleapis.com/v1beta";
const GEMINI_UPLOAD_FILES_URL: &str =
    "https://generativelanguage.googleapis.com/upload/v1beta/files";
/// Seuil conservateur (< 20 Mo requête totale après encodage base64 ~1.34x).
const INLINE_MP4_MAX_BYTES: u64 = 14 * 1024 * 1024;
const MAX_FILE_API_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct GeminiPartCallRequest<'a> {
    pub mission_id: &'a str,
    pub video: &'a MissionVideoRef,
    pub part_key: &'a str,
    pub part_kind: PartKind,
    pub range_start_ms: i64,
    pub range_end_ms: i64,
    pub rubric: &'a BuiltRubric,
    pub model_override: Option<&'a str>,
    /// Reproches du validateur sur l'essai précédent de cette même tranche.
    pub feedback: Option<&'a str>,
}

#[derive(Clone, Debug)]
pub struct GeminiPartCallOutcome {
    pub raw_json: String,
    pub model_used: String,
    pub used_file_api: bool,
}

fn read_api_key() -> VisionResult<String> {
    crate::editing_studio::frame_studio::cloud::read_gemini_api_key().ok_or_else(|| {
        VisionError::new(
            "api_key_missing",
            "Clé GEMINI_API_KEY absente : bascule automatique sur la File Cloud.",
        )
    })
}

fn build_http_client() -> VisionResult<Client> {
    Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| VisionError::new("http_error", format!("Client HTTP Gemini impossible : {e}")))
}

fn upload_mp4_to_file_api(
    client: &Client,
    api_key: &str,
    mp4_path: &Path,
    display_name: &str,
) -> VisionResult<String> {
    let bytes = std::fs::read(mp4_path)
        .map_err(|e| VisionError::new("io_error", format!("Lecture MP4 impossible : {e}")))?;
    if bytes.len() as u64 > MAX_FILE_API_BYTES {
        return Err(VisionError::invalid(
            "Le fichier MP4 dépasse la limite Gemini File API de 2 Go.",
        ));
    }

    let init_resp = client
        .post(GEMINI_UPLOAD_FILES_URL)
        .header("x-goog-api-key", api_key)
        .header("X-Goog-Upload-Protocol", "resumable")
        .header("X-Goog-Upload-Command", "start")
        .header("X-Goog-Upload-Header-Content-Length", bytes.len().to_string())
        .header("X-Goog-Upload-Header-Content-Type", "video/mp4")
        .json(&json!({ "file": { "display_name": display_name } }))
        .send()
        .map_err(|e| VisionError::new("network_error", format!("Init File API Gemini échouée : {}", e.without_url())))?;

    if !init_resp.status().is_success() {
        let status = init_resp.status().as_u16();
        let body = init_resp.text().unwrap_or_default();
        return Err(VisionError::new(
            "file_api_error",
            format!("File API Gemini init HTTP {status} : {}", body.chars().take(240).collect::<String>()),
        ));
    }

    let upload_url = init_resp
        .headers()
        .get("x-goog-upload-url")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .ok_or_else(|| VisionError::new("file_api_error", "En-tête x-goog-upload-url absent."))?;

    let put_resp = client
        .post(&upload_url)
        .header("Content-Length", bytes.len().to_string())
        .header("X-Goog-Upload-Offset", "0")
        .header("X-Goog-Upload-Command", "upload, finalize")
        .body(bytes)
        .send()
        .map_err(|e| VisionError::new("network_error", format!("Upload File API Gemini échoué : {}", e.without_url())))?;

    if !put_resp.status().is_success() {
        let status = put_resp.status().as_u16();
        let body = put_resp.text().unwrap_or_default();
        return Err(VisionError::new(
            "file_api_error",
            format!("File API Gemini finalize HTTP {status} : {}", body.chars().take(240).collect::<String>()),
        ));
    }

    let payload: Value = put_resp
        .json()
        .map_err(|e| VisionError::new("file_api_error", format!("JSON File API invalide : {e}")))?;
    let file_uri = payload
        .pointer("/file/uri")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| VisionError::new("file_api_error", "Champ file.uri absent dans la réponse File API."))?;
    let file_name = payload
        .pointer("/file/name")
        .and_then(Value::as_str)
        .map(str::to_owned);

    // Attente courte que le fichier passe en état ACTIVE côté Gemini (max 30 s).
    if let Some(name) = file_name {
        let poll_url = format!("{GEMINI_V1BETA_BASE}/{name}");
        for _ in 0..15 {
            if let Ok(resp) = client.get(&poll_url).header("x-goog-api-key", api_key).send()
                && let Ok(val) = resp.json::<Value>()
            {
                let state = val.get("state").and_then(Value::as_str).unwrap_or("");
                if state == "ACTIVE" {
                    break;
                }
                if state == "FAILED" {
                    return Err(VisionError::new(
                        "file_api_failed",
                        "Le traitement vidéo Gemini File API a échoué.",
                    ));
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }

    Ok(file_uri)
}

fn build_video_part(
    client: &Client,
    api_key: &str,
    video: &MissionVideoRef,
    range_start_ms: i64,
    range_end_ms: i64,
    fps: f32,
    uploads: &mut HashMap<String, String>,
) -> VisionResult<(Value, bool)> {
    let mut video_meta = json!({
        "fps": fps,
    });
    if range_end_ms > range_start_ms {
        video_meta["startOffset"] = json!(format!("{}s", range_start_ms / 1_000));
        video_meta["endOffset"] = json!(format!("{}s", (range_end_ms + 999) / 1_000));
    }

    match video.source_kind {
        SourceKind::YoutubePublic => {
            let url = video
                .url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .ok_or_else(|| VisionError::invalid("URL YouTube manquante."))?;
            Ok((
                json!({
                    "fileData": { "fileUri": url },
                    "videoMetadata": video_meta,
                }),
                false,
            ))
        }
        SourceKind::LocalMp4 | SourceKind::TiktokUrl | SourceKind::CompositionPreview => {
            let path_str = video
                .local_path
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .ok_or_else(|| {
                    VisionError::new(
                        "needs_media",
                        "Fichier MP4 local requis avant d'appeler Gemini API.",
                    )
                })?;
            let path = Path::new(path_str);
            let meta = std::fs::metadata(path).map_err(|e| {
                VisionError::new("io_error", format!("MP4 introuvable ({path_str}) : {e}"))
            })?;
            if meta.len() <= INLINE_MP4_MAX_BYTES {
                let bytes = std::fs::read(path).map_err(|e| {
                    VisionError::new("io_error", format!("Lecture MP4 impossible : {e}"))
                })?;
                let b64 = BASE64.encode(bytes);
                Ok((
                    json!({
                        "inlineData": { "mimeType": "video/mp4", "data": b64 },
                        "videoMetadata": video_meta,
                    }),
                    false,
                ))
            } else {
                // Une vidéo lue en plusieurs passes n'est envoyée qu'une fois.
                let uri = if let Some(known) = uploads.get(path_str) {
                    known.clone()
                } else {
                    let sent = upload_mp4_to_file_api(client, api_key, path, &video.video_ref)?;
                    uploads.insert(path_str.to_owned(), sent.clone());
                    sent
                };
                Ok((
                    json!({
                        "fileData": { "mimeType": "video/mp4", "fileUri": uri },
                        "videoMetadata": video_meta,
                    }),
                    true,
                ))
            }
        }
    }
}

/// Exécute une passe d'analyse Vision sur `gemini_api_free` et renvoie le JSON strict de la tranche.
pub fn call_gemini_free_for_part(
    req: &GeminiPartCallRequest<'_>,
    policy: &VisionPolicy,
    quota: &mut VisionQuotaState,
    uploads: &mut HashMap<String, String>,
) -> VisionResult<GeminiPartCallOutcome> {
    if !policy.gemini_api_consent {
        return Err(VisionError::new(
            "consent_required",
            "Accord opt-in requis avant d'envoyer une vidéo sur l'API Gemini gratuite (Paramètres / File Cloud).",
        ));
    }

    let model = free_model(req.model_override)?;
    check_quota(quota, now_ms() / 1_000)?;

    let api_key = read_api_key()?;
    let client = build_http_client()?;
    let fps = sampling_fps(req);

    let mut parts = Vec::new();
    let mut used_file_api = false;
    if req.part_kind != PartKind::Synthesis {
        let (video_part, via_file_api) = build_video_part(
            &client,
            &api_key,
            req.video,
            req.range_start_ms,
            req.range_end_ms,
            fps,
            uploads,
        )?;
        used_file_api = via_file_api;
        parts.push(video_part);
    }

    let range = if req.range_end_ms > req.range_start_ms {
        format!("la plage {}..{} ms", req.range_start_ms, req.range_end_ms)
    } else {
        "toute la vidéo (mets sa vraie durée dans rangeEndMs)".to_owned()
    };
    let feedback = req
        .feedback
        .map(|text| format!("\nTon essai précédent a été refusé. Corrige ceci : {text}\n"))
        .unwrap_or_default();
    let prompt = format!(
        "Analyse strictement {range} pour missionId=\"{}\", videoRef=\"{}\", partKey=\"{}\", partKind=\"{}\".\nLes temps se comptent depuis le début de la vidéo entière, jamais depuis le début de la plage.\nRetourne UNIQUEMENT un objet JSON valide conforme au schéma `vision-report-part.v1`.\n{feedback}\n{}",
        req.mission_id,
        req.video.video_ref,
        req.part_key,
        req.part_kind.as_str(),
        req.rubric.markdown
    );
    parts.push(json!({ "text": prompt }));

    let yt_sec = if req.video.source_kind == SourceKind::YoutubePublic {
        ((req.range_end_ms - req.range_start_ms).max(0) / 1_000) as u64
    } else {
        0
    };
    let raw_text = post_parts(&client, &api_key, &model, &parts, yt_sec, quota)?;
    let cleaned = strip_json_wrapping(&raw_text);

    Ok(GeminiPartCallOutcome {
        raw_json: stamp_identity(cleaned, req, &model, fps)?,
        model_used: model,
        used_file_api,
    })
}

fn free_model(requested: Option<&str>) -> VisionResult<String> {
    let model = requested
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            std::env::var("VISION_GEMINI_MODEL")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| DEFAULT_VISION_VIDEO_MODEL.to_owned());
    assert_free_vision_model(&model).map_err(|msg| VisionError::new("billing_blocked", msg))?;
    Ok(model)
}

fn check_quota(quota: &mut VisionQuotaState, now_sec: i64) -> VisionResult<()> {
    quota
        .can_call_api(now_sec)
        .map_err(|msg| VisionError::new("quota_exhausted", msg))
}

/// Envoie des morceaux (texte, images) au modèle gratuit et rend le JSON reçu avec le modèle.
pub(crate) fn generate_free_json(
    parts: Vec<Value>,
    policy: &VisionPolicy,
    quota: &mut VisionQuotaState,
) -> VisionResult<(String, String)> {
    if !policy.gemini_api_consent {
        return Err(VisionError::new(
            "consent_required",
            "Accord opt-in requis avant d'envoyer des images sur l'API Gemini gratuite (Paramètres / File Cloud).",
        ));
    }
    let model = free_model(None)?;
    check_quota(quota, now_ms() / 1_000)?;
    let raw = post_parts(&build_http_client()?, &read_api_key()?, &model, &parts, 0, quota)?;
    Ok((strip_json_wrapping(&raw).to_owned(), model))
}

/// Appel HTTP unique : reprise sur surcharge, quota tenu à jour, texte JSON de la réponse.
fn post_parts(
    client: &Client,
    api_key: &str,
    model: &str,
    parts: &[Value],
    youtube_sec: u64,
    quota: &mut VisionQuotaState,
) -> VisionResult<String> {
    let now_sec = now_ms() / 1_000;
    let url = format!("{GEMINI_V1BETA_BASE}/models/{model}:generateContent");
    let body = json!({
        "contents": [{ "parts": parts }],
        "generationConfig": {
            "responseMimeType": "application/json",
            "temperature": 0.2
        }
    });

    let reply = send_with_retry(
        &mut || {
            let resp = client
                .post(&url)
                .header("x-goog-api-key", api_key)
                .json(&body)
                .send()
                .map_err(|e| {
                    VisionError::new(
                        "network_error",
                        format!("Appel Gemini Vision échoué : {}", e.without_url()),
                    )
                })?;
            let status = resp.status().as_u16();
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<i64>().ok());
            Ok(HttpReply {
                status,
                retry_after,
                body: resp.text().unwrap_or_default(),
            })
        },
        &mut std::thread::sleep,
    )?;
    let HttpReply {
        status,
        retry_after,
        body: text_body,
    } = reply;

    if !(200..300).contains(&status) {
        quota.record_http_error(now_sec, status, retry_after, &text_body);
        quota.save_default();
        let code = if status == 429 {
            "quota_exhausted"
        } else {
            "gemini_http_error"
        };
        return Err(VisionError::new(
            code,
            format!(
                "Gemini Vision HTTP {status} : {}",
                text_body.chars().take(260).collect::<String>()
            ),
        ));
    }

    quota.record_success(now_sec, youtube_sec);
    quota.save_default();

    let envelope: Value = serde_json::from_str(&text_body)
        .map_err(|e| VisionError::new("parse_error", format!("Réponse Gemini illisible : {e}")))?;
    let raw_text = envelope
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| VisionError::new("parse_error", "Texte JSON absent de la réponse Gemini."))?;
    Ok(raw_text.to_owned())
}

struct HttpReply {
    status: u16,
    retry_after: Option<i64>,
    body: String,
}

/// Attentes avant de redemander la même passe quand Google répond « surchargé ».
const OVERLOAD_RETRY_WAITS: [Duration; 2] = [Duration::from_secs(10), Duration::from_secs(30)];

/// Vu en essai réel : le modèle gratuit répond souvent 503 pendant quelques secondes. Sans
/// reprise, la passe fine du Hook est perdue. Un 429 n'est jamais repris : il touche le quota.
fn send_with_retry(
    send: &mut dyn FnMut() -> VisionResult<HttpReply>,
    wait: &mut dyn FnMut(Duration),
) -> VisionResult<HttpReply> {
    let mut reply = send()?;
    for delay in OVERLOAD_RETRY_WAITS {
        if !matches!(reply.status, 500 | 503) {
            break;
        }
        wait(delay);
        reply = send()?;
    }
    Ok(reply)
}

/// Images lues par seconde : fin sur le Hook, 2 ips sur une plage courte, 1 ips au-delà.
fn sampling_fps(req: &GeminiPartCallRequest<'_>) -> f32 {
    let length_ms = req.range_end_ms - req.range_start_ms;
    match req.part_kind {
        PartKind::Hook => 5.0,
        PartKind::Slice => 2.0,
        PartKind::Global if length_ms > 0 && length_ms <= SLICE_MS => 2.0,
        PartKind::Global | PartKind::Synthesis => 1.0,
    }
}

/// Ce que le lanceur sait déjà (mission, vidéo, tranche, modèle) n'est pas laissé au modèle :
/// une faute de recopie ferait refuser un bon rapport.
fn stamp_identity(
    raw: &str,
    req: &GeminiPartCallRequest<'_>,
    model: &str,
    fps: f32,
) -> VisionResult<String> {
    let mut value: Value = serde_json::from_str(raw)
        .map_err(|e| VisionError::new("parse_error", format!("JSON de Gemini invalide : {e}")))?;
    let Some(part) = value.as_object_mut() else {
        return Err(VisionError::new("parse_error", "Gemini n'a pas renvoyé un objet JSON."));
    };
    part.insert("schemaVersion".to_owned(), json!(1));
    part.insert("missionId".to_owned(), json!(req.mission_id));
    part.insert("videoRef".to_owned(), json!(req.video.video_ref));
    part.insert("partKey".to_owned(), json!(req.part_key));
    part.insert("partKind".to_owned(), json!(req.part_kind.as_str()));
    if req.range_end_ms > req.range_start_ms {
        part.insert("rangeStartMs".to_owned(), json!(req.range_start_ms));
        part.insert("rangeEndMs".to_owned(), json!(req.range_end_ms));
    }
    part.remove("projectFolderId");
    part.remove("sourceFingerprint");
    if let Some(viewing) = part
        .entry("viewing")
        .or_insert_with(|| json!({}))
        .as_object_mut()
    {
        viewing.insert("model".to_owned(), json!(model));
        viewing.insert("fpsSampled".to_owned(), json!(fps));
    }
    serde_json::to_string(&value)
        .map_err(|e| VisionError::new("parse_error", format!("JSON de Gemini invalide : {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision_missions::contract::VisionReportPartPayload;

    #[test]
    fn an_overloaded_model_is_asked_again_but_a_quota_refusal_is_not() {
        let run = |statuses: &[u16]| {
            let mut replies = statuses.iter();
            let mut waits = Vec::new();
            let reply = send_with_retry(
                &mut || {
                    Ok(HttpReply {
                        status: *replies.next().expect("pas d'appel en trop"),
                        retry_after: None,
                        body: String::new(),
                    })
                },
                &mut |delay| waits.push(delay.as_secs()),
            )
            .unwrap();
            (reply.status, waits)
        };
        assert_eq!(run(&[503, 200]), (200, vec![10]));
        assert_eq!(run(&[503, 500, 503]), (503, vec![10, 30]));
        assert_eq!(run(&[429]), (429, vec![]));
        assert_eq!(run(&[200]), (200, vec![]));
    }

    #[test]
    fn known_identity_replaces_what_the_model_wrote() {
        let video: MissionVideoRef = serde_json::from_value(json!({
            "videoRef": "yt_a", "sourceKind": "youtube_public", "label": "A", "durationMs": 600_000
        }))
        .unwrap();
        let rubric = BuiltRubric { markdown: String::new(), sha256: String::new() };
        let mut req = GeminiPartCallRequest {
            mission_id: "vm_1",
            video: &video,
            part_key: "tranche-0240-0480",
            part_kind: PartKind::Slice,
            range_start_ms: 240_000,
            range_end_ms: 480_000,
            rubric: &rubric,
            model_override: None,
            feedback: None,
        };
        assert_eq!(sampling_fps(&req), 2.0);
        let raw = r#"{"missionId":"autre","videoRef":"x","partKind":"global","viewing":{"audioHeard":true}}"#;
        let stamped = stamp_identity(raw, &req, "gemini-3.8-flash", 2.0).unwrap();
        let part: VisionReportPartPayload = serde_json::from_str(&stamped).unwrap();
        assert_eq!((part.mission_id.as_str(), part.video_ref.as_str()), ("vm_1", "yt_a"));
        assert_eq!((part.range_start_ms, part.range_end_ms), (240_000, 480_000));
        assert_eq!(part.viewing.model, "gemini-3.8-flash");
        assert!(part.viewing.audio_heard);
        assert!(stamp_identity("{\"a\":", &req, "m", 1.0).is_err());
        req.part_kind = PartKind::Hook;
        assert_eq!(sampling_fps(&req), 5.0);
    }
}
