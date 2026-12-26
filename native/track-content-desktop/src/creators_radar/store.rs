//! Store SQLite du Hub Créateurs, auto-initialisé et isolé par niche.

use super::{
    CreatorRecord, CreatorVideoRecord, PATTERN_CATEGORIES, RadarError, RadarHealthReport,
    RadarResult, RadarSummary, VIDEO_STATUSES, VideoPatternRecord, database_error, from_hub,
    keyring_store, now_ms, serialization_error, telemetry, youtube,
};
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

#[path = "store_videos.rs"]
mod store_videos;
#[path = "store_discovery.rs"]
pub mod store_discovery;
#[path = "store_tiktok.rs"]
mod store_tiktok;

const CREATOR_SCHEMA: &str =
    include_str!("../../schemas/creators-creator-request.v1.schema.json");
const CREATOR_UPDATE_SCHEMA: &str =
    include_str!("../../schemas/creators-creator-update-request.v1.schema.json");
const PATTERN_SCHEMA: &str =
    include_str!("../../schemas/creators-pattern-request.v1.schema.json");

const CREATOR_COLUMNS: &str = "creator_id,account_id,channel_id,youtube_channel_id,handle,title,\
    avatar_url,subscriber_count,baseline_views,notes,last_synced_at_ms,\
    reference_tier,market_lang,cadence_target_days,last_upload_at_ms,\
    median_upload_interval_days,uploads_last_30d,uploads_last_90d,\
    freshness_status,growth_velocity_score,created_at_ms,updated_at_ms,is_faceless,\
    platform,external_creator_id";

pub(crate) const VIDEO_COLUMNS: &str = "video_id,account_id,channel_id,creator_id,\
    youtube_video_id,creator_title,title,description,thumbnail_url,video_url,published_at_ms,\
    duration_sec,is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,\
    source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,updated_at_ms";

