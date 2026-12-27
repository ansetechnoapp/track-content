//! Politique de rétention et nettoyage disque configurable (0 suppression par défaut).
//!
//! Garde-fous stricts :
//! - aucune suppression hors de `voice-studio-work/` ;
//! - aucune suppression d'une session `running` / `queued` ;
//! - `mode = "manual"` par défaut : aucun effacement automatique.

use super::store::{VoiceSessionRecord, VoiceStudioStore, now_ms, voice_studio_media_root};
use super::{VoiceError, VoiceResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DAY_MS: i64 = 86_400_000;
const AUTO_CLEANUP_INTERVAL_MS: i64 = 6 * 3_600_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceRetentionPolicy {
    pub account_id: String,
    pub mode: String,
    pub retention_days: u32,
    pub max_takes_per_project: u32,
    pub protect_pinned: bool,
    pub protect_inserted: bool,
    pub last_auto_cleanup_ms: i64,
    pub updated_at_ms: i64,
}

impl VoiceRetentionPolicy {
    /// Valeur par défaut impérative : manuel, 30 jours, 0 suppression.
    pub fn default_for(account_id: &str) -> Self {
        Self {
            account_id: account_id.to_owned(),
            mode: "manual".to_owned(),
            retention_days: 30,
            max_takes_per_project: 0,
            protect_pinned: true,
            protect_inserted: true,
            last_auto_cleanup_ms: 0,
            updated_at_ms: 0,
        }
    }

    pub fn normalized(mut self) -> Self {
        if self.mode != "auto" {
            self.mode = "manual".to_owned();
        }
        self.retention_days = self.retention_days.clamp(1, 365);
        if self.max_takes_per_project != 0 {
            self.max_takes_per_project = self.max_takes_per_project.clamp(5, 500);
        }
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStorageStats {
    pub total_sessions: usize,
    pub completed_sessions: usize,
    pub pinned_sessions: usize,
    pub inserted_sessions: usize,
    pub uninserted_sessions: usize,
    pub total_disk_bytes: u64,
    pub preview_cache_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceCleanupReport {
    pub dry_run: bool,
    pub policy: VoiceRetentionPolicy,
    pub stats_before: VoiceStorageStats,
    pub eligible_session_ids: Vec<String>,
    pub deleted_session_ids: Vec<String>,
    pub skipped_active_ids: Vec<String>,
    pub estimated_reclaim_bytes: u64,
    pub reclaimed_bytes: u64,
    pub orphan_dirs_cleaned: usize,
}

fn work_root() -> PathBuf {
    voice_studio_media_root().join("voice-studio-work")
}

fn preview_root() -> PathBuf {
    voice_studio_media_root().join("voice-previews")
}

/// `Some(dir)` uniquement pour un nom de session `vs_*` strictement sûr dans `work_root`.
fn safe_session_dir_in(work_root: &Path, session_id: &str) -> Option<PathBuf> {
    if !session_id.starts_with("vs_") {
        return None;
    }
    if session_id.is_empty()
        || !session_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let dir = work_root.join(session_id);
    if dir.parent() != Some(work_root) {
        return None;
    }
    Some(dir)
}

fn remove_safe_session_dir(work_root: &Path, session_id: &str) -> u64 {
    let Some(dir) = safe_session_dir_in(work_root, session_id) else {
        return 0;
    };
    if !dir.exists() {
        return 0;
    }
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return 0;
    }
    let (Ok(canon_root), Ok(canon_dir)) = (
        std::fs::canonicalize(work_root),
        std::fs::canonicalize(&dir),
    ) else {
        return 0;
    };
    if !canon_dir.starts_with(&canon_root) || canon_dir == canon_root {
        return 0;
    }
    let bytes = dir_size_bytes(&canon_dir);
    if std::fs::remove_dir_all(&canon_dir).is_ok() {
        bytes
    } else {
        0
    }
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            total += dir_size_bytes(&path);
        } else if let Ok(metadata) = entry.metadata() {
            total += metadata.len();
        }
    }
    total
}

fn storage_stats_in(
    store: &VoiceStudioStore,
    work_root: &Path,
    preview_root: &Path,
) -> VoiceResult<VoiceStorageStats> {
    let sessions = store.list_all_sessions()?;
    let mut total_disk_bytes = 0u64;
    for session in &sessions {
        if let Some(dir) = safe_session_dir_in(work_root, &session.session_id) {
            total_disk_bytes += dir_size_bytes(&dir);
        }
    }
    Ok(VoiceStorageStats {
        total_sessions: sessions.len(),
        completed_sessions: sessions
            .iter()
            .filter(|session| session.status == "completed")
            .count(),
        pinned_sessions: sessions.iter().filter(|session| session.pinned).count(),
        inserted_sessions: sessions
            .iter()
            .filter(|session| session.inserted_count > 0)
            .count(),
        uninserted_sessions: sessions
            .iter()
            .filter(|session| session.inserted_count == 0)
            .count(),
        total_disk_bytes,
        preview_cache_bytes: dir_size_bytes(preview_root),
    })
}

pub fn storage_stats(store: &VoiceStudioStore) -> VoiceResult<VoiceStorageStats> {
    storage_stats_in(store, &work_root(), &preview_root())
}

fn is_active(session: &VoiceSessionRecord) -> bool {
    matches!(session.status.as_str(), "running" | "queued")
}

fn is_protected(session: &VoiceSessionRecord, policy: &VoiceRetentionPolicy) -> bool {
    (policy.protect_pinned
        && (session.pinned || matches!(session.review_status.as_str(), "approved" | "shortlist")))
        || (policy.protect_inserted && session.inserted_count > 0)
        || is_active(session)
}

fn eligible_ids(
    sessions: &[VoiceSessionRecord],
    policy: &VoiceRetentionPolicy,
    now: i64,
) -> (Vec<String>, Vec<String>) {
    let mut eligible: Vec<String> = Vec::new();
    let mut skipped_active: Vec<String> = Vec::new();
    let retention_ms = (policy.retention_days as i64) * DAY_MS;

    for session in sessions {
        if is_active(session) {
            skipped_active.push(session.session_id.clone());
            continue;
        }
        if is_protected(session, policy) {
            continue;
        }
        if now - session.created_at_ms >= retention_ms {
            eligible.push(session.session_id.clone());
        }
    }

    if policy.max_takes_per_project > 0 {
        let mut by_project: BTreeMap<&str, Vec<&VoiceSessionRecord>> = BTreeMap::new();
        for session in sessions {
            by_project
                .entry(session.project_id.as_str())
                .or_default()
                .push(session);
        }
        for (_, mut group) in by_project {
            group.sort_by(|a, b| b.created_at_ms.cmp(&a.created_at_ms));
            for (index, session) in group.iter().enumerate() {
                if index >= policy.max_takes_per_project as usize
                    && !is_protected(session, policy)
                    && !eligible.iter().any(|id| id == &session.session_id)
                {
                    eligible.push(session.session_id.clone());
                }
            }
        }
    }

    (eligible, skipped_active)
}

fn cleanup_orphan_dirs_in(work_root: &Path, remaining: &[VoiceSessionRecord]) -> usize {
    let Ok(entries) = std::fs::read_dir(work_root) else {
        return 0;
    };
    let mut cleaned = 0usize;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if safe_session_dir_in(work_root, &name).is_none() {
            continue;
        }
        if remaining.iter().any(|session| session.session_id == name) {
            continue;
        }
        let _ = remove_safe_session_dir(work_root, &name);
        cleaned += 1;
    }
    cleaned
}

