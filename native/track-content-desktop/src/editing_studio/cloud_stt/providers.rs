//! Connecteurs HTTP des trois moteurs STT gratuits.
//!
//! Construction des requêtes et lecture des réponses sont des fonctions pures, testées
//! hors-ligne. Seule [`transcribe_chunk`] touche le réseau.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value, json};

use super::keyring::CloudSttCredentials;
use super::quota::{RateLimitInfo, assert_free_stt_model};
use super::{CloudSttError, CloudSttErrorKind, CloudSttProviderKind, CloudSttWord};
use crate::editing_studio::auto_captions::{
    CaptionSegment, caption_char_budget, split_text_into_segments,
};

const GEMINI_INTERACTIONS_URL: &str =
    "https://generativelanguage.googleapis.com/v1beta/interactions";
const GROQ_TRANSCRIPTIONS_URL: &str = "https://api.groq.com/openai/v1/audio/transcriptions";
const CLOUDFLARE_API_BASE: &str = "https://api.cloudflare.com/client/v4/accounts";

const HTTP_TIMEOUT: Duration = Duration::from_secs(90);
/// Sous le plafond dur de 25 Mo de Groq.
const GROQ_MAX_UPLOAD_BYTES: usize = 24 * 1024 * 1024;
/// La diarisation Gemini exige moins de 15 min ; les tranches s'arrêtent à 12.
const GEMINI_MAX_DIARIZED_MS: i64 = 720_000;
/// Groq limite l'indication à 224 jetons.
const GROQ_PROMPT_MAX_CHARS: usize = 600;
/// Au-delà de ce silence, une nouvelle légende commence.
const NEW_CAPTION_GAP_US: i64 = 1_200_000;

/// Une tranche audio prête à partir.
pub struct ChunkRequest<'a> {
    pub audio: &'a [u8],
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub duration_ms: i64,
    pub language: &'a str,
    pub max_chars: usize,
    pub diarize: bool,
    pub vocabulary: &'a [String],
}

/// Résultat d'un appel. `rate` est absent si aucune réponse HTTP n'est arrivée.
pub struct ProviderCall {
    pub rate: Option<RateLimitInfo>,
    pub result: Result<Vec<CaptionSegment>, CloudSttError>,
}

/// Code de langue utilisable, ou `None` pour laisser le moteur détecter.
fn language_hint(language: &str) -> Option<&str> {
    let code = language.trim();
    let valid = (2..=12).contains(&code.len())
        && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (valid && !code.eq_ignore_ascii_case("auto")).then_some(code)
}

/// Code ISO-639-1 attendu par les moteurs Whisper (`fr-FR` devient `fr`).
fn whisper_language(language: &str) -> Option<String> {
    language_hint(language)
        .and_then(|code| code.split('-').next())
        .map(str::to_ascii_lowercase)
}

pub fn build_gemini_payload(req: &ChunkRequest<'_>) -> Value {
    // `verbatim` + `word` est imposé : `smart` supprime les horodatages, et l'absence de `word`
    // fait sauter la parole qui suit un long silence.
    let mut mode = json!({ "type": "verbatim", "timestamp_granularities": ["word"] });
    if req.diarize && req.duration_ms <= GEMINI_MAX_DIARIZED_MS {
        mode["diarization_mode"] = json!("speaker");
    }
    let mut config = json!({ "mode": mode });
    if let Some(code) = language_hint(req.language) {
        let bcp47 = match code.to_ascii_lowercase().as_str() {
            "fr" => "fr-FR",
            "en" => "en-US",
            _ => code,
        };
        config["language_codes"] = json!([bcp47]);
    }
    if !req.vocabulary.is_empty() {
        config["custom_vocabulary"] = json!(req.vocabulary);
    }
    json!({
        "model": CloudSttProviderKind::GeminiTranscribe1.free_model(),
        "input": [{
            "type": "audio",
            "data": BASE64.encode(req.audio),
            "mime_type": req.mime_type,
        }],
        "generation_config": { "transcription_config": config },
    })
}