#[derive(Clone, Debug)]
pub struct RadarContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct CreatorRequest {
    #[serde(alias = "channelInput")]
    channel_input: Option<String>,
    #[serde(alias = "youtubeChannelId")]
    youtube_channel_id: Option<String>,
    handle: Option<String>,
    title: Option<String>,
    notes: Option<String>,
    #[serde(alias = "subscriberCount")]
    subscriber_count: Option<i64>,
    #[serde(alias = "avatarUrl")]
    avatar_url: Option<String>,
    #[serde(alias = "referenceTier")]
    reference_tier: Option<String>,
    #[serde(alias = "marketLang")]
    market_lang: Option<String>,
    #[serde(alias = "cadenceTargetDays")]
    cadence_target_days: Option<u32>,
    #[serde(alias = "isFaceless")]
    is_faceless: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct CreatorUpdateRequest {
    #[serde(alias = "referenceTier")]
    reference_tier: Option<String>,
    #[serde(alias = "marketLang")]
    market_lang: Option<String>,
    #[serde(alias = "cadenceTargetDays")]
    cadence_target_days: Option<u32>,
    #[serde(alias = "clearCadenceTarget")]
    clear_cadence_target: Option<bool>,
    #[serde(alias = "subscriberCount")]
    subscriber_count: Option<i64>,
    title: Option<String>,
    notes: Option<String>,
    #[serde(alias = "isFaceless")]
    is_faceless: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PatternRequest {
    #[serde(alias = "startSec")]
    start_sec: i64,
    #[serde(alias = "endSec")]
    end_sec: i64,
    category: String,
    title: String,
    #[serde(default, alias = "techniqueNotes")]
    technique_notes: String,
    #[serde(default, alias = "targetCapability")]
    target_capability: String,
    #[serde(default, alias = "visualFormatId")]
    visual_format_id: String,
}

pub struct CreatorsRadarStore {
    pub(super) database: Database,
    pub(super) hub: WorkspaceHubStore,
}

impl CreatorsRadarStore {
    pub fn open() -> RadarResult<Self> {
        let database = Database::open().map_err(database_error)?;
        Self::from_database(database)
    }

    pub fn from_database(database: Database) -> RadarResult<Self> {
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        Self::build(database, hub)
    }

    #[cfg(test)]
    pub(crate) fn from_isolated(database: Database, hub: WorkspaceHubStore) -> RadarResult<Self> {
        Self::build(database, hub)
    }

    fn build(database: Database, hub: WorkspaceHubStore) -> RadarResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let store = Self { database, hub };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> RadarResult<()> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS radar_creators (
                    creator_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    youtube_channel_id TEXT NOT NULL,
                    handle TEXT NOT NULL DEFAULT '',
                    title TEXT NOT NULL,
                    avatar_url TEXT NOT NULL DEFAULT '',
                    subscriber_count INTEGER,
                    baseline_views REAL NOT NULL DEFAULT 0.0,
                    notes TEXT NOT NULL DEFAULT '',
                    last_synced_at_ms INTEGER,
                    reference_tier TEXT NOT NULL DEFAULT 'us_vanguard',
                    market_lang TEXT NOT NULL DEFAULT 'en',
                    cadence_target_days INTEGER,
                    last_upload_at_ms INTEGER,
                    median_upload_interval_days REAL,
                    uploads_last_30d INTEGER NOT NULL DEFAULT 0,
                    uploads_last_90d INTEGER NOT NULL DEFAULT 0,
                    freshness_status TEXT NOT NULL DEFAULT 'unknown',
                    growth_velocity_score REAL NOT NULL DEFAULT 0.0,
                    is_faceless INTEGER NOT NULL DEFAULT 0,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(channel_id, youtube_channel_id)
                );
                CREATE INDEX IF NOT EXISTS idx_radar_creators_channel
                    ON radar_creators(channel_id, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS radar_videos (
                    video_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    creator_id TEXT,
                    youtube_video_id TEXT NOT NULL,
                    creator_title TEXT NOT NULL DEFAULT '',
                    title TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    thumbnail_url TEXT NOT NULL DEFAULT '',
                    video_url TEXT NOT NULL,
                    published_at_ms INTEGER NOT NULL DEFAULT 0,
                    duration_sec INTEGER NOT NULL DEFAULT 0,
                    is_short INTEGER NOT NULL DEFAULT 0,
                    view_count INTEGER NOT NULL DEFAULT 0,
                    like_count INTEGER NOT NULL DEFAULT 0,
                    comment_count INTEGER NOT NULL DEFAULT 0,
                    outlier_ratio REAL NOT NULL DEFAULT 0.0,
                    discovery_ratio REAL NOT NULL DEFAULT 0.0,
                    source_kind TEXT NOT NULL DEFAULT 'followed_rss',
                    status TEXT NOT NULL DEFAULT 'inbox',
                    watched INTEGER NOT NULL DEFAULT 0,
                    user_notes TEXT NOT NULL DEFAULT '',
                    sponsors_json TEXT NOT NULL DEFAULT '[]',
                    synced_at_ms INTEGER NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(channel_id, youtube_video_id)
                );
                CREATE INDEX IF NOT EXISTS idx_radar_videos_channel_tab
                    ON radar_videos(channel_id, is_short, status, published_at_ms DESC);
                CREATE INDEX IF NOT EXISTS idx_radar_videos_channel_outlier
                    ON radar_videos(channel_id, is_short, outlier_ratio DESC);
                CREATE TABLE IF NOT EXISTS radar_video_patterns (
                    pattern_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    video_id TEXT NOT NULL,
                    start_sec INTEGER NOT NULL,
                    end_sec INTEGER NOT NULL,
                    category TEXT NOT NULL,
                    title TEXT NOT NULL,
                    technique_notes TEXT NOT NULL DEFAULT '',
                    target_capability TEXT NOT NULL DEFAULT '',
                    visual_format_id TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_radar_patterns_video
                    ON radar_video_patterns(video_id, start_sec ASC);",
            )
            .map_err(database_error)?;
        self.ensure_creator_tier_columns()?;
        self.ensure_pattern_columns()
    }

    fn ensure_pattern_columns(&self) -> RadarResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(radar_video_patterns)")
            .map_err(database_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?;
        let mut existing = std::collections::HashSet::new();
        for column in rows {
            existing.insert(column.map_err(database_error)?);
        }
        if !existing.contains("visual_format_id") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE radar_video_patterns ADD COLUMN visual_format_id TEXT NOT NULL DEFAULT ''",
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    fn ensure_creator_tier_columns(&self) -> RadarResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(radar_creators)")
            .map_err(database_error)?;
        let rows = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?;
        let mut existing = std::collections::HashSet::new();
        for column in rows {
            existing.insert(column.map_err(database_error)?);
        }
        let migrations = [
            (
                "reference_tier",
                "ALTER TABLE radar_creators ADD COLUMN reference_tier TEXT NOT NULL DEFAULT 'us_vanguard'",
            ),
            (
                "market_lang",
                "ALTER TABLE radar_creators ADD COLUMN market_lang TEXT NOT NULL DEFAULT 'en'",
            ),
            (
                "cadence_target_days",
                "ALTER TABLE radar_creators ADD COLUMN cadence_target_days INTEGER",
            ),
            (
                "last_upload_at_ms",
                "ALTER TABLE radar_creators ADD COLUMN last_upload_at_ms INTEGER",
            ),
            (
                "median_upload_interval_days",
                "ALTER TABLE radar_creators ADD COLUMN median_upload_interval_days REAL",
            ),
            (
                "uploads_last_30d",
                "ALTER TABLE radar_creators ADD COLUMN uploads_last_30d INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "uploads_last_90d",
                "ALTER TABLE radar_creators ADD COLUMN uploads_last_90d INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "freshness_status",
                "ALTER TABLE radar_creators ADD COLUMN freshness_status TEXT NOT NULL DEFAULT 'unknown'",
            ),
            (
                "growth_velocity_score",
                "ALTER TABLE radar_creators ADD COLUMN growth_velocity_score REAL NOT NULL DEFAULT 0.0",
            ),
            (
                "is_faceless",
                "ALTER TABLE radar_creators ADD COLUMN is_faceless INTEGER NOT NULL DEFAULT 0",
            ),
            (
                "platform",
                "ALTER TABLE radar_creators ADD COLUMN platform TEXT NOT NULL DEFAULT 'youtube'",
            ),
            (
                "external_creator_id",
                "ALTER TABLE radar_creators ADD COLUMN external_creator_id TEXT",
            ),
        ];
        for (column, sql) in migrations {
            if !existing.contains(column) {
                crate::storage::add_column(&self.database.connection, sql)
                    .map_err(database_error)?;
            }
        }
        self.database
            .connection
            .execute(
                "CREATE INDEX IF NOT EXISTS idx_radar_creators_channel_tier
                    ON radar_creators(channel_id, reference_tier, updated_at_ms DESC)",
                [],
            )
            .map_err(database_error)?;
        Ok(())
    }

    /// Résout `(active_account_id, active_channel_id)` et valide l'appartenance d'une niche explicite.
    pub(crate) fn active_context(&self, channel_id: Option<&str>) -> RadarResult<RadarContext> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let account_id = summary.active_account.account_id.clone();
        let requested = channel_id
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let channel = match requested {
            Some(requested) => summary
                .channels
                .into_iter()
                .find(|candidate| candidate.channel_id == requested)
                .ok_or_else(|| {
                    RadarError::new(
                        "channel_not_found",
                        "Cette niche n’appartient pas au compte actif.",
                    )
                })?,
            None => summary.active_channel,
        };
        Ok(RadarContext {
            account_id,
            channel_id: channel.channel_id,
            channel_name: channel.name,
            niche_topic: channel.niche_topic,
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> RadarResult<()> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        if summary.locked {
            return Err(RadarError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier le hub créateurs.",
            ));
        }
        Ok(())
    }

    pub fn summary(&self, channel_id: Option<&str>) -> RadarResult<RadarSummary> {
        let ctx = self.active_context(channel_id)?;
        let api_key_configured = keyring_store::has_youtube_api_key(&ctx.account_id);
        let count = |sql: &str| -> RadarResult<usize> {
            let value: i64 = self
                .database
                .connection
                .query_row(
                    sql,
                    params![ctx.account_id, ctx.channel_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;
            usize::try_from(value).map_err(database_error)
        };
        let last_synced_at_ms: Option<i64> = self
            .database
            .connection
            .query_row(
                "SELECT MAX(last_synced_at_ms) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2",
                params![ctx.account_id, ctx.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        Ok(RadarSummary {
            account_id: ctx.account_id.clone(),
            channel_id: ctx.channel_id.clone(),
            channel_name: ctx.channel_name,
            niche_topic: ctx.niche_topic,
            creator_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2",
            )?,
            followed_video_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2
                 AND (is_short=0 OR source_kind='tiktok_pin')
                 AND source_kind<>'discovery_api'",
            )?,
            outlier_video_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND is_short=0 AND outlier_ratio>=1.5
                 AND source_kind<>'discovery_api'",
            )?,
            discovery_video_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND is_short=0
                 AND source_kind='discovery_api'",
            )?,
            to_study_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2
                 AND (is_short=0 OR source_kind='tiktok_pin') AND status='to_study'",
            )?,
            benchmarked_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND status='benchmarked'",
            )?,
            api_key_configured,
            last_synced_at_ms,
            local_leaders_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND platform='youtube'
                 AND reference_tier='local_leaders'",
            )?,
            us_vanguard_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND platform='youtube'
                 AND reference_tier='us_vanguard'",
            )?,
            rising_challengers_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND platform='youtube'
                 AND reference_tier='rising_challengers'",
            )?,
            fresh_creator_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND freshness_status='fresh'",
            )?,
            slow_creator_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND freshness_status='slow'",
            )?,
            stale_creator_count: count(
                "SELECT COUNT(*) FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND freshness_status='stale'",
            )?,
        })
    }

    pub fn summary_json(&self, channel_id: Option<&str>) -> RadarResult<Value> {
        serde_json::to_value(self.summary(channel_id)?).map_err(serialization_error)
    }

    pub fn list_creators(&self, channel_id: Option<&str>) -> RadarResult<Vec<CreatorRecord>> {
        let ctx = self.active_context(channel_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {CREATOR_COLUMNS} FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2
                 ORDER BY title COLLATE NOCASE, creator_id"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(params![ctx.account_id, ctx.channel_id], creator_from_row)
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<RadarResult<Vec<_>>>()
    }

    /// Seules les chaînes YouTube ont un flux, des vues et un rythme à mesurer.
    pub fn list_youtube_creators(&self, channel_id: Option<&str>) -> RadarResult<Vec<CreatorRecord>> {
        let mut creators = self.list_creators(channel_id)?;
        creators.retain(|creator| creator.platform == super::PLATFORM_YOUTUBE);
        Ok(creators)
    }

    pub(crate) fn creator_by_id(
        &self,
        context: &RadarContext,
        creator_id: &str,
    ) -> RadarResult<CreatorRecord> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {CREATOR_COLUMNS} FROM radar_creators
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3"
                ),
                params![context.account_id, context.channel_id, creator_id],
                creator_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                RadarError::new("creator_not_found", "Créateur suivi introuvable dans cette niche.")
            })
    }

    pub fn add_creator(
        &self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> RadarResult<CreatorRecord> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(channel_id)?;
        validate_payload(payload, CREATOR_SCHEMA)?;
        let request: CreatorRequest = serde_json::from_value(payload.clone()).map_err(|error| {
            RadarError::new(
                "invalid_request",
                format!("Requête créateur invalide : {error}"),
            )
        })?;
        let (youtube_channel_id, resolved_title, handle) = self.resolve_reference(&request)?;
        let notes = request.notes.unwrap_or_default().trim().to_owned();
        if notes.chars().count() > 2000 {
            return Err(RadarError::new(
                "invalid_request",
                "Les notes du créateur sont limitées à 2000 caractères.",
            ));
        }
        let subscriber_count = request.subscriber_count.filter(|value| *value >= 0);
        let avatar_url = request
            .avatar_url
            .unwrap_or_default()
            .trim()
            .to_owned();
        let title = request
            .title
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or(resolved_title);
        let explicit_tier = request
            .reference_tier
            .as_deref()
            .map(telemetry::validate_reference_tier)
            .transpose()?
            .map(str::to_owned);
        let explicit_lang = request
            .market_lang
            .as_deref()
            .map(telemetry::normalize_market_lang)
            .transpose()?;
        let explicit_cadence = request
            .cadence_target_days
            .map(telemetry::validate_cadence_target_days)
            .transpose()?;
        let explicit_faceless = request.is_faceless;
        let is_faceless = explicit_faceless.unwrap_or(false);
        let reference_tier = explicit_tier
            .clone()
            .unwrap_or_else(|| "us_vanguard".to_owned());
        let market_lang = explicit_lang.clone().unwrap_or_else(|| {
            if reference_tier == "local_leaders" {
                "fr".to_owned()
            } else {
                "en".to_owned()
            }
        });
        let creator_id = format!("cr_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO radar_creators
                    (creator_id,account_id,channel_id,youtube_channel_id,handle,title,avatar_url,
                     subscriber_count,baseline_views,notes,last_synced_at_ms,
                     reference_tier,market_lang,cadence_target_days,
                     last_upload_at_ms,median_upload_interval_days,uploads_last_30d,uploads_last_90d,
                     freshness_status,growth_velocity_score,is_faceless,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,0.0,?9,NULL,?10,?11,?12,NULL,NULL,0,0,'unknown',0.0,?13,?14,?14)
                 ON CONFLICT(channel_id, youtube_channel_id) DO UPDATE SET
                    handle=excluded.handle,
                    title=excluded.title,
                    avatar_url=CASE WHEN excluded.avatar_url<>'' THEN excluded.avatar_url
                               ELSE radar_creators.avatar_url END,
                    subscriber_count=COALESCE(excluded.subscriber_count,
                                              radar_creators.subscriber_count),
                    notes=CASE WHEN excluded.notes<>'' THEN excluded.notes
                          ELSE radar_creators.notes END,
                    reference_tier=CASE WHEN ?15=1 THEN excluded.reference_tier
                                   ELSE radar_creators.reference_tier END,
                    market_lang=CASE WHEN ?16=1 THEN excluded.market_lang
                                ELSE radar_creators.market_lang END,
                    cadence_target_days=CASE WHEN ?17=1 THEN excluded.cadence_target_days
                                        ELSE radar_creators.cadence_target_days END,
                    is_faceless=CASE WHEN ?18=1 THEN excluded.is_faceless
                                ELSE radar_creators.is_faceless END,
                    updated_at_ms=excluded.updated_at_ms",
                params![
                    creator_id,
                    ctx.account_id,
                    ctx.channel_id,
                    youtube_channel_id,
                    handle,
                    title,
                    avatar_url,
                    subscriber_count,
                    notes,
                    reference_tier,
                    market_lang,
                    explicit_cadence.map(i64::from),
                    i32::from(is_faceless),
                    now,
                    i32::from(explicit_tier.is_some()),
                    i32::from(explicit_lang.is_some()),
                    i32::from(explicit_cadence.is_some()),
                    i32::from(explicit_faceless.is_some()),
                ],
            )
            .map_err(database_error)?;
        let creator = self.database.connection.query_row(
            &format!(
                "SELECT {CREATOR_COLUMNS} FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND youtube_channel_id=?3"
            ),
            params![ctx.account_id, ctx.channel_id, youtube_channel_id],
            creator_from_row,
        ).map_err(database_error)?;
        Ok(creator)
    }

    pub fn update_creator(
        &self,
        channel_id: Option<&str>,
        creator_id: &str,
        payload: &Value,
    ) -> RadarResult<CreatorRecord> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(channel_id)?;
        validate_payload(payload, CREATOR_UPDATE_SCHEMA)?;
        let request: CreatorUpdateRequest =
            serde_json::from_value(payload.clone()).map_err(|error| {
                RadarError::new(
                    "invalid_request",
                    format!("Requête de mise à jour créateur invalide : {error}"),
                )
            })?;
        let has_any = request.reference_tier.is_some()
            || request.market_lang.is_some()
            || request.cadence_target_days.is_some()
            || request.clear_cadence_target.unwrap_or(false)
            || request.subscriber_count.is_some()
            || request.title.is_some()
            || request.notes.is_some()
            || request.is_faceless.is_some();
        if !has_any {
            return Err(RadarError::new(
                "invalid_request",
                "Au moins un champ modifiable doit être fourni.",
            ));
        }
        let existing = self
            .database
            .connection
            .query_row(
                &format!(
                    "SELECT {CREATOR_COLUMNS} FROM radar_creators
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3"
                ),
                params![ctx.account_id, ctx.channel_id, creator_id],
                creator_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                RadarError::new("creator_not_found", format!("Créateur `{creator_id}` introuvable."))
            })?;

        let reference_tier = request
            .reference_tier
            .as_deref()
            .map(telemetry::validate_reference_tier)
            .transpose()?
            .map(str::to_owned)
            .unwrap_or(existing.reference_tier);
        let market_lang = request
            .market_lang
            .as_deref()
            .map(telemetry::normalize_market_lang)
            .transpose()?
            .unwrap_or(existing.market_lang);
        let cadence_target_days = if request.clear_cadence_target.unwrap_or(false) {
            None
        } else if let Some(days) = request.cadence_target_days {
            Some(telemetry::validate_cadence_target_days(days)?)
        } else {
            existing.cadence_target_days
        };
        let subscriber_count = request
            .subscriber_count
            .filter(|v| *v >= 0)
            .or(existing.subscriber_count);
        let title = request
            .title
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .unwrap_or(existing.title);
        let notes = request
            .notes
            .map(|v| v.trim().to_owned())
            .unwrap_or(existing.notes);
        if notes.chars().count() > 2000 {
            return Err(RadarError::new(
                "invalid_request",
                "Les notes du créateur sont limitées à 2000 caractères.",
            ));
        }
        let is_faceless = request.is_faceless.unwrap_or(existing.is_faceless);

        self.database
            .connection
            .execute(
                "UPDATE radar_creators
                 SET reference_tier=?1, market_lang=?2, cadence_target_days=?3,
                     subscriber_count=?4, title=?5, notes=?6, is_faceless=?7, updated_at_ms=?8
                 WHERE account_id=?9 AND channel_id=?10 AND creator_id=?11",
                params![
                    reference_tier,
                    market_lang,
                    cadence_target_days.map(i64::from),
                    subscriber_count,
                    title,
                    notes,
                    i32::from(is_faceless),
                    now_ms(),
                    ctx.account_id,
                    ctx.channel_id,
                    creator_id,
                ],
            )
            .map_err(database_error)?;
        self.recompute_creator_telemetry(&ctx, creator_id)
    }

    pub fn set_creator_faceless(
        &self,
        channel_id: Option<&str>,
        creator_id: &str,
        is_faceless: bool,
    ) -> RadarResult<CreatorRecord> {
        self.update_creator(
            channel_id,
            creator_id,
            &serde_json::json!({ "isFaceless": is_faceless }),
        )
    }

    pub fn health_report(&self, channel_id: Option<&str>) -> RadarResult<RadarHealthReport> {
        let ctx = self.active_context(channel_id)?;
        let creators = self.list_youtube_creators(Some(&ctx.channel_id))?;
        Ok(telemetry::build_health_report(
            &ctx.account_id,
            &ctx.channel_id,
            &ctx.channel_name,
            &ctx.niche_topic,
            &creators,
            now_ms(),
        ))
    }

    pub fn health_report_json(&self, channel_id: Option<&str>) -> RadarResult<Value> {
        let report = self.health_report(channel_id)?;
        serde_json::to_value(report).map_err(serialization_error)
    }

    pub(crate) fn recompute_creator_telemetry(
        &self,
        context: &RadarContext,
        creator_id: &str,
    ) -> RadarResult<CreatorRecord> {
        let creator = self
            .database
            .connection
            .query_row(
                &format!(
                    "SELECT {CREATOR_COLUMNS} FROM radar_creators
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3"
                ),
                params![context.account_id, context.channel_id, creator_id],
                creator_from_row,
            )
            .map_err(database_error)?;

        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT published_at_ms, view_count FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3
                 AND is_short=0 AND source_kind<>'discovery_api'",
            )
            .map_err(database_error)?;
        let rows = stmt
            .query_map(
                params![context.account_id, context.channel_id, creator_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(database_error)?;
        let mut videos = Vec::new();
        for row in rows {
            videos.push(row.map_err(database_error)?);
        }

        let computed = telemetry::compute_creator_telemetry(
            &creator.reference_tier,
            creator.cadence_target_days,
            creator.subscriber_count,
            &videos,
            now_ms(),
        );
        self.database
            .connection
            .execute(
                "UPDATE radar_creators
                 SET last_upload_at_ms=?1, median_upload_interval_days=?2,
                     uploads_last_30d=?3, uploads_last_90d=?4,
                     freshness_status=?5, growth_velocity_score=?6,
                     updated_at_ms=?7
                 WHERE account_id=?8 AND channel_id=?9 AND creator_id=?10",
                params![
                    computed.last_upload_at_ms,
                    computed.median_upload_interval_days,
                    i64::from(computed.uploads_last_30d),
                    i64::from(computed.uploads_last_90d),
                    computed.freshness_status,
                    computed.growth_velocity_score,
                    now_ms(),
                    context.account_id,
                    context.channel_id,
                    creator_id,
                ],
            )
            .map_err(database_error)?;

        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {CREATOR_COLUMNS} FROM radar_creators
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3"
                ),
                params![context.account_id, context.channel_id, creator_id],
                creator_from_row,
            )
            .map_err(database_error)
    }

    fn resolve_reference(
        &self,
        request: &CreatorRequest,
    ) -> RadarResult<(String, String, String)> {
        if let Some(raw_id) = request
            .youtube_channel_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let reference = youtube::parse_channel_reference(raw_id)?;
            let youtube_channel_id = reference.youtube_channel_id.ok_or_else(|| {
                RadarError::new(
                    "invalid_channel_reference",
                    "Un @handle doit être fourni via `channel_input`.",
                )
            })?;
            let handle = request
                .handle
                .as_deref()
                .map(youtube::parse_channel_reference)
                .transpose()?
                .map(|value| value.handle)
                .filter(|value| !value.is_empty())
                .unwrap_or(reference.handle);
            return Ok((
                youtube_channel_id,
                request
                    .title
                    .clone()
                    .unwrap_or_else(|| "Chaîne YouTube".to_owned()),
                handle,
            ));
        }
        let raw_input = request
            .channel_input
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .or_else(|| {
                request
                    .handle
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
            })
            .ok_or_else(|| {
                RadarError::new(
                    "invalid_request",
                    "Fournissez `channel_input` ou `youtube_channel_id`.",
                )
            })?;
        let reference = youtube::parse_channel_reference(raw_input)?;
        if let Some(youtube_channel_id) = reference.youtube_channel_id {
            let title = request
                .title
                .clone()
                .unwrap_or_else(|| youtube_channel_id.clone());
            return Ok((youtube_channel_id, title, reference.handle));
        }
        let resolved = youtube::resolve_channel_handle(&reference.handle)?;
        Ok((
            resolved.youtube_channel_id,
            request
                .title
                .clone()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(resolved.title),
            resolved.handle,
        ))
    }

    pub fn remove_creator(&self, channel_id: Option<&str>, creator_id: &str) -> RadarResult<()> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(channel_id)?;
        self.creator_by_id(&ctx, creator_id)?;
        self.database
            .connection
            .execute(
                "DELETE FROM radar_video_patterns WHERE video_id IN
                    (SELECT video_id FROM radar_videos
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3)
                 AND account_id=?1 AND channel_id=?2",
                params![ctx.account_id, ctx.channel_id, creator_id],
            )
            .map_err(database_error)?;
        self.database
            .connection
            .execute(
                "DELETE FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3",
                params![ctx.account_id, ctx.channel_id, creator_id],
            )
            .map_err(database_error)?;
        self.database
            .connection
            .execute(
                "DELETE FROM radar_creators
                 WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3",
                params![ctx.account_id, ctx.channel_id, creator_id],
            )
            .map_err(database_error)?;
        Ok(())
    }

    pub fn list_patterns(
        &self,
        channel_id: Option<&str>,
        video_id: &str,
    ) -> RadarResult<Vec<VideoPatternRecord>> {
        let ctx = self.active_context(channel_id)?;
        self.ensure_video_in_channel(&ctx, video_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT pattern_id,account_id,channel_id,video_id,start_sec,end_sec,category,
                        title,technique_notes,target_capability,created_at_ms,updated_at_ms,visual_format_id
                 FROM radar_video_patterns
                 WHERE account_id=?1 AND channel_id=?2 AND video_id=?3
                 ORDER BY start_sec, created_at_ms",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![ctx.account_id, ctx.channel_id, video_id],
                pattern_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<RadarResult<Vec<_>>>()
    }

    pub fn add_pattern(
        &self,
        channel_id: Option<&str>,
        video_id: &str,
        payload: &Value,
    ) -> RadarResult<VideoPatternRecord> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(channel_id)?;
        self.ensure_video_in_channel(&ctx, video_id)?;
        validate_payload(payload, PATTERN_SCHEMA)?;
        let request: PatternRequest = serde_json::from_value(payload.clone()).map_err(|error| {
            RadarError::new(
                "invalid_request",
                format!("Requête pattern invalide : {error}"),
            )
        })?;
        if request.start_sec < 0
            || request.end_sec < request.start_sec
            || request.end_sec > 86_400
        {
            return Err(RadarError::new(
                "invalid_request",
                "Les bornes du pattern doivent vérifier 0 <= début <= fin <= 86400.",
            ));
        }
        if !PATTERN_CATEGORIES.contains(&request.category.as_str()) {
            return Err(RadarError::new(
                "invalid_request",
                format!(
                    "Catégorie de pattern inconnue; valeurs admises : {}.",
                    PATTERN_CATEGORIES.join(", ")
                ),
            ));
        }
        let title = request.title.trim().to_owned();
        if title.is_empty() || title.chars().count() > 120 {
            return Err(RadarError::new(
                "invalid_request",
                "Le titre du pattern doit contenir entre 1 et 120 caractères.",
            ));
        }
        let technique_notes = request.technique_notes.trim().to_owned();
        if technique_notes.chars().count() > 2000 {
            return Err(RadarError::new(
                "invalid_request",
                "Les notes techniques sont limitées à 2000 caractères.",
            ));
        }
        let target_capability = request.target_capability.trim().to_owned();
        if target_capability.chars().count() > 120 {
            return Err(RadarError::new(
                "invalid_request",
                "La capacité cible est limitée à 120 caractères.",
            ));
        }
        let visual_format_id = request.visual_format_id.trim().to_owned();
        if visual_format_id.chars().count() > 80 {
            return Err(RadarError::new(
                "invalid_request",
                "visual_format_id est limité à 80 caractères.",
            ));
        }
        let pattern_id = format!("pat_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO radar_video_patterns
                    (pattern_id,account_id,channel_id,video_id,start_sec,end_sec,category,title,
                     technique_notes,target_capability,created_at_ms,updated_at_ms,visual_format_id)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11,?12)",
                params![
                    pattern_id,
                    ctx.account_id,
                    ctx.channel_id,
                    video_id,
                    request.start_sec,
                    request.end_sec,
                    request.category,
                    title,
                    technique_notes,
                    target_capability,
                    now,
                    visual_format_id
                ],
            )
            .map_err(database_error)?;
        self.pattern_by_id(&ctx, &pattern_id)
    }

    pub fn delete_pattern(
        &self,
        channel_id: Option<&str>,
        pattern_id: &str,
    ) -> RadarResult<()> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(channel_id)?;
        let deleted = self
            .database
            .connection
            .execute(
                "DELETE FROM radar_video_patterns
                 WHERE pattern_id=?1 AND account_id=?2 AND channel_id=?3",
                params![pattern_id, ctx.account_id, ctx.channel_id],
            )
            .map_err(database_error)?;
        if deleted == 0 {
            return Err(RadarError::new(
                "pattern_not_found",
                "Pattern technique introuvable dans cette niche.",
            ));
        }
        Ok(())
    }

    pub(crate) fn pattern_by_id(
        &self,
        context: &RadarContext,
        pattern_id: &str,
    ) -> RadarResult<VideoPatternRecord> {
        self.database
            .connection
            .query_row(
                "SELECT pattern_id,account_id,channel_id,video_id,start_sec,end_sec,category,
                        title,technique_notes,target_capability,created_at_ms,updated_at_ms,visual_format_id
                 FROM radar_video_patterns
                 WHERE pattern_id=?1 AND account_id=?2 AND channel_id=?3",
                params![pattern_id, context.account_id, context.channel_id],
                pattern_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                RadarError::new("pattern_not_found", "Pattern technique introuvable.")
            })
    }

    pub(crate) fn ensure_video_in_channel(
        &self,
        context: &RadarContext,
        video_id: &str,
    ) -> RadarResult<()> {
        let exists: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM radar_videos
                    WHERE video_id=?1 AND account_id=?2 AND channel_id=?3
                )",
                params![video_id, context.account_id, context.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if exists {
            Ok(())
        } else {
            Err(RadarError::new(
                "video_not_found",
                "Vidéo de référence introuvable dans cette niche.",
            ))
        }
    }

    pub fn api_key_status(&self) -> RadarResult<Value> {
        let ctx = self.active_context(None)?;
        let api_key_configured = keyring_store::has_youtube_api_key(&ctx.account_id);
        let oauth_configured = keyring_store::has_youtube_oauth_token(&ctx.account_id);
        let auth_mode = if oauth_configured {
            "oauth"
        } else if api_key_configured {
            "api_key"
        } else {
            "none"
        };
        Ok(serde_json::json!({
            "apiKeyConfigured": api_key_configured || oauth_configured,
            "oauthConfigured": oauth_configured,
            "authMode": auth_mode,
            "accountId": ctx.account_id,
        }))
    }

    pub(crate) fn resolve_youtube_auth(
        &self,
        account_id: &str,
    ) -> RadarResult<Option<youtube::YouTubeAuth>> {
        let api_key = keyring_store::load_youtube_api_key(account_id)?;
        let Some(current) = keyring_store::load_youtube_oauth_token(account_id)? else {
            return youtube::select_youtube_auth(false, None, api_key);
        };
        let now = now_ms();
        if current.expires_at_ms > now + 60_000 && !current.access_token.is_empty() {
            return youtube::select_youtube_auth(true, Some(current.access_token), api_key);
        }
        let mut refreshed_token = None;
        if let Ok(cfg) = crate::google_drive::load_config(&self.database)
            && !cfg.api_v3_client_id.trim().is_empty()
            && let Ok(http) = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
        {
            let secret = crate::google_drive::oauth::load_client_secret()
                .ok()
                .flatten();
            if let Ok(refreshed) = crate::google_drive::oauth::refresh_access_token(
                &http,
                crate::google_drive::oauth::GOOGLE_TOKEN_ENDPOINT,
                &cfg.api_v3_client_id,
                secret.as_deref(),
                &current,
            ) {
                let _ = keyring_store::save_youtube_oauth_token(account_id, &refreshed);
                refreshed_token = Some(refreshed.access_token);
            }
        }
        youtube::select_youtube_auth(true, refreshed_token, api_key)
    }

    pub fn save_api_key(&self, key: &str) -> RadarResult<Value> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(None)?;
        keyring_store::save_youtube_api_key(&ctx.account_id, key)?;
        self.api_key_status()
    }

    pub fn delete_api_key(&self) -> RadarResult<Value> {
        self.ensure_unlocked()?;
        let ctx = self.active_context(None)?;
        keyring_store::delete_youtube_api_key(&ctx.account_id)?;
        self.api_key_status()
    }
}

