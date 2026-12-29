//! Guetteur ciblé `_assisted_inbox/` (Lot C) :
//! - Actif uniquement lorsqu'au moins un job `queued` ou `armed` attend dans la file multi-projets ;
//! - Ne lance JAMAIS de synchronisation 3-voies complète ;
//! - Double passe de stabilité (taille + date) pour ne jamais ingérer un fichier Drive en cours d'écriture ;
//! - Routage déterministe par préfixe `apj_<id>__*.{mp4,webm,mov,png,jpg,webp,wav,mp3}` ;
//! - Anti-doublon persisté dans `assisted_inbox_ingested`.

use super::contract::ASSISTED_INBOX_FOLDER;
use super::store::AssistedGenerationStore;
use crate::google_drive::load_config;
use crate::storage::Database;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Default)]
pub struct AssistedInboxStabilityTracker {
    /// Clé = path -> (size_bytes, modified_ms, consecutive_stable_hits)
    seen: HashMap<String, (u64, i64, u32)>,
}

impl AssistedInboxStabilityTracker {
    pub fn observe(&mut self, key: &str, size_bytes: u64, modified_ms: i64, require_two: bool) -> bool {
        let entry = self
            .seen
            .entry(key.to_owned())
            .or_insert((size_bytes, modified_ms, 0));
        if entry.0 == size_bytes && entry.1 == modified_ms {
            entry.2 = entry.2.saturating_add(1);
        } else {
            entry.0 = size_bytes;
            entry.1 = modified_ms;
            entry.2 = 1;
        }
        !require_two || entry.2 >= 2
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistedInboxPollReport {
    pub skipped_no_pending_jobs: bool,
    pub inbox_dir: Option<String>,
    pub entries_scanned: usize,
    pub pending_stability: usize,
    pub delivered_job_ids: Vec<String>,
    pub unmatched_files: Vec<String>,
    pub errors: Vec<String>,
}

/// Résout le dossier local `_assisted_inbox/` sous la racine Google Drive configurée (si Drive Desktop est monté).
pub fn resolve_default_assisted_inbox_dir() -> Option<PathBuf> {
    let db = Database::open().ok()?;
    let cfg = load_config(&db).ok()?;
    let raw = cfg.desktop_root_path.trim();
    if raw.is_empty() {
        return None;
    }
    let root = PathBuf::from(raw);
    if !root.is_dir() {
        return None;
    }
    Some(root.join(ASSISTED_INBOX_FOLDER))
}

/// Extrait un identifiant `apj_<hex>` depuis un nom de fichier (`apj_0123456789ab__clip.mp4`).
pub fn extract_job_id_from_filename(filename: &str) -> Option<String> {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())?
        .trim();
    let lower = stem.to_ascii_lowercase();
    let rest = lower.strip_prefix("apj_")?;
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if token.len() >= 8 {
        Some(format!("apj_{token}"))
    } else {
        None
    }
}

pub fn poll_assisted_inbox_once(
    store: &mut AssistedGenerationStore,
    tracker: &mut AssistedInboxStabilityTracker,
    inbox_dir_override: Option<&Path>,
    media_root_override: Option<&Path>,
    require_two_passes: bool,
) -> Result<AssistedInboxPollReport, String> {
    let mut report = AssistedInboxPollReport::default();
    if !store.has_pending_jobs() {
        report.skipped_no_pending_jobs = true;
        return Ok(report);
    }

    let inbox_dir = match inbox_dir_override {
        Some(p) => p.to_path_buf(),
        None => match resolve_default_assisted_inbox_dir() {
            Some(p) => p,
            None => return Ok(report),
        },
    };
    report.inbox_dir = Some(inbox_dir.to_string_lossy().into_owned());
    if !inbox_dir.is_dir() {
        return Ok(report);
    }

    let entries = fs::read_dir(&inbox_dir)
        .map_err(|e| format!("Lecture {} impossible : {e}", inbox_dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if filename.starts_with('.') || filename.ends_with(".part") || filename.ends_with(".tmp") {
            continue;
        }
        report.entries_scanned += 1;

        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        if size == 0 {
            continue;
        }
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let key = format!("{filename}:{size}:{modified_ms}");
        if store.is_inbox_entry_ingested(&key) {
            continue;
        }
        if !tracker.observe(&path.to_string_lossy(), size, modified_ms, require_two_passes) {
            report.pending_stability += 1;
            continue;
        }

        let Some(job_id) = extract_job_id_from_filename(filename) else {
            report.unmatched_files.push(filename.to_owned());
            continue;
        };
        match store.deliver_file(&job_id, &path, "drive_inbox", media_root_override) {
            Ok(delivered) => {
                let _ = store.record_inbox_ingested(&key, &job_id, &delivered.sha256);
                report.delivered_job_ids.push(job_id);
            }
            Err(err) => {
                report.errors.push(format!("{filename}: {err}"));
            }
        }
    }
    Ok(report)
}