/// Nettoyage par politique ; `dry_run = true` ne supprime rien.
pub(crate) fn run_cleanup_in_roots(
    store: &VoiceStudioStore,
    policy: &VoiceRetentionPolicy,
    dry_run: bool,
    work_root: &Path,
    preview_root: &Path,
) -> VoiceResult<VoiceCleanupReport> {
    let policy = policy.clone().normalized();
    let stats_before = storage_stats_in(store, work_root, preview_root)?;
    let sessions = store.list_all_sessions()?;
    let (eligible, skipped_active_ids) = eligible_ids(&sessions, &policy, now_ms());

    let mut estimated_reclaim_bytes = 0u64;
    for id in &eligible {
        if let Some(dir) = safe_session_dir_in(work_root, id) {
            estimated_reclaim_bytes += dir_size_bytes(&dir);
        }
    }

    let mut deleted_session_ids = Vec::new();
    let mut reclaimed_bytes = 0u64;

    if !dry_run {
        for id in &eligible {
            reclaimed_bytes += remove_safe_session_dir(work_root, id);
            if store.delete_session_row(id)?.is_some() {
                deleted_session_ids.push(id.clone());
            }
        }
    }

    let remaining = store.list_all_sessions()?;
    let orphan_dirs_cleaned = if dry_run {
        0
    } else {
        cleanup_orphan_dirs_in(work_root, &remaining)
    };

    let mut applied_policy = policy;
    if !dry_run {
        applied_policy.last_auto_cleanup_ms = now_ms();
        applied_policy.updated_at_ms = now_ms();
        store.upsert_retention_policy(&applied_policy)?;
    }

    Ok(VoiceCleanupReport {
        dry_run,
        policy: applied_policy,
        stats_before,
        eligible_session_ids: eligible,
        deleted_session_ids,
        skipped_active_ids,
        estimated_reclaim_bytes,
        reclaimed_bytes,
        orphan_dirs_cleaned,
    })
}