fn validate_payload(payload: &Value, schema_raw: &str) -> RadarResult<()> {
    let schema: Value = serde_json::from_str(schema_raw).map_err(serialization_error)?;
    validate_schema_value(payload, &schema, "$")
}

fn validate_schema_value(value: &Value, schema: &Value, path: &str) -> RadarResult<()> {
    if let Some(expected_type) = schema.get("type").and_then(Value::as_str) {
        let valid_type = match expected_type {
            "object" => value.is_object(),
            "string" => value.is_string(),
            "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        if !valid_type {
            return Err(invalid_payload(format!("{path}: type {expected_type} attendu")));
        }
    }

    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for field in required.iter().filter_map(Value::as_str) {
            if value.get(field).is_none() {
                return Err(invalid_payload(format!("{path}.{field}: champ requis")));
            }
        }
    }

    if let Some(options) = schema.get("anyOf").and_then(Value::as_array) {
        let matches_option = options.iter().any(|option| {
            option
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|fields| {
                    fields
                        .iter()
                        .filter_map(Value::as_str)
                        .all(|field| value.get(field).is_some())
                })
        });
        if !matches_option {
            return Err(invalid_payload(format!(
                "{path}: au moins un champ d'identification est requis"
            )));
        }
    }

    match value {
        Value::Object(object) => {
            let properties = schema.get("properties").and_then(Value::as_object);
            if schema
                .get("additionalProperties")
                .and_then(Value::as_bool)
                == Some(false)
            {
                for field in object.keys() {
                    if !properties.is_some_and(|properties| properties.contains_key(field)) {
                        return Err(invalid_payload(format!(
                            "{path}.{field}: champ non pris en charge"
                        )));
                    }
                }
            }
            if let Some(properties) = properties {
                for (field, child) in object {
                    if let Some(property_schema) = properties.get(field) {
                        validate_schema_value(child, property_schema, &format!("{path}.{field}"))?;
                    }
                }
            }
        }
        Value::String(text) => {
            let length = text.chars().count();
            if schema
                .get("minLength")
                .and_then(Value::as_u64)
                .is_some_and(|minimum| length < minimum as usize)
                || schema
                    .get("maxLength")
                    .and_then(Value::as_u64)
                    .is_some_and(|maximum| length > maximum as usize)
            {
                return Err(invalid_payload(format!("{path}: longueur hors limites")));
            }
            if schema.get("pattern").and_then(Value::as_str)
                == Some("^UC[A-Za-z0-9_-]{22}$")
                && !(text.len() == 24
                    && text.starts_with("UC")
                    && text[2..]
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')))
            {
                return Err(invalid_payload(format!("{path}: identifiant YouTube invalide")));
            }
            if let Some(options) = schema.get("enum").and_then(Value::as_array)
                && !options.contains(value)
            {
                return Err(invalid_payload(format!("{path}: valeur non autorisée")));
            }
        }
        Value::Number(number) => {
            let integer = number
                .as_i64()
                .map(i128::from)
                .or_else(|| number.as_u64().map(i128::from));
            if let Some(minimum) = schema.get("minimum").and_then(Value::as_i64)
                && integer.is_none_or(|number| number < i128::from(minimum))
            {
                return Err(invalid_payload(format!("{path}: valeur inférieure au minimum")));
            }
            if let Some(maximum) = schema.get("maximum").and_then(Value::as_i64)
                && integer.is_none_or(|number| number > i128::from(maximum))
            {
                return Err(invalid_payload(format!("{path}: valeur supérieure au maximum")));
            }
        }
        _ => {}
    }
    Ok(())
}

