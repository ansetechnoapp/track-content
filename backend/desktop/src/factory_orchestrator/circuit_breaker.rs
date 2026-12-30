//! Disjoncteurs globaux (Circuit Breakers) par infrastructure + coupe-circuit boucle identique.
//!
//! Couvre :
//! - Fournisseurs CLI (`claude_code`, `codex_cli`, `antigravity_cli`) sur pannes réseau/5xx/quota ;
//! - YouTube Data API v3 (`10 000 u./j` globaux, `2 050 u./vidéo` -> max 4 uploads complets/j) ;
//! - Gemini Free Tier (`300 req/j` partagés entre `voice_studio` et `cloud_stt`) ;
//! - Navigateur CEF (`cef_crash` / `surface.lock`) ;
//! - Boucle d'erreur identique `(project_id, step_key, error_code, measured)` : coupe dès 2 hits.

use crate::dispatch_supervisor::now_ms;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const YOUTUBE_DAILY_QUOTA_UNITS: u32 = 10_000;
pub const YOUTUBE_FULL_UPLOAD_COST_UNITS: u32 = 2_050; // 1600 video + 50 thumb + 400 captions
pub const GEMINI_FREE_DAILY_REQ_LIMIT: u32 = 300;
const BREAKER_THRESHOLD: u32 = 2;
const DEFAULT_BREAKER_OPEN_MS: i64 = 15 * 60 * 1_000; // 15 min
const MAX_BREAKER_OPEN_MS: i64 = 60 * 60 * 1_000; // 60 min

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakerEntry {
    pub scope_key: String,
    pub consecutive_failures: u32,
    pub open_until_ms: i64,
    pub last_reason: String,
}

struct BreakerState {
    entries: HashMap<String, BreakerEntry>,
    error_loop_counts: HashMap<String, (u32, i64)>,
}

impl BreakerState {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            error_loop_counts: HashMap::new(),
        }
    }
}

static GLOBAL_BREAKERS: OnceLock<Mutex<BreakerState>> = OnceLock::new();

fn breakers() -> &'static Mutex<BreakerState> {
    GLOBAL_BREAKERS.get_or_init(|| Mutex::new(BreakerState::new()))
}

pub fn check_open_until(scope_key: &str, now: i64) -> Option<(i64, String)> {
    let guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.entries.get(scope_key).and_then(|entry| {
        if entry.open_until_ms > now {
            Some((entry.open_until_ms, entry.last_reason.clone()))
        } else {
            None
        }
    })
}

pub fn record_success(scope_key: &str) {
    let mut guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.entries.remove(scope_key);
}

/// Enregistre un échec d'infrastructure : ouvre le disjoncteur à partir de 2 échecs consécutifs
/// (ou immédiatement si `open_immediately == true`, ex. `quota_exhausted` / `403`).
pub fn record_failure(
    scope_key: &str,
    reason: &str,
    open_immediately: bool,
    cooldown_override_ms: Option<i64>,
    now: i64,
) -> Option<i64> {
    let mut guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let entry = guard
        .entries
        .entry(scope_key.to_owned())
        .or_insert_with(|| BreakerEntry {
            scope_key: scope_key.to_owned(),
            consecutive_failures: 0,
            open_until_ms: 0,
            last_reason: String::new(),
        });
    entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
    entry.last_reason = reason.chars().take(240).collect();

    if open_immediately || entry.consecutive_failures >= BREAKER_THRESHOLD {
        let exponent = entry.consecutive_failures.saturating_sub(BREAKER_THRESHOLD).min(3);
        let backoff = cooldown_override_ms
            .unwrap_or_else(|| DEFAULT_BREAKER_OPEN_MS.saturating_mul(1_i64 << exponent))
            .clamp(60_000, MAX_BREAKER_OPEN_MS);
        let until = now.saturating_add(backoff);
        entry.open_until_ms = entry.open_until_ms.max(until);
        Some(entry.open_until_ms)
    } else {
        None
    }
}

pub fn snapshot_active_breakers() -> Vec<BreakerEntry> {
    let now = now_ms();
    let guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard
        .entries
        .values()
        .filter(|e| e.open_until_ms > now)
        .cloned()
        .collect()
}

/// Détecte une boucle d'erreur identique `(project_id, step_key, error_code, measured_summary)` :
/// retourne `true` (coupe-circuit immédiat vers ◆) dès la 2e occurrence identique.
pub fn record_step_error_fingerprint(
    project_id: &str,
    step_key: &str,
    error_code: &str,
    measured: &str,
) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(project_id.trim().as_bytes());
    hasher.update(b"|");
    hasher.update(step_key.trim().as_bytes());
    hasher.update(b"|");
    hasher.update(error_code.trim().as_bytes());
    hasher.update(b"|");
    hasher.update(measured.trim().as_bytes());
    let key = format!("{:x}", hasher.finalize());

    let now = now_ms();
    let mut guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Purger les entrées vieilles de plus de 2 h.
    guard
        .error_loop_counts
        .retain(|_, (_, ts)| now.saturating_sub(*ts) < 2 * 60 * 60 * 1_000);
    let entry = guard.error_loop_counts.entry(key).or_insert((0, now));
    entry.0 = entry.0.saturating_add(1);
    entry.1 = now;
    entry.0 >= 2
}

pub fn clear_step_error_fingerprints() {
    let mut guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.error_loop_counts.clear();
}

#[cfg(test)]
pub fn reset_all_for_tests() {
    let mut guard = breakers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.entries.clear();
    guard.error_loop_counts.clear();
}
