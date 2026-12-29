//! Sondes de quotas CLI externes isolées (Lot A) :
//! - Parsing strict sans heuristique d'échelle (`0..100` pour Claude/Codex, `0..1` fraction pour Antigravity).
//! - Garde d'expiration `retain_unexpired_window` (évite tout blocage de relais sur fenêtre déjà réinitialisée).
//! - Sonde OAuth Claude lecture seule avec pré-contrôle local `expiresAt`, `User-Agent` dynamique et `meter`/`limits[]`.
//! - Sonde Antigravity 1.6.5 `agy usage --json` asynchrone *single-flight* (timeout 25 s, TTL 10 min, 0 gel UI).

use super::providers::{
    PROVIDER_ANTIGRAVITY, PROVIDER_CODEX, build_binary_command, claude_user_agent_version,
    file_mtime_ms, probe_binary_version_blocking, resolve_antigravity_binary, user_home_dir,
};
use super::store::{CachedProviderMeta, LocalChatStore, now_ms};
use super::usage::{
    ModelGroupQuotaSnapshot, QuotaWindowSnapshot, compute_pace_percent, compute_usage_status_fast,
    parse_epoch_ms, parse_usage_from_stream_value, round1,
};
use crate::events::{EventHub, PushEvent};
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

pub const AGY_USAGE_TTL_MS: i64 = 10 * 60 * 1_000;
const AGY_USAGE_TIMEOUT_SECS: u64 = 25;

static AGY_USAGE_IN_FLIGHT: AtomicBool = AtomicBool::new(false);

pub fn is_agy_probe_in_flight() -> bool {
    AGY_USAGE_IN_FLIGHT.load(Ordering::Acquire)
}

struct InFlightResetGuard;
impl Drop for InFlightResetGuard {
    fn drop(&mut self) {
        AGY_USAGE_IN_FLIGHT.store(false, Ordering::Release);
    }
}

/// Conserve une fenêtre de quota uniquement si son `resets_at_ms` n'est pas déjà expiré.
pub fn retain_unexpired_window(
    win: Option<QuotaWindowSnapshot>,
    now: i64,
) -> Option<QuotaWindowSnapshot> {
    let mut w = win?;
    if w.resets_at_ms.is_some_and(|reset| reset <= now) {
        return None;
    }
    w.pace_percent = compute_pace_percent(w.window_minutes, w.resets_at_ms, now);
    Some(w)
}

/// Purges les fenêtres expirées dans les sous-groupes de modèles (Antigravity / Claude par modèle).
pub fn retain_unexpired_groups(
    groups: Vec<ModelGroupQuotaSnapshot>,
    now: i64,
) -> Vec<ModelGroupQuotaSnapshot> {
    groups
        .into_iter()
        .filter_map(|mut g| {
            g.primary = retain_unexpired_window(g.primary, now);
            g.secondary = retain_unexpired_window(g.secondary, now);
            if g.primary.is_some() || g.secondary.is_some() {
                Some(g)
            } else {
                None
            }
        })
        .collect()
}