fn invalid_payload(detail: String) -> RadarError {
    RadarError::new("invalid_request", format!("Requête créateurs invalide : {detail}"))
}

fn creator_from_row(row: &Row<'_>) -> rusqlite::Result<CreatorRecord> {
    Ok(CreatorRecord {
        creator_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        youtube_channel_id: row.get(3)?,
        handle: row.get(4)?,
        title: row.get(5)?,
        avatar_url: row.get(6)?,
        subscriber_count: row.get(7)?,
        baseline_views: row.get(8)?,
        notes: row.get(9)?,
        last_synced_at_ms: row.get(10)?,
        reference_tier: row.get(11)?,
        market_lang: row.get(12)?,
        cadence_target_days: row.get::<_, Option<i64>>(13)?.map(|v| v.max(0) as u32),
        last_upload_at_ms: row.get(14)?,
        median_upload_interval_days: row.get(15)?,
        uploads_last_30d: row.get::<_, i64>(16)?.max(0) as u32,
        uploads_last_90d: row.get::<_, i64>(17)?.max(0) as u32,
        freshness_status: row.get(18)?,
        growth_velocity_score: row.get(19)?,
        is_faceless: row.get::<_, i64>(22)? != 0,
        platform: row.get(23)?,
        external_creator_id: row.get(24)?,
        created_at_ms: row.get(20)?,
        updated_at_ms: row.get(21)?,
    })
}

fn pattern_from_row(row: &Row<'_>) -> rusqlite::Result<VideoPatternRecord> {
    Ok(VideoPatternRecord {
        pattern_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        video_id: row.get(3)?,
        start_sec: row.get(4)?,
        end_sec: row.get(5)?,
        category: row.get(6)?,
        title: row.get(7)?,
        technique_notes: row.get(8)?,
        target_capability: row.get(9)?,
        visual_format_id: row.get(12).unwrap_or_default(),
        created_at_ms: row.get(10)?,
        updated_at_ms: row.get(11)?,
    })
}

pub(crate) fn validate_video_status(status: &str) -> RadarResult<String> {
    let trimmed = status.trim();
    if VIDEO_STATUSES.contains(&trimmed) {
        Ok(trimmed.to_owned())
    } else {
        Err(RadarError::new(
            "invalid_request",
            format!(
                "Statut vidéo inconnu; valeurs admises : {}.",
                VIDEO_STATUSES.join(", ")
            ),
        ))
    }
}

/// Utilisé par `store_videos` pour les conversions `CreatorVideoRecord`.
pub(crate) fn parse_sponsors(raw: &str) -> rusqlite::Result<Vec<String>> {
    serde_json::from_str(raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            22,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