/// Corps `multipart/form-data` (RFC 7578) sans la fonctionnalité `multipart` de reqwest.
pub fn build_groq_multipart_body(
    boundary: &str,
    filename: &str,
    mime_type: &str,
    audio_bytes: &[u8],
    model: &str,
    language: &str,
    prompt: Option<&str>,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(audio_bytes.len() + 2_048);
    let mut field = |name: &str, value: &str| {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    };
    field("model", model);
    field("response_format", "verbose_json");
    field("timestamp_granularities[]", "word");
    field("timestamp_granularities[]", "segment");
    field("temperature", "0");
    if let Some(code) = whisper_language(language) {
        field("language", &code);
    }
    if let Some(text) = prompt.map(str::trim).filter(|text| !text.is_empty()) {
        field("prompt", text);
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {mime_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(audio_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

pub fn build_cloudflare_payload(audio: &[u8], language: &str) -> Value {
    let mut payload = json!({ "audio": BASE64.encode(audio), "task": "transcribe" });
    if let Some(code) = whisper_language(language) {
        payload["language"] = json!(code);
    }
    payload
}

/// Regroupe des mots horodatés en légendes : longueur maximale, long silence, fin de phrase ou
/// changement de locuteur.
pub fn group_words_into_segments(words: &[CloudSttWord], max_chars: usize) -> Vec<CaptionSegment> {
    let budget = caption_char_budget(max_chars);
    let mut segments: Vec<CaptionSegment> = Vec::new();
    let mut speaker: Option<&str> = None;
    for word in words {
        let text = word.text.trim();
        if text.is_empty() || word.end_us < word.start_us {
            continue;
        }
        let punctuation_only = !text.chars().any(char::is_alphanumeric);
        if let Some(current) = segments.last_mut() {
            let length = current.text.chars().count();
            let sentence_done =
                current.text.ends_with(['.', '?', '!', '…']) && length >= budget / 3;
            let starts_new = !punctuation_only
                && (length + 1 + text.chars().count() > budget
                    || word.start_us - current.end_us >= NEW_CAPTION_GAP_US
                    || word.speaker.as_deref() != speaker
                    || sentence_done);
            if !starts_new {
                if !(punctuation_only && text.starts_with([',', '.', '…', ')'])) {
                    current.text.push(' ');
                }
                current.text.push_str(text);
                current.end_us = current.end_us.max(word.end_us);
                continue;
            }
        }
        speaker = word.speaker.as_deref();
        segments.push(CaptionSegment {
            start_us: word.start_us,
            end_us: word.end_us,
            text: text.to_owned(),
        });
    }
    segments
}

/// Secondes données en nombre (`1.25`) ou en texte (`"1.25s"`), converties en microsecondes.
fn seconds_to_us(value: Option<&Value>) -> Option<i64> {
    let seconds = match value? {
        Value::Number(number) => number.as_f64()?,
        Value::String(raw) => raw.trim().trim_end_matches('s').parse().ok()?,
        _ => return None,
    };
    (seconds.is_finite() && seconds >= 0.0).then(|| (seconds * 1_000_000.0).round() as i64)
}

/// Mots `{word, start, end}` des moteurs Whisper.
fn whisper_words(value: Option<&Value>) -> Vec<CloudSttWord> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(CloudSttWord {
                text: item.get("word")?.as_str()?.trim().to_owned(),
                start_us: seconds_to_us(item.get("start"))?,
                end_us: seconds_to_us(item.get("end"))?,
                speaker: None,
            })
        })
        .collect()
}

/// Segments `{start, end, text}`, découpés sur leurs mots quand ils sont fournis.
fn timed_segments(items: &[Value], max_chars: usize) -> Vec<CaptionSegment> {
    let mut out = Vec::new();
    for item in items {
        let (Some(start_us), Some(end_us), Some(text)) = (
            seconds_to_us(item.get("start")),
            seconds_to_us(item.get("end")),
            item.get("text").and_then(Value::as_str),
        ) else {
            continue;
        };
        let words = whisper_words(item.get("words"));
        if !words.is_empty() && text.trim().chars().count() > caption_char_budget(max_chars) {
            out.extend(group_words_into_segments(&words, max_chars));
        } else {
            split_text_into_segments(start_us, end_us, text, max_chars, &mut out);
        }
    }
    out
}

fn collect_word_info(value: &Value, words: &mut Vec<CloudSttWord>) {
    match value {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("word_info") {
                if let (Some(text), Some(start_us), Some(end_us)) = (
                    map.get("text").and_then(Value::as_str),
                    seconds_to_us(map.get("start_offset")),
                    seconds_to_us(map.get("end_offset")),
                ) {
                    words.push(CloudSttWord {
                        text: text.to_owned(),
                        start_us,
                        end_us,
                        speaker: map.get("speaker").and_then(Value::as_str).map(str::to_owned),
                    });
                }
                return;
            }
            map.values().for_each(|child| collect_word_info(child, words));
        }
        Value::Array(items) => items.iter().for_each(|child| collect_word_info(child, words)),
        _ => {}
    }
}

