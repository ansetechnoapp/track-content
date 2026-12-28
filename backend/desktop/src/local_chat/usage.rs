//! Suivi précis des quotas d'abonnements CLI, de la fenêtre de contexte active
//! et de la logique de relais de secours (Lots Q1 & Q2).
//!
//! Règles terrain Windows validées (0 nouvelle crate, 0 secret loggé/réécrit) :
//! - Codex (`codex-cli`) : `input_tokens` inclut DÉJÀ `cached_input_tokens` (zéro double-comptage),
//!   plafond lu depuis `model_context_window` puis `~/.codex/models_cache.json` (`272 000`),
//!   scan passif uniquement sur `.jsonl` non compressés (jamais `.zst` ni `thread_history_1.sqlite` 4,5 Go).
//! - Claude Code : contexte actif = `input + cache_read + cache_creation` (dédoublonné),
//!   plafond dynamique `200k` -> `1M` si `[1m]` ou contexte > `200 000`.
//!   Par défaut : comptabilité locale (`Estimé local` via `~/.claude/projects/**/*.jsonl` + `local_chat.db`).
//!   Sonde OAuth HTTP strictement opt-in, lecture seule sans jamais rafraîchir ni écrire `.credentials.json`.
//! - Antigravity (`agy.exe 1.5.2`) : zéro polling (aucune commande quota, `models` prend 10,1 s),
//!   compteur local honnête + cooldown sur erreur de limite.