/// Parse strict d'une fenêtre déjà exprimée en pourcentage `0.0..=100.0`
/// (Claude OAuth `utilization` / `utilization_precise` / `percent_precise`, Codex `used_percent`).
/// Ne multiplie JAMAIS une petite valeur (ex. `0.8 %` ou `1.0 %`) par 100.
pub fn parse_percent_window_0_100(
    obj: &Value,
    default_label: &str,
    default_minutes: u64,
    now: i64,
) -> Option<QuotaWindowSnapshot> {
    let used = obj
        .get("utilization_precise")
        .or_else(|| obj.get("utilization"))
        .or_else(|| obj.get("percent_precise"))
        .or_else(|| obj.get("percent"))
        .or_else(|| obj.get("used_percent"))
        .or_else(|| obj.get("usedPercent"))
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .map(|v| round1(v.clamp(0.0, 100.0)))?;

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

/// Parse strict d'une fenêtre exprimée en fraction restante `0.0..=1.0`
/// (Antigravity 1.6.5 `remaining_fraction` + `reset_time` en `snake_case`).
pub fn parse_remaining_fraction_window_0_1(
    obj: &Value,
    default_label: &str,
    default_minutes: u64,
    now: i64,
) -> Option<QuotaWindowSnapshot> {
    let rem = obj
        .get("remaining_fraction")
        .or_else(|| obj.get("remainingFraction"))
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())?
        .clamp(0.0, 1.0);
    let used = round1(((1.0 - rem) * 100.0).clamp(0.0, 100.0));

    let window_tag = obj
        .get("window")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let (window_minutes, label) = if window_tag == "5h" {
        (300u64, "5h".to_owned())
    } else if window_tag == "weekly" || window_tag == "7d" || window_tag == "7j" {
        (10_080u64, "7j".to_owned())
    } else {
        (default_minutes, default_label.to_owned())
    };

    let resets_at_ms = obj
        .get("reset_time")
        .or_else(|| obj.get("resetTime"))
        .or_else(|| obj.get("resets_at"))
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

pub struct ClaudeOauthProbeResult {
    pub primary: Option<QuotaWindowSnapshot>,
    pub secondary: Option<QuotaWindowSnapshot>,
    pub model_groups: Vec<ModelGroupQuotaSnapshot>,
    pub note: String,
}

/// Parse la réponse JSON de `https://api.anthropic.com/api/oauth/usage` (pure & testable).
pub fn parse_claude_oauth_usage_body(body: &Value, now: i64) -> ClaudeOauthProbeResult {
    let mut primary = body
        .get("five_hour")
        .filter(|v| !v.is_null())
        .and_then(|v| parse_percent_window_0_100(v, "5h", 300, now));
    let mut secondary = body
        .get("seven_day")
        .filter(|v| !v.is_null())
        .and_then(|v| parse_percent_window_0_100(v, "7j", 10_080, now));

    // Repli sur `limits[]` (format enrichi 2026) si `five_hour`/`seven_day` absents.
    if let Some(limits) = body.get("limits").and_then(Value::as_array) {
        for item in limits {
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("");
            if primary.is_none() && kind == "session" {
                primary = parse_percent_window_0_100(item, "5h", 300, now);
            } else if secondary.is_none() && kind == "weekly_all" {
                secondary = parse_percent_window_0_100(item, "7j", 10_080, now);
            }
        }
    }

    let mut model_groups = Vec::new();
    for (field, id, name) in [
        ("seven_day_opus", "claude_opus", "Claude Opus (7 j)"),
        ("seven_day_sonnet", "claude_sonnet", "Claude Sonnet (7 j)"),
        ("seven_day_cowork", "claude_cowork", "Claude Cowork (7 j)"),
    ] {
        if let Some(sub) = body.get(field).filter(|v| v.is_object())
            && let Some(win) = parse_percent_window_0_100(sub, "7j", 10_080, now)
        {
            model_groups.push(ModelGroupQuotaSnapshot {
                id: id.to_owned(),
                name: name.to_owned(),
                description: None,
                primary: None,
                secondary: Some(win),
            });
        }
    }

    let mut breakdown_parts = Vec::new();
    if let Some(rows) = body
        .pointer("/seven_day_breakdown/rows")
        .and_then(Value::as_array)
    {
        for row in rows.iter().take(3) {
            let label = row
                .get("display_name")
                .or_else(|| row.get("key"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let pct = row.get("percent").and_then(Value::as_u64);
            if !label.is_empty()
                && let Some(p) = pct
            {
                breakdown_parts.push(format!("{label} {p}%"));
            }
        }
    }

    let note = if breakdown_parts.is_empty() {
        "Sonde OAuth Claude (lecture seule)".to_owned()
    } else {
        format!("Sonde OAuth Claude · {}", breakdown_parts.join(" · "))
    };

    ClaudeOauthProbeResult {
        primary,
        secondary,
        model_groups,
        note,
    }
}

/// Sonde HTTP OAuth Claude strictement **opt-in**, **lecture seule** :
/// - Pré-vérifie `expiresAt` localement (`< 1 ms`, 0 appel réseau si jeton expiré).
/// - Ne modifie jamais `~/.claude/.credentials.json` et ne logge jamais aucun jeton.
/// - Envoie un `User-Agent` dynamique aligné sur la version de `claude.exe`.
pub fn probe_claude_oauth_usage_opt_in(
    now: i64,
    cached_claude_meta: Option<&CachedProviderMeta>,
) -> Result<ClaudeOauthProbeResult, String> {
    let cred_path = user_home_dir()
        .map(|h| h.join(".claude").join(".credentials.json"))
        .ok_or_else(|| "Dossier utilisateur introuvable.".to_owned())?;
    let raw = fs::read_to_string(&cred_path)
        .map_err(|_| "Identifiants Claude locaux indisponibles.".to_owned())?;
    let parsed: Value = serde_json::from_str(&raw)
        .map_err(|_| "Fichier d'identifiants Claude illisible.".to_owned())?;

    if let Some(expires_at_ms) = parsed
        .pointer("/claudeAiOauth/expiresAt")
        .and_then(parse_epoch_ms)
        && expires_at_ms <= now
    {
        return Err("Jeton OAuth expiré · ouvrir Claude Code pour rafraîchir".to_owned());
    }

    let token = parsed
        .pointer("/claudeAiOauth/accessToken")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Session OAuth Claude absente.".to_owned())?;

    let ua_ver = claude_user_agent_version(cached_claude_meta);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("claude-code/{ua_ver}"))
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
        return Err("HTTP 429 (cooldown sonde Claude 5 min)".to_owned());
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
    Ok(parse_claude_oauth_usage_body(&body, now))
}

pub struct AgyUsageParsed {
    pub primary: Option<QuotaWindowSnapshot>,
    pub secondary: Option<QuotaWindowSnapshot>,
    pub model_groups: Vec<ModelGroupQuotaSnapshot>,
}

/// Parse la sortie exacte `snake_case` de `agy.exe 1.6.5 usage --json`.
pub fn parse_agy_usage_json(raw: &str, now: i64) -> Result<AgyUsageParsed, String> {
    let trimmed = raw.trim();
    let json_start = trimmed
        .find('{')
        .ok_or_else(|| "Réponse `agy usage --json` vide ou non JSON.".to_owned())?;
    let val: Value = serde_json::from_str(&trimmed[json_start..])
        .map_err(|e| format!("JSON `agy usage --json` illisible : {e}"))?;

    let groups_arr = val
        .pointer("/command/data/groups")
        .or_else(|| val.pointer("/data/groups"))
        .or_else(|| val.get("groups"))
        .and_then(Value::as_array)
        .ok_or_else(|| "Champ `command.data.groups` absent dans `agy usage --json`.".to_owned())?;

    let mut model_groups = Vec::new();
    let mut top_primary: Option<QuotaWindowSnapshot> = None;
    let mut top_secondary: Option<QuotaWindowSnapshot> = None;

    for (idx, g) in groups_arr.iter().enumerate() {
        let name = g
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Modèles")
            .to_owned();
        let description = g
            .get("description")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let group_id = format!(
            "agy_g{idx}_{}",
            name.to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>()
        );

        let mut g_primary: Option<QuotaWindowSnapshot> = None;
        let mut g_secondary: Option<QuotaWindowSnapshot> = None;
        if let Some(buckets) = g.get("buckets").and_then(Value::as_array) {
            for b in buckets {
                let win_tag = b
                    .get("window")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let bid = b
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let is_5h = win_tag == "5h" || bid.ends_with("-5h");
                let is_weekly =
                    win_tag == "weekly" || win_tag == "7d" || bid.ends_with("-weekly");
                if is_5h {
                    g_primary = parse_remaining_fraction_window_0_1(b, "5h", 300, now);
                } else if is_weekly {
                    g_secondary = parse_remaining_fraction_window_0_1(b, "7j", 10_080, now);
                }
            }
        }

        let is_gemini_group = name.to_ascii_lowercase().contains("gemini");
        if is_gemini_group {
            if g_primary.is_some() {
                top_primary = g_primary.clone();
            }
            if g_secondary.is_some() {
                top_secondary = g_secondary.clone();
            }
        } else {
            if top_primary.is_none() {
                top_primary = g_primary.clone();
            }
            if top_secondary.is_none() {
                top_secondary = g_secondary.clone();
            }
        }

        if g_primary.is_some() || g_secondary.is_some() {
            model_groups.push(ModelGroupQuotaSnapshot {
                id: group_id,
                name,
                description,
                primary: g_primary,
                secondary: g_secondary,
            });
        }
    }

    Ok(AgyUsageParsed {
        primary: top_primary,
        secondary: top_secondary,
        model_groups,
    })
}

fn run_command_with_timeout(
    bin: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<String, String> {
    let mut cmd = build_binary_command(bin, args);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Lancement {} impossible : {e}", bin.display()))?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();
    let out_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Délai dépassé ({} s) sur `agy usage --json`.",
                        timeout.as_secs()
                    ));
                }
                thread::sleep(Duration::from_millis(80));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Attente `agy` impossible : {e}"));
            }
        }
    };

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();
    if !status.success() {
        let err_snippet = String::from_utf8_lossy(&stderr_bytes)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .chars()
            .take(140)
            .collect::<String>();
        let detail = if err_snippet.is_empty() {
            format!("code {}", status.code().unwrap_or(-1))
        } else {
            err_snippet
        };
        return Err(format!("`agy usage --json` a échoué ({detail})."));
    }
    Ok(String::from_utf8_lossy(&stdout_bytes).into_owned())
}