fn contains_spoken_text(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().any(|(key, child)| {
            (matches!(key.as_str(), "text" | "output_text")
                && child.as_str().is_some_and(|text| !text.trim().is_empty()))
                || contains_spoken_text(child)
        }),
        Value::Array(items) => items.iter().any(contains_spoken_text),
        _ => false,
    }
}

/// Une réponse sans parole rend une liste vide. Un texte sans horodatage est refusé : poser des
/// légendes à des instants inventés serait pire que passer au moteur suivant.
pub fn parse_gemini_transcribe_response(
    val: &Value,
    max_chars: usize,
) -> Result<Vec<CaptionSegment>, String> {
    if let Some(status) = val.get("status").and_then(Value::as_str)
        && status != "completed"
    {
        return Err(format!("transcription Gemini non terminée (statut {status})"));
    }
    let Some(content) = ["steps", "outputs", "segments"]
        .into_iter()
        .find_map(|key| val.get(key).filter(|value| value.is_array()))
    else {
        return Err("réponse Gemini sans transcription reconnue".to_owned());
    };
    let mut words = Vec::new();
    collect_word_info(content, &mut words);
    if !words.is_empty() {
        return Ok(group_words_into_segments(&words, max_chars));
    }
    let segments = timed_segments(content.as_array().map_or(&[][..], Vec::as_slice), max_chars);
    if segments.is_empty() && contains_spoken_text(content) {
        return Err("texte Gemini reçu sans horodatage exploitable".to_owned());
    }
    Ok(segments)
}