use super::providers::{
    ALL_PROVIDER_IDS, PROVIDER_ANTIGRAVITY, PROVIDER_CLAUDE, PROVIDER_CODEX,
    default_model_id_for, probe_all_fast, provider_display_label,
    read_codex_model_context_window, user_home_dir,
};
use super::store::{LocalChatStore, now_ms};
use crate::editing_studio::cloud_stt::quota::{CloudSttQuotaStore, now_epoch_sec};
use crate::editing_studio::frame_studio::creative_quota::{
    CLOUDINARY_MONTHLY_TX_BUDGET, CreativePaths, IMAGEKIT_MONTHLY_UNITS_LIMIT, POOF_MONTHLY_LIMIT,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const WINDOW_5H_MS: i64 = 5 * 60 * 60 * 1_000;
pub const WINDOW_7D_MS: i64 = 7 * 24 * 60 * 60 * 1_000;
const CLAUDE_OAUTH_COOLDOWN_MS: i64 = 5 * 60 * 1_000;
const CLAUDE_LOCAL_CACHE_TTL_MS: i64 = 60_000;
const MAX_CLAUDE_SCAN_BYTES: usize = 16 * 1024 * 1024;

type ClaudeLocalWindowStats = (u64, u64, usize, usize);
static CLAUDE_LOCAL_CACHE: OnceLock<Mutex<Option<(i64, ClaudeLocalWindowStats)>>> = OnceLock::new();
const DEFAULT_QUOTA_COOLDOWN_SEC: i64 = 15 * 60;
const TRANSIENT_RATE_COOLDOWN_SEC: i64 = 90;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindowSnapshot {
    pub label: String,
    pub window_minutes: u64,
    pub used_percent: Option<f64>,
    pub resets_at_ms: Option<i64>,
    pub pace_percent: Option<f64>,
    pub source: String,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderQuotaSnapshot {
    pub provider_id: String,
    pub label: String,
    pub account_slot: String,
    pub ready: bool,
    /// `"server"` | `"local_estimated"` | `"unavailable"`
    pub provenance: String,
    pub provenance_label: String,
    pub primary: Option<QuotaWindowSnapshot>,
    pub secondary: Option<QuotaWindowSnapshot>,
    pub local_5h_tokens: u64,
    pub local_7d_tokens: u64,
    pub local_5h_turns: usize,
    pub local_7d_turns: usize,
    pub cooldown_until_ms: Option<i64>,
    pub updated_at_ms: i64,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadContextSnapshot {
    pub thread_id: String,
    pub provider_id: String,
    pub model_id: String,
    pub active_context_tokens: u64,
    pub context_window_max: u64,
    pub used_percent: f64,
    pub cache_read_tokens: u64,
    pub cache_hit_percent: Option<f64>,
    pub session_total_tokens: u64,
    pub turns_counted: u32,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FallbackPolicy {
    /// `"ask"` (défaut sûr) | `"auto"` (Conseil ou Studio sans outil déjà exécuté)
    pub mode: String,
    pub order: Vec<String>,
    /// Opt-in strict pour la sonde HTTP OAuth lecture seule Claude (false par défaut).
    pub allow_claude_oauth_probe: bool,
}

impl Default for FallbackPolicy {
    fn default() -> Self {
        Self {
            mode: "ask".to_owned(),
            order: vec![
                PROVIDER_CLAUDE.to_owned(),
                PROVIDER_CODEX.to_owned(),
                PROVIDER_ANTIGRAVITY.to_owned(),
            ],
            allow_claude_oauth_probe: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamUsageDelta {
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
    pub output_tokens: u64,
    pub reasoning_tokens: u64,
    pub context_window_max: Option<u64>,
    pub primary_limit: Option<QuotaWindowSnapshot>,
    pub secondary_limit: Option<QuotaWindowSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuotaErrorClassification {
    pub kind: &'static str,
    pub resets_at_text: Option<String>,
    pub cooldown_sec: i64,
}

pub fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Calcule le pourcentage du temps déjà écoulé dans la fenêtre courante (repère vertical *pace*).
pub fn compute_pace_percent(
    window_minutes: u64,
    resets_at_ms: Option<i64>,
    now: i64,
) -> Option<f64> {
    let reset = resets_at_ms?;
    let window_ms = (window_minutes as i64).saturating_mul(60_000);
    if window_ms <= 0 {
        return None;
    }
    let remaining = (reset - now).clamp(0, window_ms);
    let elapsed = window_ms - remaining;
    Some(round1(((elapsed as f64) / (window_ms as f64) * 100.0).clamp(0.0, 100.0)))
}

/// Calcule le nombre exact de tokens actifs dans la fenêtre de contexte et le taux de cache.
/// - Codex : `input_tokens` inclut DÉJÀ `cached_input_tokens` (ne JAMAIS additionner les deux !).
/// - Claude : `input_tokens` exclut le cache (`input + cache_read + cache_creation`).
pub fn compute_active_context(
    provider_id: &str,
    model_id: &str,
    delta: &StreamUsageDelta,
) -> (u64, u64, Option<f64>) {
    let (active, cache_read) = match provider_id {
        PROVIDER_CODEX => {
            let active = delta.input_tokens.max(delta.cache_read_tokens);
            (active, delta.cache_read_tokens.min(active))
        }
        PROVIDER_CLAUDE => {
            let active = delta
                .input_tokens
                .saturating_add(delta.cache_read_tokens)
                .saturating_add(delta.cache_creation_tokens);
            (active, delta.cache_read_tokens.min(active))
        }
        _ => {
            let active = delta
                .input_tokens
                .saturating_add(delta.cache_creation_tokens)
                .max(delta.cache_read_tokens);
            (active, delta.cache_read_tokens.min(active))
        }
    };

    let window_max = resolve_context_window_max(
        provider_id,
        model_id,
        delta.context_window_max,
        active,
    );
    let cache_hit = (active > 0 && cache_read > 0)
        .then(|| round1(((cache_read as f64) / (active as f64) * 100.0).clamp(0.0, 100.0)));
    (active, window_max, cache_hit)
}

pub fn resolve_context_window_max(
    provider_id: &str,
    model_id: &str,
    reported_window: Option<u64>,
    observed_active_tokens: u64,
) -> u64 {
    if let Some(w) = reported_window.filter(|v| *v >= 16_000) {
        return w.max(observed_active_tokens);
    }
    match provider_id {
        PROVIDER_CODEX => read_codex_model_context_window(model_id)
            .unwrap_or(272_000)
            .max(observed_active_tokens),
        PROVIDER_CLAUDE => {
            let low = model_id.to_ascii_lowercase();
            if low.contains("[1m]") || low.contains("1m") || observed_active_tokens > 200_000 {
                1_000_000u64.max(observed_active_tokens)
            } else {
                200_000
            }
        }
        PROVIDER_ANTIGRAVITY => 1_000_000u64.max(observed_active_tokens),
        _ => 200_000u64.max(observed_active_tokens),
    }
}

fn parse_epoch_ms(val: &Value) -> Option<i64> {
    if let Some(n) = val.as_i64() {
        // Distingue secondes Unix (~1.7e9) vs millisecondes (~1.7e12).
        return Some(if n < 10_000_000_000 { n * 1_000 } else { n });
    }
    if let Some(f) = val.as_f64()
        && f.is_finite()
        && f > 0.0
    {
        let n = f.round() as i64;
        return Some(if n < 10_000_000_000 { n * 1_000 } else { n });
    }
    if let Some(s) = val.as_str()
        && let Ok(dt) = time::OffsetDateTime::parse(
            s.trim(),
            &time::format_description::well_known::Rfc3339,
        )
    {
        return Some((dt.unix_timestamp_nanos() / 1_000_000) as i64);
    }
    None
}

fn parse_rate_limit_window(
    obj: &Value,
    default_label: &str,
    default_minutes: u64,
    now: i64,
) -> Option<QuotaWindowSnapshot> {
    let used = obj
        .get("used_percent")
        .or_else(|| obj.get("usedPercent"))
        .or_else(|| obj.get("utilization"))
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .map(|v| {
            // Certains endpoints renvoient 0..1 (fraction) ou 0..100 (pourcentage).
            let pct = if v <= 1.0 && obj.get("utilization").is_some() && v > 0.0 {
                v * 100.0
            } else {
                v
            };
            round1(pct.clamp(0.0, 100.0))
        })?;
    let window_minutes = obj
        .get("window_minutes")
        .or_else(|| obj.get("windowMinutes"))
        .and_then(Value::as_u64)
        .filter(|v| *v > 0)
        .unwrap_or(default_minutes);
    let label = if window_minutes <= 360 {
        format!("{}h", (window_minutes / 60).max(1))
    } else if window_minutes >= 1_440 {
        format!("{}j", (window_minutes / 1_440).max(1))
    } else {
        default_label.to_owned()
    };
    let resets_at_ms = obj
        .get("resets_at")
        .or_else(|| obj.get("resetsAt"))
        .and_then(parse_epoch_ms);
    let pace_percent = compute_pace_percent(window_minutes, resets_at_ms, now);
    Some(QuotaWindowSnapshot {
        label,
        window_minutes,
        used_percent: Some(used),
        resets_at_ms,
        pace_percent,
        source: "server".to_owned(),
        note: None,
    })
}

/// Extrait les compteurs de tokens et éventuels `rate_limits` depuis une ligne JSONL du flux CLI.
pub fn parse_usage_from_stream_value(provider_id: &str, val: &Value) -> Option<StreamUsageDelta> {
    let now = now_ms();

    // 1. Codex `event_msg` -> `payload.type == "token_count"` (schéma réel vérifié)
    if let Some(payload) = val.get("payload")
        && payload.get("type").and_then(Value::as_str) == Some("token_count")
    {
        let mut out = StreamUsageDelta::default();
        if let Some(info) = payload.get("info") {
            out.context_window_max = info
                .get("model_context_window")
                .or_else(|| info.get("context_window"))
                .and_then(Value::as_u64)
                .filter(|v| *v > 0);
            if let Some(last) = info.get("last_token_usage") {
                out.input_tokens = last.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                out.cache_read_tokens = last
                    .get("cached_input_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                out.cache_creation_tokens = last
                    .get("cache_write_input_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                out.output_tokens = last
                    .get("output_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                out.reasoning_tokens = last
                    .get("reasoning_output_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
            }
        }
        if let Some(rl) = payload.get("rate_limits") {
            if let Some(p) = rl.get("primary") {
                out.primary_limit = parse_rate_limit_window(p, "5h", 300, now);
            }
            if let Some(s) = rl.get("secondary") {
                out.secondary_limit = parse_rate_limit_window(s, "7j", 10_080, now);
            }
        }
        if out.input_tokens > 0
            || out.output_tokens > 0
            || out.primary_limit.is_some()
            || out.secondary_limit.is_some()
        {
            return Some(out);
        }
    }

    // 2. Codex `turn.completed` ou Claude `assistant`/`result` ou Antigravity `usageMetadata`
    let usage_obj = val
        .pointer("/message/usage")
        .or_else(|| val.pointer("/event/message/usage"))
        .or_else(|| val.get("usage"))
        .or_else(|| val.get("usageMetadata"));

    if let Some(u) = usage_obj {
        let input = u
            .get("input_tokens")
            .or_else(|| u.get("promptTokenCount"))
            .or_else(|| u.get("prompt_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_read = u
            .get("cache_read_input_tokens")
            .or_else(|| u.get("cached_input_tokens"))
            .or_else(|| u.get("cachedContentTokenCount"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_create = u
            .get("cache_creation_input_tokens")
            .or_else(|| u.get("cache_write_input_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output = u
            .get("output_tokens")
            .or_else(|| u.get("candidatesTokenCount"))
            .or_else(|| u.get("completion_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let reasoning = u
            .get("reasoning_output_tokens")
            .or_else(|| u.get("thoughtsTokenCount"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let ctx_max = val
            .get("modelUsage")
            .and_then(Value::as_object)
            .and_then(|map| {
                map.values()
                    .filter_map(|v| v.get("contextWindow").and_then(Value::as_u64))
                    .find(|v| *v > 0)
            })
            .or_else(|| {
                val.get("contextWindow")
                    .or_else(|| val.get("context_window"))
                    .and_then(Value::as_u64)
                    .filter(|v| *v > 0)
            });

        if input > 0 || cache_read > 0 || cache_create > 0 || output > 0 {
            let mut out = StreamUsageDelta {
                input_tokens: input,
                cache_read_tokens: cache_read,
                cache_creation_tokens: cache_create,
                output_tokens: output,
                reasoning_tokens: reasoning,
                context_window_max: ctx_max,
                primary_limit: None,
                secondary_limit: None,
            };
            if provider_id == PROVIDER_CODEX
                && let Some(rl) = val.get("rate_limits")
            {
                if let Some(p) = rl.get("primary") {
                    out.primary_limit = parse_rate_limit_window(p, "5h", 300, now);
                }
                if let Some(s) = rl.get("secondary") {
                    out.secondary_limit = parse_rate_limit_window(s, "7j", 10_080, now);
                }
            }
            return Some(out);
        }
    }

    None
}

/// Normalise les apostrophes courbes typographiques (`U+2019` / `U+2018`) avant détection.
fn normalize_error_text(raw: &str) -> String {
    raw.replace(['\u{2019}', '\u{2018}'], "'")
        .to_ascii_lowercase()
}

fn extract_reset_hint(raw: &str) -> Option<String> {
    let norm = raw.replace(['\u{2019}', '\u{2018}'], "'");
    let lower = norm.to_ascii_lowercase();
    for marker in ["try again at ", "resets at ", "reset at ", "available at "] {
        if let Some(idx) = lower.find(marker) {
            let tail = norm[idx + marker.len()..].trim();
            let end = tail
                .find(['.', '\n', '|'])
                .unwrap_or(tail.len())
                .min(48);
            let snippet = tail[..end].trim();
            if !snippet.is_empty() {
                return Some(snippet.to_owned());
            }
        }
    }
    None
}

/// Classifie une erreur CLI en `quota_exhausted` vs `rate_limit_transient` (ou `None`).
pub fn classify_quota_error(raw: &str, json_val: Option<&Value>) -> Option<QuotaErrorClassification> {
    if let Some(val) = json_val {
        let codex_err = val
            .get("codexErrorInfo")
            .or_else(|| val.pointer("/error/codexErrorInfo"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if codex_err.eq_ignore_ascii_case("usageLimitExceeded") {
            return Some(QuotaErrorClassification {
                kind: "quota_exhausted",
                resets_at_text: extract_reset_hint(raw),
                cooldown_sec: DEFAULT_QUOTA_COOLDOWN_SEC,
            });
        }
    }

    let low = normalize_error_text(raw);
    let exhausted_patterns = [
        "usagelimitexceeded",
        "usage limit",
        "hit your limit",
        "hit your usage limit",
        "quota exceeded",
        "insufficient_quota",
        "credit balance",
        "spend_control_reached",
        "weekly limit",
        "5-hour limit",
        "five-hour limit",
        "out of credits",
    ];
    if exhausted_patterns.iter().any(|p| low.contains(p)) {
        return Some(QuotaErrorClassification {
            kind: "quota_exhausted",
            resets_at_text: extract_reset_hint(raw),
            cooldown_sec: DEFAULT_QUOTA_COOLDOWN_SEC,
        });
    }

    let transient_patterns = [
        "rate limit",
        "rate_limit",
        "too many requests",
        "resource_exhausted",
        "status 429",
        "http 429",
        "(429)",
        "overloaded_error",
        "overloaded",
    ];
    if transient_patterns.iter().any(|p| low.contains(p)) {
        return Some(QuotaErrorClassification {
            kind: "rate_limit_transient",
            resets_at_text: extract_reset_hint(raw),
            cooldown_sec: TRANSIENT_RATE_COOLDOWN_SEC,
        });
    }
    None
}

/// Balaye passivement les `.jsonl` **non compressés** (20 plus récents) sous `~/.codex/sessions`
/// pour récupérer un éventuel `rate_limits` récent (< 2 ms, jamais `.zst`, jamais SQLite 4,5 Go).
pub fn scan_codex_uncompressed_rate_limits() -> Option<(Option<QuotaWindowSnapshot>, Option<QuotaWindowSnapshot>)> {
    let sessions_dir = user_home_dir()?.join(".codex").join("sessions");
    if !sessions_dir.is_dir() {
        return None;
    }
    let mut jsonl_files: Vec<(SystemTime, PathBuf)> = Vec::new();
    collect_recent_jsonl(&sessions_dir, 3, &mut jsonl_files, 80);
    jsonl_files.sort_by(|a, b| b.0.cmp(&a.0));

    let now = now_ms();
    for (_, path) in jsonl_files.into_iter().take(20) {
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        let reader = BufReader::new(file);
        let mut latest_primary = None;
        let mut latest_secondary = None;
        for line in reader.lines().take(2_500).flatten() {
            if !line.contains("rate_limits") {
                continue;
            }
            if let Ok(val) = serde_json::from_str::<Value>(&line)
                && let Some(delta) = parse_usage_from_stream_value(PROVIDER_CODEX, &val)
                && (delta.primary_limit.is_some() || delta.secondary_limit.is_some())
            {
                latest_primary = delta.primary_limit;
                latest_secondary = delta.secondary_limit;
            }
        }
        if latest_primary.is_some() || latest_secondary.is_some() {
            // Ignore les relevés dont la fenêtre est déjà expirée depuis plus de 7 jours.
            let fresh = latest_primary
                .as_ref()
                .and_then(|w| w.resets_at_ms)
                .is_none_or(|r| r + WINDOW_7D_MS > now);
            if fresh {
                return Some((latest_primary, latest_secondary));
            }
        }
    }
    None
}

fn collect_recent_jsonl(
    dir: &Path,
    depth: usize,
    out: &mut Vec<(SystemTime, PathBuf)>,
    max_entries: usize,
) {
    if depth == 0 || out.len() >= max_entries {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= max_entries {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_recent_jsonl(&path, depth - 1, out, max_entries);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
            && let Ok(meta) = entry.metadata()
            && let Ok(modified) = meta.modified()
        {
            out.push((modified, path));
        }
    }
}

/// Extrait la sous-chaîne JSON équilibrée `{...}` à partir d'un `{` (bornée à `max_len`).
fn extract_balanced_json_object(s: &str, max_len: usize) -> Option<&str> {
    if !s.starts_with('{') {
        return None;
    }
    let bytes = s.as_bytes();
    let limit = bytes.len().min(max_len);
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes[..limit].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return s.get(..=i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Extracteur rapide sans parser le DOM complet d'une ligne JSONL Claude potentiellement multi-Mo.
/// Retourne `(timestamp_opt, input_tokens, cache_read, cache_creation, output_tokens)`.
pub(crate) fn extract_claude_usage_from_jsonl_line(
    line: &str,
) -> Option<(Option<&str>, u64, u64, u64, u64)> {
    let usage_key_pos = line.rfind("\"usage\":")?;
    let after_key = line.get(usage_key_pos + "\"usage\":".len()..)?.trim_start();
    let obj_slice = extract_balanced_json_object(after_key, 4_096)?;
    let u: Value = serde_json::from_str(obj_slice).ok()?;
    let inp = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
    let outp = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
    let cr = u
        .get("cache_read_input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let cc = u
        .get("cache_creation_input_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if inp == 0 && outp == 0 && cr == 0 && cc == 0 {
        return None;
    }
    let ts_opt = line.find("\"timestamp\":\"").and_then(|pos| {
        let rest = line.get(pos + "\"timestamp\":\"".len()..)?;
        let end = rest.find('"').filter(|e| *e <= 40)?;
        rest.get(..end)
    });
    Some((ts_opt, inp, cr, cc, outp))
}

/// Scan incrémental ultra-rapide et borné des logs locaux Claude (`~/.claude/projects/**/*.jsonl`)
/// sur les fenêtres glissantes 5 h et 7 j (zéro parsing DOM des lignes géantes, dédoublonnage exact).
pub fn scan_claude_local_jsonl_windows(now: i64) -> ClaudeLocalWindowStats {
    let Some(projects_dir) = user_home_dir().map(|h| h.join(".claude").join("projects")) else {
        return (0, 0, 0, 0);
    };
    if !projects_dir.is_dir() {
        return (0, 0, 0, 0);
    }
    let cutoff_7d = now.saturating_sub(WINDOW_7D_MS);
    let cutoff_5h = now.saturating_sub(WINDOW_5H_MS);
    let mut files = Vec::new();
    collect_recent_jsonl(&projects_dir, 3, &mut files, 120);
    files.sort_by(|a, b| b.0.cmp(&a.0));

    let mut tokens_5h = 0u64;
    let mut tokens_7d = 0u64;
    let mut turns_5h = 0usize;
    let mut turns_7d = 0usize;
    let mut seen_events: HashSet<(String, u64, u64, u64)> = HashSet::new();
    let mut bytes_scanned = 0usize;

    for (mtime, path) in files.into_iter().take(12) {
        if bytes_scanned >= MAX_CLAUDE_SCAN_BYTES {
            break;
        }
        let mtime_ms = mtime
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        if mtime_ms < cutoff_7d {
            continue;
        }
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        let mut line = String::new();
        for _ in 0..2_500 {
            if bytes_scanned >= MAX_CLAUDE_SCAN_BYTES {
                break;
            }
            line.clear();
            let Ok(read) = reader.read_line(&mut line) else {
                break;
            };
            if read == 0 {
                break;
            }
            bytes_scanned = bytes_scanned.saturating_add(read);
            if !line.contains("\"usage\":") {
                continue;
            }
            let Some((ts_opt, inp, cr, cc, outp)) = extract_claude_usage_from_jsonl_line(&line)
            else {
                continue;
            };
            let ts_str = ts_opt.unwrap_or_default();
            let ts_ms = ts_opt
                .and_then(|s| parse_epoch_ms(&Value::String(s.to_owned())))
                .unwrap_or(mtime_ms);
            if ts_ms < cutoff_7d {
                continue;
            }
            let total = inp
                .saturating_add(outp)
                .saturating_add(cc)
                .saturating_add(cr / 10);
            if total == 0 {
                continue;
            }
            let dedup_key = (ts_str.to_owned(), inp, cr, outp);
            if !seen_events.insert(dedup_key) {
                continue;
            }
            tokens_7d = tokens_7d.saturating_add(total);
            turns_7d += 1;
            if ts_ms >= cutoff_5h {
                tokens_5h = tokens_5h.saturating_add(total);
                turns_5h += 1;
            }
        }
    }
    (tokens_5h, tokens_7d, turns_5h, turns_7d)
}

fn scan_claude_local_jsonl_windows_cached(now: i64, force_refresh: bool) -> ClaudeLocalWindowStats {
    let lock = CLAUDE_LOCAL_CACHE.get_or_init(|| Mutex::new(None));
    if !force_refresh {
        let guard = lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((cached_at, stats)) = *guard
            && now.saturating_sub(cached_at) < CLAUDE_LOCAL_CACHE_TTL_MS
        {
            return stats;
        }
    }
    let fresh = scan_claude_local_jsonl_windows(now);
    let mut guard = lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = Some((now, fresh));
    fresh
}

/// Sonde HTTP OAuth Claude strictement **opt-in**, **lecture seule** (ne modifie jamais
/// `~/.claude/.credentials.json` et ne logge jamais aucun jeton).
fn probe_claude_oauth_usage_opt_in(
    now: i64,
) -> Result<(Option<QuotaWindowSnapshot>, Option<QuotaWindowSnapshot>), String> {
    let cred_path = user_home_dir()
        .map(|h| h.join(".claude").join(".credentials.json"))
        .ok_or_else(|| "Dossier utilisateur introuvable.".to_owned())?;
    let raw = fs::read_to_string(&cred_path)
        .map_err(|_| "Identifiants Claude locaux indisponibles.".to_owned())?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|_| "Fichier d'identifiants Claude illisible.".to_owned())?;
    let token = parsed
        .pointer("/claudeAiOauth/accessToken")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Session OAuth Claude absente.".to_owned())?;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("claude-code/2.1")
        .build()
        .map_err(|_| "Client HTTP indisponible.".to_owned())?;

    let resp = client
        .get("https://api.anthropic.com/api/oauth/usage")
        .header("Authorization", format!("Bearer {token}"))
        .header("anthropic-beta", "oauth-2025-04-20")
        .send()
        .map_err(|_| "Sonde OAuth Claude inaccessible.".to_owned())?;

    let status = resp.status().as_u16();
    if status == 429 {
        return Err("HTTP 429 (cooldown sonde Claude)".to_owned());
    }
    if status == 401 || status == 403 {
        return Err(format!("HTTP {status} (reconnexion Claude requise)"));
    }
    if !resp.status().is_success() {
        return Err(format!("HTTP {status} sur la sonde usage Claude"));
    }
    let body: Value = resp
        .json()
        .map_err(|_| "Réponse JSON d'usage Claude invalide.".to_owned())?;
    let primary = body
        .get("five_hour")
        .and_then(|v| parse_rate_limit_window(v, "5h", 300, now));
    let secondary = body
        .get("seven_day")
        .and_then(|v| parse_rate_limit_window(v, "7j", 10_080, now));
    Ok((primary, secondary))
}

/// Agrège en lecture seule les compteurs 0 € existants (Sous-titres STT & Frame Studio).
pub fn collect_media_quotas_snapshot() -> Value {
    let now_sec = now_epoch_sec();
    let stt = CloudSttQuotaStore::load()
        .ok()
        .map(|s| s.snapshot(now_sec));

    let creative = CreativePaths::desktop().ok().map(|paths| {
        let q = paths.quota();
        let poof_used = q.poof_used(now_sec);
        let flux_used = q.flux_neurons_used(now_sec);
        let cloud_used = q.cloudinary_tx_used(now_sec);
        let ik_used = q.imagekit_units_used(now_sec);
        json!([
            {
                "id": "cf_flux",
                "label": "Cloudflare Flux",
                "usedPercent": round1((flux_used / 7_000.0 * 100.0).clamp(0.0, 100.0)),
                "summary": format!("{flux_used:.0}/7000 Neurons/j"),
            },
            {
                "id": "poof",
                "label": "Poof Détourage",
                "usedPercent": round1((f64::from(poof_used) / f64::from(POOF_MONTHLY_LIMIT) * 100.0).clamp(0.0, 100.0)),
                "summary": format!("{poof_used}/{POOF_MONTHLY_LIMIT} / mois"),
            },
            {
                "id": "cloudinary",
                "label": "Cloudinary (30 j)",
                "usedPercent": round1((f64::from(cloud_used) / f64::from(CLOUDINARY_MONTHLY_TX_BUDGET) * 100.0).clamp(0.0, 100.0)),
                "summary": format!("{cloud_used}/{CLOUDINARY_MONTHLY_TX_BUDGET} tx"),
            },
            {
                "id": "imagekit",
                "label": "ImageKit (mois)",
                "usedPercent": round1((f64::from(ik_used) / f64::from(IMAGEKIT_MONTHLY_UNITS_LIMIT) * 100.0).clamp(0.0, 100.0)),
                "summary": format!("{ik_used}/{IMAGEKIT_MONTHLY_UNITS_LIMIT} unités"),
            }
        ])
    });

    json!({
        "stt": stt,
        "creative": creative.unwrap_or_else(|| json!([])),
    })
}

/// Construit rapidement (`< 5 ms`, 0 appel réseau, 0 sous-processus) l'état complet des quotas.
pub fn compute_usage_status_fast(
    store: &LocalChatStore,
    thread_id: Option<&str>,
) -> Value {
    let now = now_ms();
    let provider_cache = store.load_provider_cache().unwrap_or_default();
    let probes = probe_all_fast(&provider_cache);
    let quota_cache = store.load_quota_cache().unwrap_or_default();
    let policy = store.get_fallback_policy().unwrap_or_default();

    let (claude_jsonl_5h, claude_jsonl_7d, claude_t5, claude_t7) =
        scan_claude_local_jsonl_windows_cached(now, false);
    let passive_codex = scan_codex_uncompressed_rate_limits();

    let mut providers_out = Vec::new();
    for pid in ALL_PROVIDER_IDS {
        let probe = probes.iter().find(|p| p.provider_id == *pid);
        let ready = probe.is_some_and(|p| p.ready);
        let (db_5h_tok, db_5h_turns) = store
            .sum_local_usage_window(pid, now.saturating_sub(WINDOW_5H_MS))
            .unwrap_or((0, 0));
        let (db_7d_tok, db_7d_turns) = store
            .sum_local_usage_window(pid, now.saturating_sub(WINDOW_7D_MS))
            .unwrap_or((0, 0));

        let (local_5h_tokens, local_7d_tokens, local_5h_turns, local_7d_turns) =
            if *pid == PROVIDER_CLAUDE {
                (
                    db_5h_tok.max(claude_jsonl_5h),
                    db_7d_tok.max(claude_jsonl_7d),
                    db_5h_turns.max(claude_t5),
                    db_7d_turns.max(claude_t7),
                )
            } else {
                (db_5h_tok, db_7d_tok, db_5h_turns, db_7d_turns)
            };

        let cached = quota_cache.get(*pid);
        let cooldown_until_ms = cached
            .and_then(|c| c.cooldown_until_ms)
            .filter(|until| *until > now);

        let mut primary = cached.and_then(|c| c.primary.clone());
        let mut secondary = cached.and_then(|c| c.secondary.clone());
        let mut provenance = cached
            .map(|c| c.provenance.clone())
            .unwrap_or_else(|| "unavailable".to_owned());
        let mut note = cached.and_then(|c| c.note.clone());
        let mut updated_at_ms = cached.map(|c| c.updated_at_ms).unwrap_or(now);

        // Actualise le repère `pace_percent` en temps réel sur les fenêtres connues.
        if let Some(ref mut p) = primary {
            p.pace_percent = compute_pace_percent(p.window_minutes, p.resets_at_ms, now);
        }
        if let Some(ref mut s) = secondary {
            s.pace_percent = compute_pace_percent(s.window_minutes, s.resets_at_ms, now);
        }

        if *pid == PROVIDER_CODEX
            && primary.is_none()
            && let Some((p, s)) = passive_codex.clone()
        {
            primary = p;
            secondary = s;
            provenance = "server".to_owned();
            updated_at_ms = now;
        }

        if *pid == PROVIDER_CLAUDE && primary.is_none() && (local_5h_tokens > 0 || local_7d_tokens > 0) {
            provenance = "local_estimated".to_owned();
            if note.is_none() {
                note = Some("Comptage local 5 h / 7 j (~/.claude/projects + Chat)".to_owned());
            }
        }

        if *pid == PROVIDER_ANTIGRAVITY && primary.is_none() {
            provenance = if local_5h_turns > 0 || local_7d_turns > 0 {
                "local_estimated".to_owned()
            } else {
                "unavailable".to_owned()
            };
            if note.is_none() {
                note = Some("Quota serveur non exposé par agy 1.5.2 (suivi local)".to_owned());
            }
        }

        let provenance_label = match provenance.as_str() {
            "server" => "Serveur".to_owned(),
            "local_estimated" => "Estimé local".to_owned(),
            _ => "Non exposé".to_owned(),
        };

        providers_out.push(ProviderQuotaSnapshot {
            provider_id: (*pid).to_owned(),
            label: provider_display_label(pid).to_owned(),
            account_slot: "default".to_owned(),
            ready,
            provenance,
            provenance_label,
            primary,
            secondary,
            local_5h_tokens,
            local_7d_tokens,
            local_5h_turns,
            local_7d_turns,
            cooldown_until_ms,
            updated_at_ms,
            note,
        });
    }

    let thread_context = thread_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|tid| store.get_thread_usage(tid).ok().flatten());

    json!({
        "ok": true,
        "updatedAtMs": now,
        "providers": providers_out,
        "threadContext": thread_context,
        "fallbackPolicy": policy,
        "mediaQuotas": collect_media_quotas_snapshot(),
    })
}

/// Rafraîchissement à la demande (respecte le opt-in Claude OAuth et le cooldown 5 min).
pub fn refresh_usage_blocking(
    store: &mut LocalChatStore,
    thread_id: Option<&str>,
) -> Result<Value, String> {
    let now = now_ms();
    let policy = store.get_fallback_policy().unwrap_or_default();
    let cache = store.load_quota_cache().unwrap_or_default();

    if policy.allow_claude_oauth_probe {
        let too_soon = cache
            .get(PROVIDER_CLAUDE)
            .is_some_and(|c| now - c.updated_at_ms < CLAUDE_OAUTH_COOLDOWN_MS && c.provenance == "server");
        let in_cooldown = cache
            .get(PROVIDER_CLAUDE)
            .and_then(|c| c.cooldown_until_ms)
            .is_some_and(|until| until > now);
        if !too_soon && !in_cooldown {
            match probe_claude_oauth_usage_opt_in(now) {
                Ok((primary, secondary)) if primary.is_some() || secondary.is_some() => {
                    let _ = store.save_quota_cache(
                        PROVIDER_CLAUDE,
                        "default",
                        "server",
                        primary.as_ref(),
                        secondary.as_ref(),
                        None,
                        Some("Sonde OAuth Claude (lecture seule)"),
                    );
                }
                Ok(_) => {}
                Err(err) => {
                    let backoff = if err.contains("429") {
                        Some(now + CLAUDE_OAUTH_COOLDOWN_MS)
                    } else {
                        None
                    };
                    let _ = store.save_quota_cache(
                        PROVIDER_CLAUDE,
                        "default",
                        "local_estimated",
                        None,
                        None,
                        backoff,
                        Some(&err),
                    );
                }
            }
        }
    }

    if let Some((p, s)) = scan_codex_uncompressed_rate_limits() {
        let _ = store.save_quota_cache(
            PROVIDER_CODEX,
            "default",
            "server",
            p.as_ref(),
            s.as_ref(),
            None,
            Some("Sessions Codex locales"),
        );
    }

    let _ = scan_claude_local_jsonl_windows_cached(now, true);
    Ok(compute_usage_status_fast(store, thread_id))
}

/// Sélectionne le meilleur fournisseur de secours prêt et hors cooldown selon `FallbackPolicy`.
pub fn suggest_fallback_target(
    store: &LocalChatStore,
    failed_provider_id: &str,
) -> Option<Value> {
    let now = now_ms();
    let policy = store.get_fallback_policy().unwrap_or_default();
    let provider_cache = store.load_provider_cache().unwrap_or_default();
    let probes = probe_all_fast(&provider_cache);
    let quota_cache = store.load_quota_cache().unwrap_or_default();

    let mut ordered = policy.order.clone();
    for pid in ALL_PROVIDER_IDS {
        if !ordered.iter().any(|p| p == pid) {
            ordered.push((*pid).to_owned());
        }
    }

    for candidate in ordered {
        if candidate == failed_provider_id {
            continue;
        }
        let is_ready = probes
            .iter()
            .any(|p| p.provider_id == candidate && p.ready);
        if !is_ready {
            continue;
        }
        let in_cooldown = quota_cache
            .get(&candidate)
            .and_then(|c| c.cooldown_until_ms)
            .is_some_and(|until| until > now);
        if in_cooldown {
            continue;
        }
        let used_pct = quota_cache
            .get(&candidate)
            .and_then(|c| c.primary.as_ref().and_then(|w| w.used_percent));
        if used_pct.is_some_and(|pct| pct >= 98.0) {
            continue;
        }
        let model_id = default_model_id_for(&candidate);
        return Some(json!({
            "providerId": candidate,
            "providerLabel": provider_display_label(&candidate),
            "modelId": model_id,
            "usedPercent": used_pct,
        }));
    }
    None
}
