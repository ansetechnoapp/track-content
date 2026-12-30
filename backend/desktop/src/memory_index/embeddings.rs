//! Embeddings HTTP 0 € Cloudflare Workers AI (`@cf/baai/bge-m3`, 1024 dims, FR/EN)
//! avec sous-plafond strict `100 Neurons/j` + encodage BLOB `f32` et cosinus Rust pur.
//!
//! Zéro crate ML C++/ONNX, 0 Mo RAM local. Repli transparent 100 % FTS5 si hors-ligne
//! ou si la clé Cloudflare n'est pas configurée.

use crate::editing_studio::asset_vault::manifest::write_json_atomic;
use crate::editing_studio::cloud_stt::CloudSttProviderKind;
use crate::editing_studio::cloud_stt::keyring::{CloudSttCredentials, resolve_credentials};
use crate::editing_studio::cloud_stt::quota::utc_day;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CF_BGE_M3_MODEL: &str = "@cf/baai/bge-m3";
pub const CF_BGE_M3_DIM: usize = 1024;
/// Sous-plafond dédié mémoire sur les 10 000 Neurons/j gratuits (ne touche jamais aux 3 000 STT).
pub const EMBED_DAILY_NEURONS_CAP: f64 = 100.0;
const ESTIMATED_NEURONS_PER_1K_TOKENS: f64 = 0.25;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct EmbedQuotaState {
    utc_day: String,
    neurons_used: f64,
    texts_embedded: u64,
}

fn now_epoch_sec() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn quota_file_path() -> Option<PathBuf> {
    crate::desktop_data::root()
        .ok()
        .map(|r| r.join("editing-studio").join("memory-embed-quota.json"))
}

pub fn read_embed_neurons_used_today() -> f64 {
    let Some(path) = quota_file_path() else {
        return 0.0;
    };
    let state: EmbedQuotaState = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let today = utc_day(now_epoch_sec());
    if state.utc_day != today {
        0.0
    } else {
        (state.neurons_used * 100.0).round() / 100.0
    }
}

fn record_embed_neurons(delta: f64, count: u64) {
    let Some(path) = quota_file_path() else {
        return;
    };
    let today = utc_day(now_epoch_sec());
    let mut state: EmbedQuotaState = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if state.utc_day != today {
        state = EmbedQuotaState {
            utc_day: today,
            neurons_used: 0.0,
            texts_embedded: 0,
        };
    }
    state.neurons_used += delta.max(0.0);
    state.texts_embedded = state.texts_embedded.saturating_add(count);
    let _ = write_json_atomic(&path, &state);
}

pub fn l2_norm(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

pub fn encode_f32_vec(v: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 4);
    for &x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

pub fn decode_f32_vec(blob: &[u8]) -> Option<Vec<f32>> {
    if blob.is_empty() || !blob.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(blob.len() / 4);
    for chunk in blob.chunks_exact(4) {
        out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Some(out)
}

/// Similarité cosinus exacte en Rust pur entre deux vecteurs de même dimension.
pub fn cosine_similarity(a: &[f32], norm_a: f32, b: &[f32], norm_b: f32) -> f32 {
    if a.len() != b.len() || norm_a <= 1e-8 || norm_b <= 1e-8 {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    (dot / (norm_a * norm_b)).clamp(-1.0, 1.0)
}

/// Appelle Cloudflare Workers AI `@cf/baai/bge-m3` en lot (100 % 0 € dans le sous-budget 100 Neurons/j).
pub fn embed_texts_cloudflare(texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let used = read_embed_neurons_used_today();
    let est_tokens: usize = texts.iter().map(|t| (t.len() / 4).max(16)).sum();
    let est_neurons = ((est_tokens as f64) / 1_000.0) * ESTIMATED_NEURONS_PER_1K_TOKENS;
    if used + est_neurons > EMBED_DAILY_NEURONS_CAP {
        return Err(format!(
            "Sous-plafond embeddings Cloudflare atteint ({used:.2}/{EMBED_DAILY_NEURONS_CAP} Neurons/j) : repli FTS5 actif."
        ));
    }

    let Some(CloudSttCredentials::Cloudflare {
        account_id,
        api_token,
    }) = resolve_credentials(CloudSttProviderKind::CloudflareWhisperTurbo)
    else {
        return Err("Identifiants Cloudflare Workers AI non configurés (repli FTS5 actif).".to_owned());
    };

    let url = format!(
        "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/{CF_BGE_M3_MODEL}"
    );
    let truncated: Vec<String> = texts
        .iter()
        .map(|t| t.chars().take(1_500).collect::<String>())
        .collect();

    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .https_only(true)
        .user_agent("TrackContentDesktop")
        .build()
        .map_err(|e| format!("Client HTTP Cloudflare embeddings : {e}"))?;

    let resp = client
        .post(&url)
        .bearer_auth(&api_token)
        .json(&json!({ "text": truncated }))
        .send()
        .map_err(|e| format!("Cloudflare Workers AI injoignable : {}", e.without_url()))?;

    let status = resp.status().as_u16();
    let body: Value = resp
        .json()
        .map_err(|e| format!("Réponse JSON Cloudflare embeddings invalide : {e}"))?;
    if !(200..300).contains(&status) {
        return Err(format!("Cloudflare Workers AI refusé (HTTP {status})."));
    }

    let data = body
        .pointer("/result/data")
        .and_then(Value::as_array)
        .ok_or_else(|| "Champ result.data absent de la réponse @cf/baai/bge-m3.".to_owned())?;

    let mut vectors = Vec::with_capacity(data.len());
    for row in data {
        let Some(arr) = row.as_array() else {
            return Err("Format de vecteur Cloudflare inattendu.".to_owned());
        };
        let vec_f32: Vec<f32> = arr
            .iter()
            .filter_map(|v| v.as_f64().map(|x| x as f32))
            .collect();
        if vec_f32.is_empty() {
            return Err("Vecteur Cloudflare vide.".to_owned());
        }
        vectors.push(vec_f32);
    }

    record_embed_neurons(est_neurons.max(0.01), vectors.len() as u64);
    Ok(vectors)
}

/// Synchronise un lot borné de documents actifs sans vecteur dans `memory_index.db`.
pub fn sync_missing_vectors_batch(
    store: &mut super::store::MemoryIndexStore,
    batch_limit: usize,
) -> Result<usize, String> {
    let pending = store.list_docs_missing_vectors(CF_BGE_M3_MODEL, batch_limit.clamp(1, 32))?;
    if pending.is_empty() {
        return Ok(0);
    }
    let texts: Vec<String> = pending.iter().map(|(_, text)| text.clone()).collect();
    let vectors = embed_texts_cloudflare(&texts)?;
    let mut saved = 0usize;
    for ((doc_id, _), vec_f32) in pending.into_iter().zip(vectors.into_iter()) {
        if store.save_vector(&doc_id, 0, CF_BGE_M3_MODEL, &vec_f32).is_ok() {
            saved += 1;
        }
    }
    Ok(saved)
}