/// Lance la sonde asynchrone *single-flight* `agy usage --json` (timeout 25 s, TTL 10 min).
/// Retourne `true` si une sonde est actuellement en vol (ou vient d'être lancée).
pub fn spawn_agy_usage_probe_async(
    hub: Option<Arc<EventHub>>,
    thread_id: Option<String>,
    force: bool,
) -> bool {
    let Some(bin) = resolve_antigravity_binary() else {
        return false;
    };
    if !force
        && let Ok(store) = LocalChatStore::open()
        && let Ok(cache) = store.load_quota_cache()
        && let Some(entry) = cache.get(PROVIDER_ANTIGRAVITY)
    {
        let now = now_ms();
        let fresh = now.saturating_sub(entry.updated_at_ms) < AGY_USAGE_TTL_MS
            && entry.provenance == "server";
        if fresh {
            return false;
        }
    }

    if AGY_USAGE_IN_FLIGHT
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return true;
    }

    let spawned = thread::Builder::new()
        .name("tc-agy-usage".to_owned())
        .spawn(move || {
            let _guard = InFlightResetGuard;
            let now = now_ms();

            // Si la version du binaire courant n'est pas encore cachée pour son `mtime`,
            // la détecter une fois silencieusement (`agy --version`).
            if let Ok(mut store) = LocalChatStore::open() {
                let p_cache = store.load_provider_cache().unwrap_or_default();
                let bin_str = bin.to_string_lossy().into_owned();
                let bin_mtime = file_mtime_ms(&bin);
                let needs_ver = p_cache.get(PROVIDER_ANTIGRAVITY).is_none_or(|m| {
                    m.version.as_deref().unwrap_or("").is_empty()
                        || m.binary_mtime_ms != bin_mtime
                        || m.binary_path.as_deref() != Some(bin_str.as_str())
                });
                if needs_ver && let Some(ver) = probe_binary_version_blocking(&bin) {
                    let existing_models = p_cache
                        .get(PROVIDER_ANTIGRAVITY)
                        .map(|m| m.models.clone())
                        .unwrap_or_default();
                    let _ = store.save_provider_cache(
                        PROVIDER_ANTIGRAVITY,
                        Some(&ver),
                        Some(&bin_str),
                        bin_mtime,
                        &existing_models,
                    );
                }
            }

            let raw_res = run_command_with_timeout(
                &bin,
                &["usage", "--json"],
                Duration::from_secs(AGY_USAGE_TIMEOUT_SECS),
            );
            let done_now = now_ms();

            if let Ok(mut store) = LocalChatStore::open() {
                match raw_res.and_then(|raw| parse_agy_usage_json(&raw, done_now)) {
                    Ok(parsed)
                        if parsed.primary.is_some()
                            || parsed.secondary.is_some()
                            || !parsed.model_groups.is_empty() =>
                    {
                        let _ = store.save_quota_cache_with_groups(
                            PROVIDER_ANTIGRAVITY,
                            "default",
                            "server",
                            parsed.primary.as_ref(),
                            parsed.secondary.as_ref(),
                            &parsed.model_groups,
                            None,
                            Some("Antigravity CLI (usage --json)"),
                        );
                    }
                    Ok(_) => {
                        let _ = store.save_quota_cache_with_groups(
                            PROVIDER_ANTIGRAVITY,
                            "default",
                            "unavailable",
                            None,
                            None,
                            &[],
                            None,
                            Some("Réponse Antigravity sans groupe de quota."),
                        );
                    }
                    Err(err) => {
                        let prev = store
                            .load_quota_cache()
                            .ok()
                            .and_then(|mut m| m.remove(PROVIDER_ANTIGRAVITY));
                        let kept_p =
                            retain_unexpired_window(prev.as_ref().and_then(|c| c.primary.clone()), now);
                        let kept_s = retain_unexpired_window(
                            prev.as_ref().and_then(|c| c.secondary.clone()),
                            now,
                        );
                        let kept_g = retain_unexpired_groups(
                            prev.map(|c| c.model_groups).unwrap_or_default(),
                            now,
                        );
                        let has_kept =
                            kept_p.is_some() || kept_s.is_some() || !kept_g.is_empty();
                        let provenance = if has_kept { "server" } else { "unavailable" };
                        let note = if has_kept {
                            format!("Dernier relevé serveur · {err}")
                        } else {
                            err
                        };
                        let _ = store.save_quota_cache_with_groups(
                            PROVIDER_ANTIGRAVITY,
                            "default",
                            provenance,
                            kept_p.as_ref(),
                            kept_s.as_ref(),
                            &kept_g,
                            None,
                            Some(&note),
                        );
                    }
                }
                if let Some(ref hub) = hub {
                    let payload = compute_usage_status_fast(&store, thread_id.as_deref());
                    hub.broadcast(&PushEvent::new("chat.usage.updated", payload));
                }
            }
        });

    if spawned.is_err() {
        AGY_USAGE_IN_FLIGHT.store(false, Ordering::Release);
        return false;
    }
    true
}

/// Balaye passivement les `.jsonl` **non compressés** (20 plus récents) sous `~/.codex/sessions`
/// pour récupérer un éventuel `rate_limits` non expiré (`< 2 ms`, jamais `.zst`, jamais SQLite 4,5 Go).
pub fn scan_codex_uncompressed_rate_limits(
) -> Option<(Option<QuotaWindowSnapshot>, Option<QuotaWindowSnapshot>)> {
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
        let valid_p = retain_unexpired_window(latest_primary, now);
        let valid_s = retain_unexpired_window(latest_secondary, now);
        if valid_p.is_some() || valid_s.is_some() {
            return Some((valid_p, valid_s));
        }
    }
    None
}

pub(crate) fn collect_recent_jsonl(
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
