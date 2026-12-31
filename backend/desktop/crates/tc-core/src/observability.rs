//! Journal d'observabilité structurée JSONL rotatif borné (`logs/events.jsonl`)
//! avec corrélation `trace_id` pour le pont RPC UI v2 et le superviseur de file.
//!
//! Zéro dépendance externe supplémentaire, zéro panique, rotation automatique à 2 Mio.

use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const MAX_EVENTS_LOG_BYTES: u64 = 2 * 1024 * 1024;

static LOG_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn write_lock() -> &'static Mutex<()> {
    LOG_WRITE_LOCK.get_or_init(|| Mutex::new(()))
}

/// Génère un identifiant de corrélation compact (`<prefix>_<12 hex>`).
pub fn new_trace_id(prefix: &str) -> String {
    let clean = prefix.trim();
    let tag = if clean.is_empty() { "tr" } else { clean };
    let hex = Uuid::new_v4().simple().to_string();
    format!("{tag}_{}", &hex[..12])
}

/// Chemin par défaut du journal structuré rotatif (`<desktop_data>/logs/events.jsonl`).
pub fn default_events_log_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?
        .join("logs")
        .join("events.jsonl"))
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

/// Émet un événement JSONL structuré dans le journal par défaut (no-op en `#[cfg(test)]`).
pub fn emit_event(level: &str, component: &str, event: &str, trace_id: &str, fields: Value) {
    #[cfg(test)]
    {
        let _ = (level, component, event, trace_id, fields);
    }
    #[cfg(not(test))]
    {
        if let Ok(path) = default_events_log_path() {
            let _ = emit_event_to_path(
                &path,
                MAX_EVENTS_LOG_BYTES,
                level,
                component,
                event,
                trace_id,
                fields,
            );
        }
    }
}

/// Écrit une ligne JSONL bornée sur `path` avec rotation automatique vers `<path>.1`.
pub fn emit_event_to_path(
    path: &Path,
    max_bytes: u64,
    level: &str,
    component: &str,
    event: &str,
    trace_id: &str,
    fields: Value,
) -> Result<(), String> {
    let record = json!({
        "ts_ms": now_unix_ms(),
        "pid": std::process::id(),
        "level": level,
        "component": component,
        "event": event,
        "trace_id": trace_id,
        "fields": sanitize_fields(fields),
    });
    let mut line = serde_json::to_string(&record)
        .map_err(|e| format!("Sérialisation événement JSONL impossible : {e}"))?;
    line.push('\n');

    let _guard = write_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier logs impossible : {e}"))?;
    }
    if max_bytes > 0
        && let Ok(meta) = fs::metadata(path)
        && meta.len().saturating_add(line.len() as u64) > max_bytes
    {
        let backup = rotated_log_path(path);
        let _ = fs::remove_file(&backup);
        let _ = fs::rename(path, &backup);
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("Ouverture journal JSONL impossible : {e}"))?;
    file.write_all(line.as_bytes())
        .map_err(|e| format!("Écriture journal JSONL impossible : {e}"))?;
    Ok(())
}

fn rotated_log_path(path: &Path) -> PathBuf {
    let mut raw = path.as_os_str().to_os_string();
    raw.push(".1");
    PathBuf::from(raw)
}

fn sanitize_fields(value: Value) -> Value {
    match value {
        Value::String(text) => {
            if text.chars().count() > 512 {
                let truncated: String = text.chars().take(509).collect();
                Value::String(format!("{truncated}..."))
            } else {
                Value::String(text)
            }
        }
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if lower.contains("token")
                    || lower.contains("secret")
                    || lower.contains("password")
                    || lower.contains("app_key")
                    || lower.contains("api_key")
                {
                    out.insert(k, Value::String("[redacted]".to_owned()));
                } else {
                    out.insert(k, sanitize_fields(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().take(32).map(sanitize_fields).collect()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonl_event_appends_structured_record_and_redacts_secrets() {
        let dir = std::env::temp_dir().join(format!("tc-obs-{}", Uuid::new_v4()));
        let path = dir.join("events.jsonl");
        let trace_id = new_trace_id("rpc");
        assert!(trace_id.starts_with("rpc_"));
        assert_eq!(trace_id.len(), 16);

        emit_event_to_path(
            &path,
            MAX_EVENTS_LOG_BYTES,
            "error",
            "ui_bridge.rpc",
            "rpc.error",
            &trace_id,
            json!({
                "method": "studio.export",
                "api_key": "super-secret-value",
                "elapsed_ms": 42
            }),
        )
        .expect("emit jsonl event");

        let raw = fs::read_to_string(&path).expect("read jsonl");
        let parsed: Value = serde_json::from_str(raw.trim()).expect("valid jsonl line");
        assert_eq!(parsed["level"], "error");
        assert_eq!(parsed["component"], "ui_bridge.rpc");
        assert_eq!(parsed["event"], "rpc.error");
        assert_eq!(parsed["trace_id"], trace_id);
        assert_eq!(parsed["fields"]["api_key"], "[redacted]");
        assert_eq!(parsed["fields"]["elapsed_ms"], 42);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn jsonl_event_rotates_file_when_exceeding_max_bytes() {
        let dir = std::env::temp_dir().join(format!("tc-obs-rot-{}", Uuid::new_v4()));
        let path = dir.join("events.jsonl");
        for idx in 0..4 {
            emit_event_to_path(
                &path,
                220,
                "info",
                "dispatch_supervisor",
                "job.completed",
                &format!("job_{idx:012}"),
                json!({ "idx": idx }),
            )
            .expect("emit rotating event");
        }
        assert!(path.is_file());
        assert!(rotated_log_path(&path).is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