/// Les mots Whisper arrivent souvent sans ponctuation : elle est reprise des segments quand les
/// deux listes se correspondent mot à mot.
fn restore_punctuation(words: &mut [CloudSttWord], segments: &[Value]) {
    let mut tokens: Vec<String> = Vec::new();
    for token in segments
        .iter()
        .filter_map(|segment| segment.get("text").and_then(Value::as_str))
        .flat_map(str::split_whitespace)
    {
        match tokens.last_mut() {
            Some(last) if !token.chars().any(char::is_alphanumeric) => {
                last.push(' ');
                last.push_str(token);
            }
            _ => tokens.push(token.to_owned()),
        }
    }
    let letters = |text: &str| -> String {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    if tokens.len() == words.len() {
        for (word, token) in words.iter_mut().zip(tokens) {
            if letters(&word.text) == letters(&token) {
                word.text = token;
            }
        }
    }
}

pub fn parse_groq_verbose_json(
    val: &Value,
    max_chars: usize,
) -> Result<Vec<CaptionSegment>, String> {
    let raw_segments = val
        .get("segments")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut words = whisper_words(val.get("words"));
    let segments = if words.is_empty() {
        timed_segments(raw_segments, max_chars)
    } else {
        restore_punctuation(&mut words, raw_segments);
        group_words_into_segments(&words, max_chars)
    };
    match val.get("text").and_then(Value::as_str) {
        _ if !segments.is_empty() => Ok(segments),
        Some(text) if text.trim().is_empty() => Ok(segments),
        Some(_) => Err("texte Groq reçu sans horodatage exploitable".to_owned()),
        None => Err("réponse Groq sans transcription reconnue".to_owned()),
    }
}

fn vtt_timestamp_us(raw: &str) -> Option<i64> {
    let seconds = raw
        .trim()
        .replace(',', ".")
        .split(':')
        .try_fold(0.0f64, |total, part| {
            part.parse::<f64>().ok().map(|value| total * 60.0 + value)
        })?;
    seconds_to_us(Some(&json!(seconds)))
}

fn parse_vtt(vtt: &str, max_chars: usize) -> Vec<CaptionSegment> {
    let mut out = Vec::new();
    for block in vtt.replace("\r\n", "\n").split("\n\n") {
        let mut lines = block.lines().skip_while(|line| !line.contains("-->"));
        let Some((start, end)) = lines.next().and_then(|line| line.split_once("-->")) else {
            continue;
        };
        let end = end.split_whitespace().next().unwrap_or_default();
        if let (Some(start_us), Some(end_us)) = (vtt_timestamp_us(start), vtt_timestamp_us(end)) {
            let text = lines.collect::<Vec<_>>().join(" ");
            split_text_into_segments(start_us, end_us, &text, max_chars, &mut out);
        }
    }
    out
}

pub fn parse_cloudflare_whisper_json(
    val: &Value,
    max_chars: usize,
) -> Result<Vec<CaptionSegment>, String> {
    if val.get("success").and_then(Value::as_bool) == Some(false) {
        return Err("Cloudflare signale un échec de transcription".to_owned());
    }
    let result = val.get("result").unwrap_or(val);
    let mut segments = result
        .get("segments")
        .and_then(Value::as_array)
        .map(|items| timed_segments(items, max_chars))
        .unwrap_or_default();
    if segments.is_empty()
        && let Some(vtt) = result.get("vtt").and_then(Value::as_str)
    {
        segments = parse_vtt(vtt, max_chars);
    }
    let Some(text) = result.get("text").and_then(Value::as_str) else {
        return if segments.is_empty() {
            Err("réponse Cloudflare sans transcription reconnue".to_owned())
        } else {
            Ok(segments)
        };
    };
    if segments.is_empty() && !text.trim().is_empty() {
        let duration_us = seconds_to_us(result.pointer("/transcription_info/duration"))
            .filter(|duration| *duration > 0)
            .ok_or("texte Cloudflare reçu sans horodatage exploitable")?;
        split_text_into_segments(0, duration_us, text, max_chars, &mut segments);
    }
    Ok(segments)
}

/// Traduit une erreur HTTP. Le code 429 passe avant la recherche de mots liés à la facturation :
/// les messages de quota gratuit invitent eux aussi à passer à une offre payante.
pub fn classify_http_error(
    provider: CloudSttProviderKind,
    status: u16,
    body: &str,
    secrets: &[&str],
) -> CloudSttError {
    let lower = body.to_ascii_lowercase();
    let mentions_billing = ["billing", "paid tier", "credit card", "payment"]
        .iter()
        .any(|needle| lower.contains(needle));
    if status == 402 || (matches!(status, 400 | 403) && mentions_billing) {
        return CloudSttError::new(
            CloudSttErrorKind::BillingRequired,
            format!(
                "BILLING_REQUIRED_BLOCKED: {} exige un compte facturé (HTTP {status}). Aucun paiement n'est autorisé.",
                provider.label()
            ),
        );
    }
    let message = match status {
        429 => "quota gratuit atteint (HTTP 429)".to_owned(),
        401 | 403 => format!("clé refusée (HTTP {status}) ; vérifiez-la dans « Clés Cloud 0 € »"),
        _ => {
            let mut detail: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
            for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
                detail = detail.replace(secret, "****");
            }
            let detail: String = detail.chars().take(240).collect();
            format!("erreur HTTP {status} : {detail}")
        }
    };
    CloudSttError::new(CloudSttErrorKind::Unavailable, message)
}