/// Nettoyage par politique ; `dry_run = true` ne supprime rien.
pub fn run_cleanup(
    store: &VoiceStudioStore,
    policy: &VoiceRetentionPolicy,
    dry_run: bool,
) -> VoiceResult<VoiceCleanupReport> {
    run_cleanup_in_roots(store, policy, dry_run, &work_root(), &preview_root())
}

/// Suppression manuelle sélective : refuse les prises actives.
pub(crate) fn delete_sessions_now_in_root(
    store: &VoiceStudioStore,
    session_ids: &[String],
    work_root: &Path,
) -> VoiceResult<Value> {
    if session_ids.is_empty() {
        return Err(VoiceError::invalid("Aucune prise à supprimer."));
    }
    if session_ids.len() > 100 {
        return Err(VoiceError::invalid("Maximum 100 prises par suppression."));
    }
    let mut deleted = Vec::new();
    let mut skipped_active = Vec::new();
    let mut not_found = Vec::new();
    let mut reclaimed_bytes = 0u64;

    for id in session_ids {
        let Some(session) = store.get_session(id)? else {
            not_found.push(id.clone());
            continue;
        };
        if is_active(&session) {
            skipped_active.push(id.clone());
            continue;
        }
        reclaimed_bytes += remove_safe_session_dir(work_root, id);
        store.delete_session_row(id)?;
        deleted.push(id.clone());
    }

    Ok(json!({
        "ok": true,
        "deletedSessionIds": deleted,
        "skippedActiveIds": skipped_active,
        "notFoundIds": not_found,
        "reclaimedBytes": reclaimed_bytes,
    }))
}

/// Suppression manuelle sélective : refuse les prises actives.
pub fn delete_sessions_now(store: &VoiceStudioStore, session_ids: &[String]) -> VoiceResult<Value> {
    delete_sessions_now_in_root(store, session_ids, &work_root())
}

/// Déclencheur automatique non intrusif (au plus une fois toutes les 6 heures).
pub fn maybe_run_auto_cleanup(
    store: &VoiceStudioStore,
    account_id: &str,
) -> VoiceResult<Option<VoiceCleanupReport>> {
    let policy = store.get_retention_policy(account_id)?.normalized();
    if policy.mode != "auto" {
        return Ok(None);
    }
    let now = now_ms();
    if now - policy.last_auto_cleanup_ms < AUTO_CLEANUP_INTERVAL_MS {
        return Ok(None);
    }
    run_cleanup(store, &policy, false).map(Some)
}
