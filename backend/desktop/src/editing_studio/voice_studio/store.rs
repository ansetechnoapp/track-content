//! Persistance SQLite auto-initialisée pour Voice Studio 0 €.
//!
//! 0 octet ajouté dans `src/storage.rs` : les 4 tables sont créées automatiquement
//! à l'ouverture (`voice_studio_profiles`, `voice_studio_library_cache`,
//! `voice_studio_sessions`, `voice_studio_quota_log`).

mod channel_presets;

pub use channel_presets::{
    CHANNEL_VOICE_MAX_PRIMARY, ChannelVoicePreset, ChannelVoicePresetInput, ROLE_FALLBACK,
    ROLE_PRIMARY,
};

use super::retention::VoiceRetentionPolicy;
use super::{VoiceError, VoiceErrorKind, VoiceResult};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const LIBRARY_CACHE_TTL_MS: i64 = 24 * 60 * 60 * 1_000;

/// Liste de colonnes commune à toutes les lectures de `voice_studio_sessions`.
const SESSION_COLUMNS: &str = "session_id, project_id, composition_id, provider, model, voice_id, \
     style, status, total_chunks, completed_chunks, chunks_json, options_json, output_wav_path, \
     duration_sec, measured_lufs, true_peak_db, last_error, created_at_ms, updated_at_ms, \
     batch_id, purpose, pinned, inserted_count, fingerprint, display_label, review_status, review_note";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceProfileRecord {
    pub profile_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub provider: String,
    pub voice_id: String,
    pub display_name: String,
    pub mode: String,
    pub base_voice: Option<String>,
    pub design_prompt: Option<String>,
    pub default_style: Option<String>,
    pub sample_path: Option<String>,
    pub is_channel_default: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSessionChunk {
    pub index: usize,
    pub text: String,
    pub style: Option<String>,
    pub wav_path: Option<String>,
    pub status: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSessionRecord {
    pub session_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub provider: String,
    pub model: String,
    pub voice_id: String,
    pub style: Option<String>,
    pub status: String,
    pub total_chunks: usize,
    pub completed_chunks: usize,
    pub chunks_json: String,
    pub options_json: String,
    pub output_wav_path: Option<String>,
    pub duration_sec: Option<f64>,
    pub measured_lufs: Option<f64>,
    pub true_peak_db: Option<f64>,
    pub last_error: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub purpose: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub inserted_count: usize,
    #[serde(default)]
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub display_label: Option<String>,
    /// Curation éditoriale : `inbox` | `shortlist` | `approved` | `rejected`.
    /// Écrite uniquement par `set_session_review`, jamais par `upsert_session`.
    #[serde(default)]
    pub review_status: String,
    #[serde(default)]
    pub review_note: String,
}

pub const REVIEW_STATUSES: [&str; 4] = ["inbox", "shortlist", "approved", "rejected"];
const MAX_REVIEW_NOTE_CHARS: usize = 280;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceBatchRecord {
    pub batch_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub provider: String,
    pub model: String,
    pub purpose: String,
    pub status: String,
    pub total_items: usize,
    pub completed_items: usize,
    pub failed_items: usize,
    pub pacing_ms: u64,
    pub concurrency: usize,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// Filtre optionnel du chutier multi-sélection.
#[derive(Clone, Debug, Default)]
pub struct SessionListFilter {
    pub project_id: Option<String>,
    pub provider: Option<String>,
    pub batch_id: Option<String>,
    pub pinned_only: bool,
    pub uninserted_only: bool,
    pub search: Option<String>,
    pub limit: usize,
    pub sort: Option<String>,
    pub review_status: Option<String>,
}

pub struct VoiceStudioStore {
    conn: Connection,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn today_utc_day() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn voice_studio_data_dir() -> PathBuf {
    if let Ok(root) = crate::desktop_data::root() {
        return root;
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".track-content")
        .join("TrackContent")
        .join("Desktop")
}

/// Racine média contrôlée sous `Desktop/editing-studio/` pour que `/api/media`
/// serve nativement les aperçus audio de l'onglet Voix et de VoiceLabModal.
pub fn voice_studio_media_root() -> PathBuf {
    voice_studio_data_dir().join("editing-studio")
}

impl VoiceStudioStore {
    pub fn open() -> VoiceResult<Self> {
        let dir = voice_studio_data_dir();
        std::fs::create_dir_all(&dir).map_err(|e| {
            VoiceError::new(
                "store_open_failed",
                format!("Impossible de créer le dossier Voice Studio : {e}"),
                VoiceErrorKind::StoreError,
            )
        })?;
        let db_path = dir.join("voice_studio.db");
        let conn = Connection::open(db_path).map_err(|e| {
            VoiceError::new(
                "store_open_failed",
                format!("Ouverture SQLite Voice Studio impossible : {e}"),
                VoiceErrorKind::StoreError,
            )
        })?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> VoiceResult<Self> {
        let conn = Connection::open_in_memory().map_err(|e| {
            VoiceError::new(
                "store_open_failed",
                format!("Ouverture SQLite mémoire impossible : {e}"),
                VoiceErrorKind::StoreError,
            )
        })?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> VoiceResult<()> {
        self.conn
            .execute_batch(
                "
                CREATE TABLE IF NOT EXISTS voice_studio_profiles (
                    profile_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    voice_id TEXT NOT NULL,
                    display_name TEXT NOT NULL,
                    mode TEXT NOT NULL,
                    base_voice TEXT,
                    design_prompt TEXT,
                    default_style TEXT,
                    sample_path TEXT,
                    is_channel_default INTEGER NOT NULL DEFAULT 0,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS voice_studio_library_cache (
                    cache_key TEXT PRIMARY KEY,
                    payload_json TEXT NOT NULL,
                    fetched_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS voice_studio_sessions (
                    session_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    model TEXT NOT NULL,
                    voice_id TEXT NOT NULL,
                    style TEXT,
                    status TEXT NOT NULL,
                    total_chunks INTEGER NOT NULL,
                    completed_chunks INTEGER NOT NULL,
                    chunks_json TEXT NOT NULL,
                    options_json TEXT NOT NULL DEFAULT '{}',
                    output_wav_path TEXT,
                    duration_sec REAL,
                    measured_lufs REAL,
                    true_peak_db REAL,
                    last_error TEXT,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    batch_id TEXT,
                    purpose TEXT NOT NULL DEFAULT 'audition',
                    pinned INTEGER NOT NULL DEFAULT 0,
                    inserted_count INTEGER NOT NULL DEFAULT 0,
                    fingerprint TEXT,
                    display_label TEXT
                );
                CREATE TABLE IF NOT EXISTS voice_studio_batches (
                    batch_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    model TEXT NOT NULL,
                    purpose TEXT NOT NULL,
                    status TEXT NOT NULL,
                    total_items INTEGER NOT NULL,
                    completed_items INTEGER NOT NULL,
                    failed_items INTEGER NOT NULL,
                    pacing_ms INTEGER NOT NULL,
                    concurrency INTEGER NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS voice_studio_retention_policy (
                    account_id TEXT PRIMARY KEY,
                    mode TEXT NOT NULL DEFAULT 'manual',
                    retention_days INTEGER NOT NULL DEFAULT 30,
                    max_takes_per_project INTEGER NOT NULL DEFAULT 0,
                    protect_pinned INTEGER NOT NULL DEFAULT 1,
                    protect_inserted INTEGER NOT NULL DEFAULT 1,
                    last_auto_cleanup_ms INTEGER NOT NULL DEFAULT 0,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS voice_studio_quota_log (
                    day_utc TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    model TEXT NOT NULL,
                    request_count INTEGER NOT NULL DEFAULT 0,
                    char_count INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY(day_utc, provider, model)
                );
                ",
            )
            .map_err(|e| {
                VoiceError::new(
                    "store_schema_failed",
                    format!("Initialisation schéma Voice Studio impossible : {e}"),
                    VoiceErrorKind::StoreError,
                )
            })?;
        self.conn
            .execute_batch(channel_presets::CHANNEL_PRESETS_SCHEMA)
            .map_err(|e| {
                VoiceError::new(
                    "store_schema_failed",
                    format!("Initialisation du Top Voix par Niche impossible : {e}"),
                    VoiceErrorKind::StoreError,
                )
            })?;
        let _ = self.conn.execute(
            "ALTER TABLE voice_studio_sessions ADD COLUMN options_json TEXT NOT NULL DEFAULT '{}'",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE voice_studio_sessions ADD COLUMN duration_sec REAL",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE voice_studio_sessions ADD COLUMN measured_lufs REAL",
            [],
        );
        let _ = self.conn.execute(
            "ALTER TABLE voice_studio_sessions ADD COLUMN true_peak_db REAL",
            [],
        );
        for statement in [
            "ALTER TABLE voice_studio_sessions ADD COLUMN batch_id TEXT",
            "ALTER TABLE voice_studio_sessions ADD COLUMN purpose TEXT NOT NULL DEFAULT 'audition'",
            "ALTER TABLE voice_studio_sessions ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE voice_studio_sessions ADD COLUMN inserted_count INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE voice_studio_sessions ADD COLUMN fingerprint TEXT",
            "ALTER TABLE voice_studio_sessions ADD COLUMN display_label TEXT",
            "ALTER TABLE voice_studio_sessions ADD COLUMN review_status TEXT NOT NULL DEFAULT 'inbox'",
            "ALTER TABLE voice_studio_sessions ADD COLUMN review_note TEXT NOT NULL DEFAULT ''",
        ] {
            let _ = self.conn.execute(statement, []);
        }
        Ok(())
    }

    pub fn upsert_profile(&self, profile: &VoiceProfileRecord) -> VoiceResult<()> {
        if profile.is_channel_default {
            self.conn
                .execute(
                    "UPDATE voice_studio_profiles SET is_channel_default = 0 WHERE account_id = ?1",
                    params![profile.account_id],
                )
                .map_err(|e| {
                    VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
                })?;
        }
        self.conn
            .execute(
                "INSERT INTO voice_studio_profiles (
                    profile_id, account_id, channel_id, provider, voice_id, display_name,
                    mode, base_voice, design_prompt, default_style, sample_path,
                    is_channel_default, created_at_ms, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(profile_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    default_style = excluded.default_style,
                    sample_path = excluded.sample_path,
                    is_channel_default = excluded.is_channel_default,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    profile.profile_id,
                    profile.account_id,
                    profile.channel_id,
                    profile.provider,
                    profile.voice_id,
                    profile.display_name,
                    profile.mode,
                    profile.base_voice,
                    profile.design_prompt,
                    profile.default_style,
                    profile.sample_path,
                    if profile.is_channel_default { 1 } else { 0 },
                    profile.created_at_ms,
                    profile.updated_at_ms,
                ],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    pub fn list_profiles(&self, account_id: &str) -> VoiceResult<Vec<VoiceProfileRecord>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT profile_id, account_id, channel_id, provider, voice_id, display_name,
                        mode, base_voice, design_prompt, default_style, sample_path,
                        is_channel_default, created_at_ms, updated_at_ms
                 FROM voice_studio_profiles
                 WHERE account_id = ?1
                 ORDER BY is_channel_default DESC, updated_at_ms DESC",
            )
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let rows = stmt
            .query_map(params![account_id], |row| {
                Ok(VoiceProfileRecord {
                    profile_id: row.get(0)?,
                    account_id: row.get(1)?,
                    channel_id: row.get(2)?,
                    provider: row.get(3)?,
                    voice_id: row.get(4)?,
                    display_name: row.get(5)?,
                    mode: row.get(6)?,
                    base_voice: row.get(7)?,
                    design_prompt: row.get(8)?,
                    default_style: row.get(9)?,
                    sample_path: row.get(10)?,
                    is_channel_default: row.get::<_, i64>(11)? != 0,
                    created_at_ms: row.get(12)?,
                    updated_at_ms: row.get(13)?,
                })
            })
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?);
        }
        Ok(out)
    }

    pub fn default_profile_for_account(
        &self,
        account_id: &str,
    ) -> VoiceResult<Option<VoiceProfileRecord>> {
        Ok(self
            .list_profiles(account_id)?
            .into_iter()
            .find(|p| p.is_channel_default))
    }

    pub fn set_default_profile(&self, account_id: &str, profile_id: &str) -> VoiceResult<()> {
        self.conn
            .execute(
                "UPDATE voice_studio_profiles SET is_channel_default = 0 WHERE account_id = ?1",
                params![account_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let changed = self
            .conn
            .execute(
                "UPDATE voice_studio_profiles SET is_channel_default = 1, updated_at_ms = ?1
                 WHERE account_id = ?2 AND profile_id = ?3",
                params![now_ms(), account_id, profile_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        if changed == 0 {
            return Err(VoiceError::new(
                "profile_not_found",
                format!("Profil vocal introuvable : {profile_id}"),
                VoiceErrorKind::NotFound,
            ));
        }
        Ok(())
    }

    pub fn delete_profile(
        &self,
        account_id: &str,
        profile_id: &str,
    ) -> VoiceResult<Option<VoiceProfileRecord>> {
        let existing = self
            .list_profiles(account_id)?
            .into_iter()
            .find(|p| p.profile_id == profile_id);
        self.conn
            .execute(
                "DELETE FROM voice_studio_profiles WHERE account_id = ?1 AND profile_id = ?2",
                params![account_id, profile_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(existing)
    }

    pub fn get_library_cache(&self, cache_key: &str) -> VoiceResult<Option<String>> {
        let row: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT payload_json, fetched_at_ms FROM voice_studio_library_cache WHERE cache_key = ?1",
                params![cache_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        match row {
            Some((payload, fetched_at_ms)) if now_ms() - fetched_at_ms <= LIBRARY_CACHE_TTL_MS => {
                Ok(Some(payload))
            }
            _ => Ok(None),
        }
    }

    pub fn set_library_cache(&self, cache_key: &str, payload_json: &str) -> VoiceResult<()> {
        self.conn
            .execute(
                "INSERT INTO voice_studio_library_cache (cache_key, payload_json, fetched_at_ms)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(cache_key) DO UPDATE SET
                    payload_json = excluded.payload_json,
                    fetched_at_ms = excluded.fetched_at_ms",
                params![cache_key, payload_json, now_ms()],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    pub fn upsert_session(&self, session: &VoiceSessionRecord) -> VoiceResult<()> {
        self.conn
            .execute(
                "INSERT INTO voice_studio_sessions (
                    session_id, project_id, composition_id, provider, model, voice_id, style,
                    status, total_chunks, completed_chunks, chunks_json, options_json,
                    output_wav_path, duration_sec, measured_lufs, true_peak_db,
                    last_error, created_at_ms, updated_at_ms, batch_id, purpose, pinned,
                    inserted_count, fingerprint, display_label
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)
                 ON CONFLICT(session_id) DO UPDATE SET
                    status = excluded.status,
                    completed_chunks = excluded.completed_chunks,
                    chunks_json = excluded.chunks_json,
                    options_json = excluded.options_json,
                    output_wav_path = excluded.output_wav_path,
                    duration_sec = excluded.duration_sec,
                    measured_lufs = excluded.measured_lufs,
                    true_peak_db = excluded.true_peak_db,
                    last_error = excluded.last_error,
                    updated_at_ms = excluded.updated_at_ms,
                    batch_id = excluded.batch_id,
                    purpose = excluded.purpose,
                    pinned = excluded.pinned,
                    inserted_count = excluded.inserted_count,
                    fingerprint = excluded.fingerprint,
                    display_label = excluded.display_label",
                params![
                    session.session_id,
                    session.project_id,
                    session.composition_id,
                    session.provider,
                    session.model,
                    session.voice_id,
                    session.style,
                    session.status,
                    session.total_chunks as i64,
                    session.completed_chunks as i64,
                    session.chunks_json,
                    session.options_json,
                    session.output_wav_path,
                    session.duration_sec,
                    session.measured_lufs,
                    session.true_peak_db,
                    session.last_error,
                    session.created_at_ms,
                    session.updated_at_ms,
                    session.batch_id,
                    if session.purpose.is_empty() { "audition".to_owned() } else { session.purpose.clone() },
                    if session.pinned { 1 } else { 0 },
                    session.inserted_count as i64,
                    session.fingerprint,
                    session.display_label,
                ],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    fn session_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<VoiceSessionRecord> {
        Ok(VoiceSessionRecord {
            session_id: row.get(0)?,
            project_id: row.get(1)?,
            composition_id: row.get(2)?,
            provider: row.get(3)?,
            model: row.get(4)?,
            voice_id: row.get(5)?,
            style: row.get(6)?,
            status: row.get(7)?,
            total_chunks: row.get::<_, i64>(8)?.max(0) as usize,
            completed_chunks: row.get::<_, i64>(9)?.max(0) as usize,
            chunks_json: row.get(10)?,
            options_json: row.get(11)?,
            output_wav_path: row.get(12)?,
            duration_sec: row.get(13)?,
            measured_lufs: row.get(14)?,
            true_peak_db: row.get(15)?,
            last_error: row.get(16)?,
            created_at_ms: row.get(17)?,
            updated_at_ms: row.get(18)?,
            batch_id: row.get(19)?,
            purpose: row.get(20)?,
            pinned: row.get::<_, i64>(21)? != 0,
            inserted_count: row.get::<_, i64>(22)?.max(0) as usize,
            fingerprint: row.get(23)?,
            display_label: row.get(24)?,
            review_status: row.get(25)?,
            review_note: row.get(26)?,
        })
    }

    pub fn get_session(&self, session_id: &str) -> VoiceResult<Option<VoiceSessionRecord>> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions WHERE session_id = ?1"
                ),
                params![session_id],
                Self::session_from_row,
            )
            .optional()
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })
    }

    pub fn list_recent_sessions(&self, limit: usize) -> VoiceResult<Vec<VoiceSessionRecord>> {
        let mut stmt = self
            .conn
            .prepare(
                &format!(
                    "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions ORDER BY updated_at_ms DESC LIMIT ?1"
                ),
            )
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let rows = stmt
            .query_map(params![limit as i64], Self::session_from_row)
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?);
        }
        Ok(out)
    }

    pub fn record_quota_usage(
        &self,
        provider: &str,
        model: &str,
        requests: i64,
        chars: i64,
    ) -> VoiceResult<()> {
        let day = today_utc_day();
        self.conn
            .execute(
                "INSERT INTO voice_studio_quota_log (day_utc, provider, model, request_count, char_count)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(day_utc, provider, model) DO UPDATE SET
                    request_count = voice_studio_quota_log.request_count + excluded.request_count,
                    char_count = voice_studio_quota_log.char_count + excluded.char_count",
                params![day, provider, model, requests, chars],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    fn collect_sessions(
        mut stmt: rusqlite::Statement<'_>,
        args: &[&dyn rusqlite::ToSql],
    ) -> VoiceResult<Vec<VoiceSessionRecord>> {
        let rows = stmt.query_map(args, Self::session_from_row).map_err(|e| {
            VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
        })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?);
        }
        Ok(out)
    }

    pub fn list_all_sessions(&self) -> VoiceResult<Vec<VoiceSessionRecord>> {
        let stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions ORDER BY created_at_ms DESC"
            ))
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Self::collect_sessions(stmt, &[])
    }

    /// Chutier filtré et trié : épinglées d'abord, puis les plus récentes.
    pub fn list_sessions_filtered(
        &self,
        filter: &SessionListFilter,
    ) -> VoiceResult<Vec<VoiceSessionRecord>> {
        let order = if filter.sort.as_deref() == Some("created") {
            "ORDER BY created_at_ms DESC"
        } else {
            "ORDER BY pinned DESC, created_at_ms DESC"
        };
        let stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions {order}"
            ))
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let mut sessions = Self::collect_sessions(stmt, &[])?;
        let search = filter
            .search
            .as_deref()
            .map(|value| value.trim().to_lowercase())
            .filter(|value| !value.is_empty());
        sessions.retain(|session| {
            if let Some(project_id) = filter.project_id.as_deref()
                && !project_id.is_empty()
                && session.project_id != project_id
            {
                return false;
            }
            if let Some(provider) = filter.provider.as_deref()
                && !provider.is_empty()
                && session.provider != provider
            {
                return false;
            }
            if let Some(batch_id) = filter.batch_id.as_deref()
                && !batch_id.is_empty()
                && session.batch_id.as_deref() != Some(batch_id)
            {
                return false;
            }
            if filter.pinned_only && !session.pinned {
                return false;
            }
            if filter.uninserted_only && session.inserted_count > 0 {
                return false;
            }
            if let Some(status) = filter.review_status.as_deref()
                && !status.is_empty()
                && session.review_status != status
            {
                return false;
            }
            if let Some(needle) = search.as_deref() {
                let haystack = format!(
                    "{} {} {} {}",
                    session.voice_id,
                    session.display_label.clone().unwrap_or_default(),
                    session.style.clone().unwrap_or_default(),
                    session.chunks_json
                )
                .to_lowercase();
                if !haystack.contains(needle) {
                    return false;
                }
            }
            true
        });
        let limit = if filter.limit == 0 {
            100
        } else {
            filter.limit.clamp(1, 300)
        };
        sessions.truncate(limit);
        Ok(sessions)
    }

    /// Retrouve une prise déjà terminée dont le WAV existe encore sur disque.
    pub fn find_completed_by_fingerprint(
        &self,
        fingerprint: &str,
    ) -> VoiceResult<Option<VoiceSessionRecord>> {
        let stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions \
                 WHERE fingerprint = ?1 AND status = 'completed' ORDER BY created_at_ms DESC"
            ))
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let sessions = Self::collect_sessions(stmt, &[&fingerprint])?;
        Ok(sessions.into_iter().find(|session| {
            session
                .output_wav_path
                .as_deref()
                .is_some_and(|path| Path::new(path).is_file())
        }))
    }

    pub fn set_session_pinned(
        &self,
        session_id: &str,
        pinned: bool,
    ) -> VoiceResult<VoiceSessionRecord> {
        let changed = self
            .conn
            .execute(
                "UPDATE voice_studio_sessions SET pinned = ?1, updated_at_ms = ?2 WHERE session_id = ?3",
                params![if pinned { 1 } else { 0 }, now_ms(), session_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        if changed == 0 {
            return Err(VoiceError::new(
                "session_not_found",
                format!("Session vocale introuvable : {session_id}"),
                VoiceErrorKind::NotFound,
            ));
        }
        self.get_session(session_id)?.ok_or_else(|| {
            VoiceError::new(
                "session_not_found",
                format!("Session vocale introuvable : {session_id}"),
                VoiceErrorKind::NotFound,
            )
        })
    }

    /// Change le statut de curation. `note = None` conserve la note existante.
    ///
    /// Une seule `full_narration` validée par projet : les précédentes repassent en
    /// `shortlist`. `approved` / `shortlist` épinglent la prise ; la quitter la désépingle.
    pub fn set_session_review(
        &self,
        session_id: &str,
        status: &str,
        note: Option<&str>,
    ) -> VoiceResult<VoiceSessionRecord> {
        if !REVIEW_STATUSES.contains(&status) {
            return Err(VoiceError::invalid(format!(
                "Statut de curation inconnu : {status}. Attendu : inbox, shortlist, approved ou rejected."
            )));
        }
        let not_found = || {
            VoiceError::new(
                "session_not_found",
                format!("Session vocale introuvable : {session_id}"),
                VoiceErrorKind::NotFound,
            )
        };
        let write_error = |e: rusqlite::Error| {
            VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
        };
        let tx = self.conn.unchecked_transaction().map_err(write_error)?;
        let current = self.get_session(session_id)?.ok_or_else(not_found)?;
        let curated = matches!(status, "approved" | "shortlist");
        let was_curated = matches!(current.review_status.as_str(), "approved" | "shortlist");
        let pinned = curated || (current.pinned && !was_curated && status != "rejected");
        let note: String = note
            .map(|value| value.trim().chars().take(MAX_REVIEW_NOTE_CHARS).collect())
            .unwrap_or(current.review_note);
        let now = now_ms();
        if status == "approved" && current.purpose == "full_narration" {
            tx.execute(
                "UPDATE voice_studio_sessions SET review_status = 'shortlist', updated_at_ms = ?1
                 WHERE project_id = ?2 AND purpose = 'full_narration'
                   AND review_status = 'approved' AND session_id <> ?3",
                params![now, current.project_id, session_id],
            )
            .map_err(write_error)?;
        }
        tx.execute(
            "UPDATE voice_studio_sessions
             SET review_status = ?1, review_note = ?2, pinned = ?3, updated_at_ms = ?4
             WHERE session_id = ?5",
            params![status, note, if pinned { 1 } else { 0 }, now, session_id],
        )
        .map_err(write_error)?;
        tx.commit().map_err(write_error)?;
        self.get_session(session_id)?.ok_or_else(not_found)
    }

    pub fn increment_session_inserted(&self, session_id: &str) -> VoiceResult<()> {
        self.conn
            .execute(
                "UPDATE voice_studio_sessions
                 SET inserted_count = inserted_count + 1, updated_at_ms = ?1
                 WHERE session_id = ?2",
                params![now_ms(), session_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    pub fn delete_session_row(&self, session_id: &str) -> VoiceResult<Option<VoiceSessionRecord>> {
        let existing = self.get_session(session_id)?;
        self.conn
            .execute(
                "DELETE FROM voice_studio_sessions WHERE session_id = ?1",
                params![session_id],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(existing)
    }

    /// Marque les sessions et lots laissés actifs par un arrêt brutal.
    pub fn mark_orphaned_running_sessions_interrupted(&self) -> VoiceResult<usize> {
        let message = "Interrompue lors de la fermeture précédente : clique sur Reprendre.";
        let changed = self
            .conn
            .execute(
                "UPDATE voice_studio_sessions
                 SET status = 'interrupted', last_error = ?1, updated_at_ms = ?2
                 WHERE status IN ('running', 'queued')",
                params![message, now_ms()],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let _ = self.conn.execute(
            "UPDATE voice_studio_batches SET status = 'interrupted', updated_at_ms = ?1
             WHERE status IN ('running', 'queued')",
            params![now_ms()],
        );
        Ok(changed)
    }

    pub fn upsert_batch(&self, batch: &VoiceBatchRecord) -> VoiceResult<()> {
        self.conn
            .execute(
                "INSERT INTO voice_studio_batches (
                    batch_id, project_id, composition_id, provider, model, purpose, status,
                    total_items, completed_items, failed_items, pacing_ms, concurrency,
                    created_at_ms, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(batch_id) DO UPDATE SET
                    status = excluded.status,
                    total_items = excluded.total_items,
                    completed_items = excluded.completed_items,
                    failed_items = excluded.failed_items,
                    pacing_ms = excluded.pacing_ms,
                    concurrency = excluded.concurrency,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    batch.batch_id,
                    batch.project_id,
                    batch.composition_id,
                    batch.provider,
                    batch.model,
                    batch.purpose,
                    batch.status,
                    batch.total_items as i64,
                    batch.completed_items as i64,
                    batch.failed_items as i64,
                    batch.pacing_ms as i64,
                    batch.concurrency as i64,
                    batch.created_at_ms,
                    batch.updated_at_ms,
                ],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    fn batch_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<VoiceBatchRecord> {
        Ok(VoiceBatchRecord {
            batch_id: row.get(0)?,
            project_id: row.get(1)?,
            composition_id: row.get(2)?,
            provider: row.get(3)?,
            model: row.get(4)?,
            purpose: row.get(5)?,
            status: row.get(6)?,
            total_items: row.get::<_, i64>(7)?.max(0) as usize,
            completed_items: row.get::<_, i64>(8)?.max(0) as usize,
            failed_items: row.get::<_, i64>(9)?.max(0) as usize,
            pacing_ms: row.get::<_, i64>(10)?.max(0) as u64,
            concurrency: row.get::<_, i64>(11)?.max(0) as usize,
            created_at_ms: row.get(12)?,
            updated_at_ms: row.get(13)?,
        })
    }

    pub fn get_batch(&self, batch_id: &str) -> VoiceResult<Option<VoiceBatchRecord>> {
        self.conn
            .query_row(
                "SELECT batch_id, project_id, composition_id, provider, model, purpose, status,
                        total_items, completed_items, failed_items, pacing_ms, concurrency,
                        created_at_ms, updated_at_ms
                 FROM voice_studio_batches WHERE batch_id = ?1",
                params![batch_id],
                Self::batch_from_row,
            )
            .optional()
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })
    }

    pub fn list_sessions_by_batch(&self, batch_id: &str) -> VoiceResult<Vec<VoiceSessionRecord>> {
        let stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SESSION_COLUMNS} FROM voice_studio_sessions \
                 WHERE batch_id = ?1 ORDER BY created_at_ms ASC"
            ))
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Self::collect_sessions(stmt, &[&batch_id])
    }

    pub fn list_recent_batches(&self, limit: usize) -> VoiceResult<Vec<VoiceBatchRecord>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT batch_id, project_id, composition_id, provider, model, purpose, status,
                        total_items, completed_items, failed_items, pacing_ms, concurrency,
                        created_at_ms, updated_at_ms
                 FROM voice_studio_batches ORDER BY updated_at_ms DESC LIMIT ?1",
            )
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let rows = stmt
            .query_map(params![limit as i64], Self::batch_from_row)
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?);
        }
        Ok(out)
    }

    /// Politique de rétention d'un compte ; `manual` par défaut, donc 0 suppression auto.
    pub fn get_retention_policy(&self, account_id: &str) -> VoiceResult<VoiceRetentionPolicy> {
        let row = self
            .conn
            .query_row(
                "SELECT account_id, mode, retention_days, max_takes_per_project,
                        protect_pinned, protect_inserted, last_auto_cleanup_ms, updated_at_ms
                 FROM voice_studio_retention_policy WHERE account_id = ?1",
                params![account_id],
                |row| {
                    Ok(VoiceRetentionPolicy {
                        account_id: row.get(0)?,
                        mode: row.get(1)?,
                        retention_days: row.get::<_, i64>(2)?.clamp(0, 365) as u32,
                        max_takes_per_project: row.get::<_, i64>(3)?.clamp(0, 500) as u32,
                        protect_pinned: row.get::<_, i64>(4)? != 0,
                        protect_inserted: row.get::<_, i64>(5)? != 0,
                        last_auto_cleanup_ms: row.get(6)?,
                        updated_at_ms: row.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(row.unwrap_or_else(|| VoiceRetentionPolicy::default_for(account_id)))
    }

    pub fn upsert_retention_policy(&self, policy: &VoiceRetentionPolicy) -> VoiceResult<()> {
        self.conn
            .execute(
                "INSERT INTO voice_studio_retention_policy (
                    account_id, mode, retention_days, max_takes_per_project,
                    protect_pinned, protect_inserted, last_auto_cleanup_ms, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(account_id) DO UPDATE SET
                    mode = excluded.mode,
                    retention_days = excluded.retention_days,
                    max_takes_per_project = excluded.max_takes_per_project,
                    protect_pinned = excluded.protect_pinned,
                    protect_inserted = excluded.protect_inserted,
                    last_auto_cleanup_ms = excluded.last_auto_cleanup_ms,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    policy.account_id,
                    policy.mode,
                    policy.retention_days as i64,
                    policy.max_takes_per_project as i64,
                    if policy.protect_pinned { 1 } else { 0 },
                    if policy.protect_inserted { 1 } else { 0 },
                    policy.last_auto_cleanup_ms,
                    policy.updated_at_ms,
                ],
            )
            .map_err(|e| {
                VoiceError::new("store_write_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(())
    }

    pub fn today_gemini_request_count(&self) -> VoiceResult<i64> {
        let day = today_utc_day();
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(request_count), 0)
                 FROM voice_studio_quota_log
                 WHERE day_utc = ?1 AND provider = 'gemini'",
                params![day],
                |r| r.get(0),
            )
            .map_err(|e| {
                VoiceError::new("store_read_failed", e.to_string(), VoiceErrorKind::StoreError)
            })?;
        Ok(count)
    }
}
