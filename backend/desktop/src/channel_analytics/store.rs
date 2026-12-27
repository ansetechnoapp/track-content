//! Store SQLite autonome des métriques multi-plateformes (0 octet ajouté dans `src/storage/mod.rs`).
//!
//! Une vidéo occupe une seule ligne, quelle que soit la source : une nouvelle lecture
//! complète les chiffres connus et n’efface jamais une valeur absente de la réponse.

use super::{
    AnalyticsError, AnalyticsPlatform, AnalyticsPulseSummary, AnalyticsResult,
    ChannelAnalyticsSnapshot, PulseChannelCompact, RetentionPoint, VideoAnalyticsSnapshot, now_ms,
    probes::ProbeRecipeId, youtube_oauth::ChannelOAuthState,
};
use crate::storage::Database;
use crate::workspace_hub::ChannelRecord;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

#[path = "store_reach.rs"]
mod store_reach;
pub use store_reach::{ReportingJobRecord, ReachTotals};

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS channel_analytics_snapshots (
    snapshot_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    period_days INTEGER,
    views INTEGER NOT NULL DEFAULT 0,
    watch_minutes REAL,
    avg_view_duration_sec REAL,
    avg_view_percentage REAL,
    completion_rate_pct REAL,
    impressions INTEGER,
    ctr_pct REAL,
    subscribers_gained INTEGER,
    subscribers_lost INTEGER,
    median_recent_views INTEGER,
    captured_at_ms INTEGER NOT NULL,
    extra_json TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS idx_channel_analytics_latest
    ON channel_analytics_snapshots(account_id, channel_id, captured_at_ms DESC);

CREATE TABLE IF NOT EXISTS channel_analytics_auth (
    channel_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    state TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS video_analytics_snapshots (
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    external_video_id TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    published_at_ms INTEGER,
    published_duration_us INTEGER,
    views INTEGER,
    impressions INTEGER,
    ctr_pct REAL,
    avg_view_duration_sec REAL,
    avg_view_percentage REAL,
    hook_hold_pct REAL,
    completion_rate_pct REAL,
    subscribers_gained INTEGER,
    saves_per_1k REAL,
    shares_per_1k REAL,
    search_traffic_pct REAL,
    retention_curve_json TEXT NOT NULL DEFAULT '[]',
    traffic_sources_json TEXT NOT NULL DEFAULT '{}',
    captured_at_ms INTEGER NOT NULL,
    PRIMARY KEY(account_id, channel_id, external_video_id)
);
CREATE INDEX IF NOT EXISTS idx_video_analytics_external
    ON video_analytics_snapshots(external_video_id);

CREATE TABLE IF NOT EXISTS analytics_probe_runs (
    run_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    recipe_id TEXT NOT NULL,
    status TEXT NOT NULL,
    pulse_path TEXT,
    capture_paths_json TEXT NOT NULL DEFAULT '[]',
    summary_json TEXT NOT NULL DEFAULT '{}',
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_analytics_probe_runs_channel
    ON analytics_probe_runs(account_id, channel_id, created_at_ms DESC);
";

/// Budget de `analytics pulse`, vérifié sur le JSON réel.
pub const PULSE_MAX_BYTES: usize = 1_400;

/// Résultat d’une sonde, journalisé même quand un garde-fou l’a refusée.
#[derive(Clone, Debug)]
pub struct ProbeRunRecord<'a> {
    pub run_id: &'a str,
    pub account_id: &'a str,
    pub channel_id: &'a str,
    pub recipe_id: &'a str,
    pub status: &'a str,
    pub pulse_path: Option<&'a str>,
    pub capture_paths: &'a [String],
    pub summary: &'a Value,
}

pub struct ChannelAnalyticsStore {
    pub(super) database: Database,
}

impl ChannelAnalyticsStore {
    pub fn open() -> AnalyticsResult<Self> {
        Self::from_database(Database::open().map_err(db_str_err)?)
    }

    pub fn open_at(root: &Path) -> AnalyticsResult<Self> {
        Self::from_database(Database::open_at(root).map_err(db_str_err)?)
    }

    fn from_database(database: Database) -> AnalyticsResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(db_err)?;
        for schema in [SCHEMA_SQL, store_reach::REACH_SCHEMA_SQL] {
            database.connection.execute_batch(schema).map_err(db_err)?;
        }
        Ok(Self { database })
    }

    pub fn upsert_channel_snapshot(&self, snap: &ChannelAnalyticsSnapshot) -> AnalyticsResult<()> {
        let extra = serde_json::to_string(&snap.extra_json).map_err(ser_err)?;
        self.database
            .connection
            .execute(
                "INSERT INTO channel_analytics_snapshots (
                    snapshot_id, account_id, channel_id, platform, source_kind, period_days,
                    views, watch_minutes, avg_view_duration_sec, avg_view_percentage,
                    completion_rate_pct, impressions, ctr_pct, subscribers_gained,
                    subscribers_lost, median_recent_views, captured_at_ms, extra_json
                ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)
                ON CONFLICT(snapshot_id) DO UPDATE SET
                    period_days=excluded.period_days,
                    views=excluded.views,
                    watch_minutes=excluded.watch_minutes,
                    avg_view_duration_sec=excluded.avg_view_duration_sec,
                    avg_view_percentage=excluded.avg_view_percentage,
                    completion_rate_pct=excluded.completion_rate_pct,
                    impressions=COALESCE(excluded.impressions, impressions),
                    ctr_pct=COALESCE(excluded.ctr_pct, ctr_pct),
                    subscribers_gained=excluded.subscribers_gained,
                    subscribers_lost=excluded.subscribers_lost,
                    median_recent_views=excluded.median_recent_views,
                    captured_at_ms=excluded.captured_at_ms,
                    extra_json=excluded.extra_json",
                params![
                    snap.snapshot_id,
                    snap.account_id,
                    snap.channel_id,
                    snap.platform.as_str(),
                    snap.source_kind,
                    snap.period_days,
                    signed(snap.views),
                    snap.watch_minutes,
                    snap.avg_view_duration_sec,
                    snap.avg_view_percentage,
                    snap.completion_rate_pct,
                    snap.impressions.map(signed),
                    snap.ctr_pct,
                    snap.subscribers_gained,
                    snap.subscribers_lost,
                    snap.median_recent_views.map(signed),
                    snap.captured_at_ms,
                    extra,
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// TikTok exporte les jours et les vidéos dans deux fichiers. Les vues d’une période
    /// connue passent d’abord ; l’autre fichier ne complète que les moyennes par vidéo.
    pub fn latest_channel_snapshot(
        &self,
        account_id: &str,
        channel_id: &str,
        platform: AnalyticsPlatform,
    ) -> AnalyticsResult<Option<ChannelAnalyticsSnapshot>> {
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT snapshot_id, account_id, channel_id, platform, source_kind, period_days,
                        views, watch_minutes, avg_view_duration_sec, avg_view_percentage,
                        completion_rate_pct, impressions, ctr_pct, subscribers_gained,
                        subscribers_lost, median_recent_views, captured_at_ms, extra_json
                 FROM channel_analytics_snapshots
                 WHERE account_id = ?1 AND channel_id = ?2 AND platform = ?3
                 ORDER BY period_days IS NULL, captured_at_ms DESC",
            )
            .map_err(db_err)?;
        let snapshots: Vec<ChannelAnalyticsSnapshot> = statement
            .query_map(params![account_id, channel_id, platform.as_str()], channel_snap_from_row)
            .map_err(db_err)?
            .collect::<Result<_, _>>()
            .map_err(db_err)?;
        Ok(snapshots.into_iter().reduce(|mut kept, other| {
            kept.avg_view_duration_sec = kept.avg_view_duration_sec.or(other.avg_view_duration_sec);
            kept.completion_rate_pct = kept.completion_rate_pct.or(other.completion_rate_pct);
            kept.median_recent_views = kept.median_recent_views.or(other.median_recent_views);
            kept.captured_at_ms = kept.captured_at_ms.max(other.captured_at_ms);
            kept
        }))
    }

    pub fn upsert_video_snapshot(&self, snap: &VideoAnalyticsSnapshot) -> AnalyticsResult<()> {
        let curve = serde_json::to_string(&snap.retention_curve).map_err(ser_err)?;
        let sources = serde_json::to_string(&snap.traffic_sources_json).map_err(ser_err)?;
        self.database
            .connection
            .execute(
                "INSERT INTO video_analytics_snapshots (
                    account_id, channel_id, platform, external_video_id, source_kind,
                    title, published_at_ms, published_duration_us, views, impressions, ctr_pct,
                    avg_view_duration_sec, avg_view_percentage, hook_hold_pct, completion_rate_pct,
                    subscribers_gained, saves_per_1k, shares_per_1k, search_traffic_pct,
                    retention_curve_json, traffic_sources_json, captured_at_ms
                ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)
                ON CONFLICT(account_id, channel_id, external_video_id) DO UPDATE SET
                    platform=excluded.platform,
                    source_kind=excluded.source_kind,
                    title=CASE WHEN excluded.title != '' THEN excluded.title ELSE title END,
                    published_at_ms=COALESCE(excluded.published_at_ms, published_at_ms),
                    published_duration_us=COALESCE(excluded.published_duration_us, published_duration_us),
                    views=COALESCE(excluded.views, views),
                    impressions=COALESCE(excluded.impressions, impressions),
                    ctr_pct=COALESCE(excluded.ctr_pct, ctr_pct),
                    avg_view_duration_sec=COALESCE(excluded.avg_view_duration_sec, avg_view_duration_sec),
                    avg_view_percentage=COALESCE(excluded.avg_view_percentage, avg_view_percentage),
                    hook_hold_pct=COALESCE(excluded.hook_hold_pct, hook_hold_pct),
                    completion_rate_pct=COALESCE(excluded.completion_rate_pct, completion_rate_pct),
                    subscribers_gained=COALESCE(excluded.subscribers_gained, subscribers_gained),
                    saves_per_1k=COALESCE(excluded.saves_per_1k, saves_per_1k),
                    shares_per_1k=COALESCE(excluded.shares_per_1k, shares_per_1k),
                    search_traffic_pct=COALESCE(excluded.search_traffic_pct, search_traffic_pct),
                    retention_curve_json=CASE WHEN excluded.retention_curve_json != '[]'
                        THEN excluded.retention_curve_json ELSE retention_curve_json END,
                    traffic_sources_json=CASE WHEN excluded.traffic_sources_json != '{}'
                        THEN excluded.traffic_sources_json ELSE traffic_sources_json END,
                    captured_at_ms=excluded.captured_at_ms",
                params![
                    snap.account_id,
                    snap.channel_id,
                    snap.platform.as_str(),
                    snap.external_video_id,
                    snap.source_kind,
                    snap.title,
                    snap.published_at_ms,
                    snap.published_duration_us,
                    snap.views.map(signed),
                    snap.impressions.map(signed),
                    snap.ctr_pct,
                    snap.avg_view_duration_sec,
                    snap.avg_view_percentage,
                    snap.hook_hold_pct,
                    snap.completion_rate_pct,
                    snap.subscribers_gained,
                    snap.saves_per_1k,
                    snap.shares_per_1k,
                    snap.search_traffic_pct,
                    curve,
                    sources,
                    snap.captured_at_ms,
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn list_video_snapshots(
        &self,
        account_id: &str,
        channel_id: &str,
        limit: usize,
    ) -> AnalyticsResult<Vec<VideoAnalyticsSnapshot>> {
        channel_videos(&self.database.connection, account_id, channel_id, limit)
    }

    /// Vidéo publiée du projet, retrouvée par le lien saisi sur son sujet.
    pub fn video_snapshot_for_project(
        &self,
        account_id: &str,
        channel_id: Option<&str>,
        project_id: &str,
    ) -> AnalyticsResult<Option<VideoAnalyticsSnapshot>> {
        if !has_published_links(&self.database.connection)? {
            return Ok(None);
        }
        let videos = query_videos(
            &self.database.connection,
            "WHERE v.account_id = ?1 AND i.linked_project_id = ?2
             AND (?3 IS NULL OR v.channel_id = ?3) LIMIT 1",
            params![account_id, project_id, channel_id],
        )?;
        Ok(videos.into_iter().next())
    }

    /// Le même identifiant peut exister dans deux comptes : le compte actif seul est lu.
    pub fn video_snapshot_by_external_id(
        &self,
        account_id: &str,
        channel_id: Option<&str>,
        external_video_id: &str,
    ) -> AnalyticsResult<Option<VideoAnalyticsSnapshot>> {
        let videos = query_videos(
            &self.database.connection,
            "WHERE v.account_id = ?1 AND v.external_video_id = ?2
             AND (?3 IS NULL OR v.channel_id = ?3)
             ORDER BY v.captured_at_ms DESC LIMIT 1",
            params![account_id, external_video_id, channel_id],
        )?;
        Ok(videos.into_iter().next())
    }

    /// Vidéos publiées dont le lien a été saisi dans le plan, de la plus récente à la plus ancienne.
    pub fn published_video_ids(
        &self,
        account_id: &str,
        channel_id: &str,
    ) -> AnalyticsResult<Vec<String>> {
        if !has_published_links(&self.database.connection)? {
            return Ok(Vec::new());
        }
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT published_external_id FROM channel_plan_items
                 WHERE account_id = ?1 AND channel_id = ?2 AND published_external_id IS NOT NULL
                 ORDER BY COALESCE(published_at_ms, updated_at_ms) DESC",
            )
            .map_err(db_err)?;
        let rows = statement
            .query_map(params![account_id, channel_id], |row| row.get(0))
            .map_err(db_err)?;
        rows.collect::<Result<_, _>>().map_err(db_err)
    }

    pub fn set_auth_state(
        &self,
        account_id: &str,
        channel_id: &str,
        state: ChannelOAuthState,
    ) -> AnalyticsResult<()> {
        self.database
            .connection
            .execute(
                "INSERT INTO channel_analytics_auth (channel_id, account_id, state, updated_at_ms)
                 VALUES (?1,?2,?3,?4)
                 ON CONFLICT(channel_id) DO UPDATE SET
                    account_id=excluded.account_id, state=excluded.state,
                    updated_at_ms=excluded.updated_at_ms",
                params![channel_id, account_id, state.as_str(), now_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn auth_state(&self, channel_id: &str) -> AnalyticsResult<ChannelOAuthState> {
        let state: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT state FROM channel_analytics_auth WHERE channel_id = ?1",
                params![channel_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(state.map_or(ChannelOAuthState::NotConnected, |state| ChannelOAuthState::parse(&state)))
    }

    /// Le travail de rapport appartient au compte Google quitté ; les chiffres restent.
    pub fn forget_connection(&self, channel_id: &str) -> AnalyticsResult<()> {
        for table in ["channel_analytics_auth", "analytics_reporting_jobs", "analytics_reach_reports"] {
            self.database
                .connection
                .execute(&format!("DELETE FROM {table} WHERE channel_id = ?1"), params![channel_id])
                .map_err(db_err)?;
        }
        Ok(())
    }

    pub fn record_probe_run(&self, run: &ProbeRunRecord<'_>) -> AnalyticsResult<()> {
        let captures = serde_json::to_string(run.capture_paths).map_err(ser_err)?;
        let summary = serde_json::to_string(run.summary).map_err(ser_err)?;
        self.database
            .connection
            .execute(
                "INSERT INTO analytics_probe_runs
                    (run_id, account_id, channel_id, recipe_id, status, pulse_path, capture_paths_json, summary_json, created_at_ms)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    run.run_id,
                    run.account_id,
                    run.channel_id,
                    run.recipe_id,
                    run.status,
                    run.pulse_path,
                    captures,
                    summary,
                    now_ms(),
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Index L1 en SQLite pur. La chaîne active passe en premier ; les dernières sont
    /// retirées si le JSON dépasse le budget, et leur nombre est annoncé.
    pub fn build_compact_pulse(
        &self,
        account_id: &str,
        active_channel_id: Option<&str>,
        channels: &[&ChannelRecord],
    ) -> AnalyticsResult<AnalyticsPulseSummary> {
        let mut ordered = channels.to_vec();
        ordered.sort_by_key(|channel| Some(channel.channel_id.as_str()) != active_channel_id);
        let mut pulse = AnalyticsPulseSummary {
            schema_version: 1,
            active_channel_id: active_channel_id.map(str::to_owned),
            channels: Vec::new(),
            omitted_channels: 0,
            recipes: ProbeRecipeId::ALL.iter().map(|recipe| recipe.as_str().to_owned()).collect(),
        };
        for (index, channel) in ordered.iter().enumerate() {
            pulse.channels.push(self.pulse_channel(account_id, channel)?);
            pulse.omitted_channels = ordered.len() - index - 1;
            if serde_json::to_vec(&pulse).map_err(ser_err)?.len() >= PULSE_MAX_BYTES && index > 0 {
                pulse.channels.pop();
                pulse.omitted_channels += 1;
                break;
            }
        }
        Ok(pulse)
    }

    fn pulse_channel(
        &self,
        account_id: &str,
        channel: &ChannelRecord,
    ) -> AnalyticsResult<PulseChannelCompact> {
        let platform = AnalyticsPlatform::parse(&channel.platform)?;
        let snapshot = self.latest_channel_snapshot(account_id, &channel.channel_id, platform)?;
        let auth_state = match platform {
            AnalyticsPlatform::Youtube => self.auth_state(&channel.channel_id)?.as_str(),
            AnalyticsPlatform::Tiktok if snapshot.is_some() => "csv_imported",
            AnalyticsPlatform::Tiktok => "csv_missing",
        };
        let mut alerts = Vec::new();
        if auth_state == ChannelOAuthState::ReauthRequired.as_str() {
            alerts.push(auth_state.to_owned());
        }
        if channel.cef_session_id.is_none() {
            alerts.push("no_cef_session".to_owned());
        }
        Ok(PulseChannelCompact {
            id: channel.channel_id.clone(),
            name: channel.name.chars().take(32).collect(),
            platform,
            cef_session: channel.cef_session_id.clone(),
            external_id: channel.external_channel_id.clone(),
            auth_state: auth_state.to_owned(),
            // Un total depuis la publication n’est pas un chiffre sur 28 jours.
            views_28d: snapshot
                .as_ref()
                .filter(|snapshot| snapshot.period_days == Some(28))
                .map(|snapshot| snapshot.views),
            ctr_pct: snapshot.as_ref().and_then(|snapshot| snapshot.ctr_pct).map(tenth),
            apv_pct: snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.avg_view_percentage)
                .map(tenth),
            alerts,
        })
    }
}

/// Lecture par une connexion déjà ouverte, sans créer les tables : rien d’enregistré, liste vide.
pub fn channel_videos(
    connection: &Connection,
    account_id: &str,
    channel_id: &str,
    limit: usize,
) -> AnalyticsResult<Vec<VideoAnalyticsSnapshot>> {
    if !exists(connection, "sqlite_master", "video_analytics_snapshots")? {
        return Ok(Vec::new());
    }
    query_videos(
        connection,
        "WHERE v.account_id = ?1 AND v.channel_id = ?2
         ORDER BY COALESCE(v.published_at_ms, v.captured_at_ms) DESC LIMIT ?3",
        params![account_id, channel_id, i64::try_from(limit).unwrap_or(i64::MAX)],
    )
}

/// Les liens viennent du plan au moment de la lecture : un lien saisi après la
/// synchronisation compte aussitôt, sans copie à tenir à jour.
fn query_videos(
    connection: &Connection,
    condition: &str,
    values: &[&dyn rusqlite::ToSql],
) -> AnalyticsResult<Vec<VideoAnalyticsSnapshot>> {
    let (links, join) = if has_published_links(connection)? {
        (
            "i.pillar_id, i.linked_project_id, i.item_id, i.published_at_ms",
            "LEFT JOIN channel_plan_items i ON i.account_id = v.account_id
                AND i.channel_id = v.channel_id AND i.published_external_id = v.external_video_id",
        )
    } else {
        ("NULL, NULL, NULL, NULL", "")
    };
    let mut statement = connection
        .prepare(&format!(
            "SELECT v.account_id, v.channel_id, v.platform, v.external_video_id, v.source_kind,
                    v.title, v.published_at_ms, v.published_duration_us, v.views, v.impressions,
                    v.ctr_pct, v.avg_view_duration_sec, v.avg_view_percentage, v.hook_hold_pct,
                    v.completion_rate_pct, v.subscribers_gained, v.saves_per_1k, v.shares_per_1k,
                    v.search_traffic_pct, v.retention_curve_json, v.traffic_sources_json,
                    v.captured_at_ms, {links}
             FROM video_analytics_snapshots v {join} {condition}"
        ))
        .map_err(db_err)?;
    let rows = statement.query_map(values, video_snap_from_row).map_err(db_err)?;
    rows.collect::<Result<_, _>>().map_err(db_err)
}

/// Le plan de chaîne crée cette colonne ; sans elle, aucun lien n’a pu être saisi.
fn has_published_links(connection: &Connection) -> AnalyticsResult<bool> {
    exists(connection, "pragma_table_info('channel_plan_items')", "published_external_id")
}

fn exists(connection: &Connection, source: &str, name: &str) -> AnalyticsResult<bool> {
    connection
        .query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {source} WHERE name = ?1)"),
            params![name],
            |row| row.get(0),
        )
        .map_err(db_err)
}

fn channel_snap_from_row(row: &Row<'_>) -> rusqlite::Result<ChannelAnalyticsSnapshot> {
    Ok(ChannelAnalyticsSnapshot {
        snapshot_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        platform: platform_from_row(row, 3)?,
        source_kind: row.get(4)?,
        period_days: row.get(5)?,
        views: unsigned(row.get(6)?),
        watch_minutes: row.get(7)?,
        avg_view_duration_sec: row.get(8)?,
        avg_view_percentage: row.get(9)?,
        completion_rate_pct: row.get(10)?,
        impressions: row.get::<_, Option<i64>>(11)?.map(unsigned),
        ctr_pct: row.get(12)?,
        subscribers_gained: row.get(13)?,
        subscribers_lost: row.get(14)?,
        median_recent_views: row.get::<_, Option<i64>>(15)?.map(unsigned),
        captured_at_ms: row.get(16)?,
        extra_json: serde_json::from_str(&row.get::<_, String>(17)?).unwrap_or_else(|_| json!({})),
    })
}

fn video_snap_from_row(row: &Row<'_>) -> rusqlite::Result<VideoAnalyticsSnapshot> {
    let retention_curve: Vec<RetentionPoint> =
        serde_json::from_str(&row.get::<_, String>(19)?).unwrap_or_default();
    Ok(VideoAnalyticsSnapshot {
        account_id: row.get(0)?,
        channel_id: row.get(1)?,
        platform: platform_from_row(row, 2)?,
        external_video_id: row.get(3)?,
        source_kind: row.get(4)?,
        title: row.get(5)?,
        pillar_id: row.get(22)?,
        linked_project_id: row.get(23)?,
        linked_plan_item_id: row.get(24)?,
        published_at_ms: row.get::<_, Option<i64>>(6)?.or(row.get(25)?),
        published_duration_us: row.get(7)?,
        views: row.get::<_, Option<i64>>(8)?.map(unsigned),
        impressions: row.get::<_, Option<i64>>(9)?.map(unsigned),
        ctr_pct: row.get(10)?,
        avg_view_duration_sec: row.get(11)?,
        avg_view_percentage: row.get(12)?,
        hook_hold_pct: row.get(13)?,
        completion_rate_pct: row.get(14)?,
        subscribers_gained: row.get(15)?,
        saves_per_1k: row.get(16)?,
        shares_per_1k: row.get(17)?,
        search_traffic_pct: row.get(18)?,
        retention_curve,
        traffic_sources_json: serde_json::from_str(&row.get::<_, String>(20)?)
            .unwrap_or_else(|_| json!({})),
        captured_at_ms: row.get(21)?,
    })
}

/// Une plateforme inconnue est une donnée abîmée, pas une chaîne YouTube.
fn platform_from_row(row: &Row<'_>, index: usize) -> rusqlite::Result<AnalyticsPlatform> {
    AnalyticsPlatform::parse(&row.get::<_, String>(index)?).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            error.message.into(),
        )
    })
}

fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn unsigned(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn db_err(error: rusqlite::Error) -> AnalyticsError {
    AnalyticsError::new("database_error", format!("Erreur SQLite analytics : {error}"))
}

fn db_str_err(error: String) -> AnalyticsError {
    AnalyticsError::new("database_error", error)
}

fn ser_err(error: serde_json::Error) -> AnalyticsError {
    AnalyticsError::new("serialization_error", format!("Erreur JSON analytics : {error}"))
}