fn send(
    provider: CloudSttProviderKind,
    request: reqwest::blocking::RequestBuilder,
    secrets: &[&str],
    max_chars: usize,
) -> ProviderCall {
    let failed = |rate, message: String| ProviderCall {
        rate,
        result: Err(CloudSttError::new(CloudSttErrorKind::Unavailable, message)),
    };
    let response = match request.send() {
        Ok(response) => response,
        // `without_url` : l'adresse Cloudflare contient l'identifiant de compte.
        Err(error) => return failed(None, format!("appel réseau échoué : {}", error.without_url())),
    };
    let status = response.status().as_u16();
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
    };
    let mut rate = RateLimitInfo::from_header_values(
        status,
        header("x-ratelimit-remaining-requests"),
        header("retry-after"),
    );
    let body = match response.text() {
        Ok(body) => body,
        Err(error) => {
            return failed(
                Some(rate),
                format!("réponse interrompue : {}", error.without_url()),
            );
        }
    };
    if !(200..300).contains(&status) {
        rate.daily_allocation_exhausted = status == 429 && body.contains("daily free allocation");
        return ProviderCall {
            rate: Some(rate),
            result: Err(classify_http_error(provider, status, &body, secrets)),
        };
    }
    let parsed = serde_json::from_str::<Value>(&body)
        .map_err(|error| format!("JSON invalide : {error}"))
        .and_then(|value| match provider {
            CloudSttProviderKind::GeminiTranscribe1 => {
                parse_gemini_transcribe_response(&value, max_chars)
            }
            CloudSttProviderKind::GroqWhisperTurbo => parse_groq_verbose_json(&value, max_chars),
            CloudSttProviderKind::CloudflareWhisperTurbo => {
                parse_cloudflare_whisper_json(&value, max_chars)
            }
        })
        .map_err(|message| CloudSttError::new(CloudSttErrorKind::Unavailable, message));
    ProviderCall {
        rate: Some(rate),
        result: parsed,
    }
}

/// Transcrit une tranche. Point d'entrée réseau unique du module.
pub fn transcribe_chunk(credentials: &CloudSttCredentials, req: &ChunkRequest<'_>) -> ProviderCall {
    let refused = |kind, message: String| ProviderCall {
        rate: None,
        result: Err(CloudSttError::new(kind, message)),
    };
    let provider = credentials.provider();
    let model = provider.free_model();
    if let Err(message) = assert_free_stt_model(provider, model) {
        return refused(CloudSttErrorKind::BillingRequired, message);
    }
    let client = match reqwest::blocking::Client::builder()
        .timeout(HTTP_TIMEOUT)
        .build()
    {
        Ok(client) => client,
        Err(error) => {
            return refused(
                CloudSttErrorKind::Unavailable,
                format!("client HTTP indisponible : {error}"),
            );
        }
    };
    match credentials {
        CloudSttCredentials::Gemini { api_key } => send(
            provider,
            client
                .post(GEMINI_INTERACTIONS_URL)
                .header("x-goog-api-key", api_key)
                .json(&build_gemini_payload(req)),
            &[api_key],
            req.max_chars,
        ),
        CloudSttCredentials::Groq { api_key } => {
            if req.audio.len() >= GROQ_MAX_UPLOAD_BYTES {
                return refused(
                    CloudSttErrorKind::Unavailable,
                    "tranche audio au-delà de 24 Mio".to_owned(),
                );
            }
            let boundary = format!("----TrackContent{}", uuid::Uuid::new_v4().simple());
            let prompt: String = req
                .vocabulary
                .join(", ")
                .chars()
                .take(GROQ_PROMPT_MAX_CHARS)
                .collect();
            let body = build_groq_multipart_body(
                &boundary,
                req.file_name,
                req.mime_type,
                req.audio,
                model,
                req.language,
                Some(&prompt),
            );
            send(
                provider,
                client
                    .post(GROQ_TRANSCRIPTIONS_URL)
                    .bearer_auth(api_key)
                    .header(
                        "Content-Type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(body),
                &[api_key],
                req.max_chars,
            )
        }
        CloudSttCredentials::Cloudflare {
            account_id,
            api_token,
        } => send(
            provider,
            client
                .post(format!("{CLOUDFLARE_API_BASE}/{account_id}/ai/run/{model}"))
                .bearer_auth(api_token)
                .json(&build_cloudflare_payload(req.audio, req.language)),
            &[api_token, account_id],
            req.max_chars,
        ),
    }
}
