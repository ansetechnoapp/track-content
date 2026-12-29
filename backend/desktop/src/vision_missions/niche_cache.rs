//! Cache par niche des rapports d'inspiration sur vidéos de référence entières
//! et calcul automatique de `needs_refresh` (45 j / 10 épisodes / nouvel outlier).

use super::{VisionResult, database_error, now_ms, sha256_hex};
use crate::storage::Database;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const NICHE_REFRESH_MAX_AGE_DAYS: i64 = 45;
pub const NICHE_REFRESH_MAX_EPISODES: usize = 10;
pub const MIN_DISTINCT_CREATORS_FOR_SYNTHESIS: usize = 3;

const CACHE_SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS vision_niche_reference_cache (
    cache_key TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    video_ref TEXT NOT NULL,
    creator_id TEXT NOT NULL DEFAULT '',
    creator_title TEXT NOT NULL DEFAULT '',
    report_sha256 TEXT NOT NULL,
    report_json TEXT NOT NULL,
    cached_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_vision_niche_cache_channel
    ON vision_niche_reference_cache(channel_id, cached_at_ms DESC);
";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheInspirationFreshness {
    pub channel_id: String,
    pub cached_video_count: usize,
    pub distinct_creator_count: usize,
    pub ready_for_synthesis: bool,
    pub last_cached_at_ms: Option<i64>,
    pub age_days: Option<i64>,
    pub episodes_since_refresh: usize,
    pub new_outlier_detected: bool,
    pub needs_refresh: bool,
    pub reasons: Vec<String>,
}

pub fn ensure_cache_table(db: &Database) -> VisionResult<()> {
    db.connection
        .execute_batch(CACHE_SCHEMA_SQL)
        .map_err(database_error)
}

pub fn upsert_cached_reference_report(
    db: &Database,
    account_id: &str,
    channel_id: &str,
    video_ref: &str,
    creator_id: &str,
    creator_title: &str,
    report_json: &str,
) -> VisionResult<String> {
    ensure_cache_table(db)?;
    let key = sha256_hex(format!("{channel_id}|{video_ref}").as_bytes());
    let report_sha = sha256_hex(report_json.as_bytes());
    let now = now_ms();
    db.connection
        .execute(
            "INSERT INTO vision_niche_reference_cache
             (cache_key, account_id, channel_id, video_ref, creator_id, creator_title, report_sha256, report_json, cached_at_ms)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(cache_key) DO UPDATE SET
               creator_id = excluded.creator_id,
               creator_title = excluded.creator_title,
               report_sha256 = excluded.report_sha256,
               report_json = excluded.report_json,
               cached_at_ms = excluded.cached_at_ms",
            params![
                key,
                account_id.trim(),
                channel_id.trim(),
                video_ref.trim(),
                creator_id.trim(),
                creator_title.trim(),
                report_sha,
                report_json,
                now
            ],
        )
        .map_err(database_error)?;
    Ok(report_sha)
}

pub fn get_cached_reference_report(
    db: &Database,
    channel_id: &str,
    video_ref: &str,
) -> VisionResult<Option<String>> {
    ensure_cache_table(db)?;
    let key = sha256_hex(format!("{channel_id}|{video_ref}").as_bytes());
    db.connection
        .query_row(
            "SELECT report_json FROM vision_niche_reference_cache WHERE cache_key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(database_error)
}

/// Calcule objectivement `needs_refresh` pour une niche sans jamais bloquer un épisode courant.
pub fn compute_niche_freshness(
    db: &Database,
    channel_id: &str,
) -> VisionResult<NicheInspirationFreshness> {
    ensure_cache_table(db)?;
    let mut stmt = db
        .connection
        .prepare(
            "SELECT creator_id, creator_title, cached_at_ms
             FROM vision_niche_reference_cache
             WHERE channel_id = ?1
             ORDER BY cached_at_ms DESC",
        )
        .map_err(database_error)?;
    let rows = stmt
        .query_map(params![channel_id.trim()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(database_error)?;

    let mut count = 0usize;
    let mut creators = BTreeSet::new();
    let mut last_ms: Option<i64> = None;
    for row in rows {
        let (cid, ctitle, ts) = row.map_err(database_error)?;
        count += 1;
        let key = if !cid.trim().is_empty() {
            cid.trim().to_owned()
        } else {
            ctitle.trim().to_lowercase()
        };
        if !key.is_empty() {
            creators.insert(key);
        }
        last_ms = Some(last_ms.map_or(ts, |prev| prev.max(ts)));
    }

    let now = now_ms();
    let age_days = last_ms.map(|ts| ((now - ts).max(0)) / 86_400_000);
    let since_ms = last_ms.unwrap_or(0);

    let episodes_since_refresh: usize = db
        .connection
        .query_row(
            "SELECT COUNT(*) FROM active_plans WHERE channel_id = ?1 AND created_at_ms > ?2",
            params![channel_id.trim(), since_ms],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize;

    let new_outlier_detected: bool = db
        .connection
        .query_row(
            "SELECT COUNT(*) FROM radar_videos
             WHERE channel_id = ?1 AND outlier_ratio >= 2.5 AND synced_at_ms > ?2 AND status != 'dismissed'",
            params![channel_id.trim(), since_ms],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;

    let mut reasons = Vec::new();
    if creators.len() < MIN_DISTINCT_CREATORS_FOR_SYNTHESIS {
        reasons.push(format!(
            "Moins de {MIN_DISTINCT_CREATORS_FOR_SYNTHESIS} créateurs distincts en cache ({}/3).",
            creators.len()
        ));
    }
    if let Some(days) = age_days
        && days >= NICHE_REFRESH_MAX_AGE_DAYS
    {
        reasons.push(format!(
            "Dossier d'inspiration âgé de {days} j (seuil {NICHE_REFRESH_MAX_AGE_DAYS} j)."
        ));
    }
    if episodes_since_refresh >= NICHE_REFRESH_MAX_EPISODES {
        reasons.push(format!(
            "{episodes_since_refresh} épisodes lancés depuis le dernier rafraîchissement (seuil {NICHE_REFRESH_MAX_EPISODES})."
        ));
    }
    if new_outlier_detected && last_ms.is_some() {
        reasons.push("Nouvel outlier (ratio >= 2.5x) détecté dans la niche.".to_owned());
    }

    let needs_refresh = !reasons.is_empty();
    Ok(NicheInspirationFreshness {
        channel_id: channel_id.to_owned(),
        cached_video_count: count,
        distinct_creator_count: creators.len(),
        ready_for_synthesis: creators.len() >= MIN_DISTINCT_CREATORS_FOR_SYNTHESIS,
        last_cached_at_ms: last_ms,
        age_days,
        episodes_since_refresh,
        new_outlier_detected,
        needs_refresh,
        reasons,
    })
}
