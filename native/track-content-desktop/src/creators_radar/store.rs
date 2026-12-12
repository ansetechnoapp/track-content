//! Store SQLite du Hub Créateurs, auto-initialisé et isolé par niche.

use super::{
    CreatorRecord, CreatorVideoRecord, PATTERN_CATEGORIES, RadarError, RadarResult,
    RadarSummary, VIDEO_STATUSES, VideoPatternRecord, database_error, from_hub,
    keyring_store, now_ms, serialization_error, youtube,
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
mod store_discovery;

const CREATOR_SCHEMA: &str =
    include_str!("../../schemas/creators-creator-request.v1.schema.json");
const PATTERN_SCHEMA: &str =
    include_str!("../../schemas/creators-pattern-request.v1.schema.json");

const CREATOR_COLUMNS: &str = "creator_id,account_id,channel_id,youtube_channel_id,handle,title,\
     avatar_url,subscriber_count,baseline_views,notes,last_synced_at_ms,created_at_ms,updated_at_ms";

pub(crate) const VIDEO_COLUMNS: &str = "video_id,account_id,channel_id,creator_id,\
     youtube_video_id,creator_title,title,description,thumbnail_url,video_url,published_at_ms,\
     duration_sec,is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,\
     source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,updated_at_ms";

#[derive(Clone, Debug)]
pub(crate) struct RadarContext {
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
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_radar_patterns_video
                    ON radar_video_patterns(video_id, start_sec ASC);",
            )
            .map_err(database_error)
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
                 WHERE account_id=?1 AND channel_id=?2 AND is_short=0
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
                 WHERE account_id=?1 AND channel_id=?2 AND is_short=0 AND status='to_study'",
            )?,
            benchmarked_count: count(
                "SELECT COUNT(*) FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND status='benchmarked'",
            )?,
            api_key_configured,
            last_synced_at_ms,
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
        let creator_id = format!("cr_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO radar_creators
                 (creator_id,account_id,channel_id,youtube_channel_id,handle,title,avatar_url,
                  subscriber_count,baseline_views,notes,last_synced_at_ms,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,0.0,?9,NULL,?10,?10)
                 ON CONFLICT(channel_id, youtube_channel_id) DO UPDATE SET
                   handle=excluded.handle,
                   title=excluded.title,
                   avatar_url=CASE WHEN excluded.avatar_url<>'' THEN excluded.avatar_url
                                   ELSE radar_creators.avatar_url END,
                   subscriber_count=COALESCE(excluded.subscriber_count,
                                             radar_creators.subscriber_count),
                   notes=CASE WHEN excluded.notes<>'' THEN excluded.notes
                              ELSE radar_creators.notes END,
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
                    now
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
                        title,technique_notes,target_capability,created_at_ms,updated_at_ms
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
        let pattern_id = format!("pat_{}", Uuid::new_v4().simple());
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO radar_video_patterns
                 (pattern_id,account_id,channel_id,video_id,start_sec,end_sec,category,title,
                  technique_notes,target_capability,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)",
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
                    now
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
                        title,technique_notes,target_capability,created_at_ms,updated_at_ms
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
        Ok(serde_json::json!({
            "apiKeyConfigured": keyring_store::has_youtube_api_key(&ctx.account_id),
            "accountId": ctx.account_id,
        }))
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
        created_at_ms: row.get(11)?,
        updated_at_ms: row.get(12)?,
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
