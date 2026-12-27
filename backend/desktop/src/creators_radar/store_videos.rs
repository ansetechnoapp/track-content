use super::{
    CreatorRecord, CreatorVideoRecord, CreatorsRadarStore, RadarContext, RadarError, RadarResult,
    database_error, now_ms, parse_sponsors, serialization_error, youtube,
};
use crate::creators_radar::{
    PLATFORM_TIKTOK, PLATFORM_YOUTUBE, SyncReport, TIKTOK_KEY_PREFIX, tiktok_oembed,
};
use rusqlite::{OptionalExtension, Row, params};
use std::collections::HashSet;
use uuid::Uuid;

impl CreatorsRadarStore {
    pub fn list_videos(
        &self,
        channel_id: Option<&str>,
        tab: &str,
        creator_id: Option<&str>,
        include_shorts: bool,
        limit: usize,
        reference_tier: Option<&str>,
        published_within_days: Option<u32>,
    ) -> RadarResult<Vec<CreatorVideoRecord>> {
        let context = self.active_context(channel_id)?;
        let validated_tier = reference_tier
            .map(super::telemetry::validate_reference_tier)
            .transpose()?;
        let cutoff_ms = published_within_days
            .filter(|days| *days > 0)
            .map(|days| now_ms() - i64::from(days) * 86_400_000);
        let (clause, order_by) = match tab {
            "followed" => (
                "source_kind<>'discovery_api'",
                "published_at_ms DESC, updated_at_ms DESC, video_id",
            ),
            "outliers" => (
                "source_kind<>'discovery_api' AND outlier_ratio>=1.5",
                "outlier_ratio DESC, published_at_ms DESC, video_id",
            ),
            "discovery" => (
                "source_kind='discovery_api'",
                "discovery_ratio DESC, published_at_ms DESC, video_id",
            ),
            "to_study" => (
                "status='to_study'",
                "updated_at_ms DESC, published_at_ms DESC, video_id",
            ),
            _ => {
                return Err(RadarError::new(
                    "invalid_request",
                    "Onglet vidéo inconnu; valeurs admises : followed, outliers, discovery, to_study.",
                ));
            }
        };
        let sql = format!(
            "SELECT {} FROM radar_videos
             WHERE account_id=?1 AND channel_id=?2 AND {clause}
               AND (?3 OR is_short=0 OR source_kind='tiktok_pin')
               AND (?4 IS NULL OR creator_id=?4)
               AND (?5 IS NULL OR creator_id IN (
                   SELECT creator_id FROM radar_creators
                   WHERE account_id=?1 AND channel_id=?2 AND reference_tier=?5
               ))
               AND (?6 IS NULL OR published_at_ms>=?6)
             ORDER BY {order_by}
             LIMIT ?7",
            super::VIDEO_COLUMNS
        );
        let mut statement = self
            .database
            .connection
            .prepare(&sql)
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![
                    context.account_id,
                    context.channel_id,
                    include_shorts,
                    creator_id,
                    validated_tier,
                    cutoff_ms,
                    limit.clamp(1, 200) as i64
                ],
                video_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<RadarResult<Vec<_>>>()
    }

    pub fn add_video_by_url(
        &self,
        channel_id: Option<&str>,
        url: &str,
        status: &str,
        title: Option<&str>,
        creator_title: Option<&str>,
    ) -> RadarResult<CreatorVideoRecord> {
        if tiktok_oembed::is_tiktok_url(url) {
            return self.pin_tiktok_url(channel_id, url, status, title);
        }
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let status = super::validate_video_status(status)?;
        let reference = youtube::extract_youtube_video_id(url).ok_or_else(|| {
            RadarError::new(
                "invalid_video_url",
                "Fournissez une URL vidéo YouTube ou TikTok, ou un identifiant vidéo YouTube.",
            )
        })?;
        let video_url = if reference.url_is_short {
            format!("https://www.youtube.com/shorts/{}", reference.video_id)
        } else {
            format!("https://www.youtube.com/watch?v={}", reference.video_id)
        };
        let mut resolved_title = title
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let mut resolved_creator = creator_title
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);

        let auth = self.resolve_youtube_auth(&context.account_id).ok().flatten();
        if resolved_title.is_none() || resolved_creator.is_none() {
            match youtube::fetch_oembed(&video_url) {
                Ok(metadata) => {
                    if resolved_title.is_none() && !metadata.title.trim().is_empty() {
                        resolved_title = Some(metadata.title);
                    }
                    if resolved_creator.is_none() && !metadata.author_name.trim().is_empty() {
                        resolved_creator = Some(metadata.author_name);
                    }
                }
                Err(error) if auth.is_none() => return Err(error),
                Err(_) => {}
            }
        }

        let detail = if let Some(auth) = auth.as_ref() {
            youtube::fetch_video_details(auth, std::slice::from_ref(&reference.video_id))?
                .into_iter()
                .next()
        } else {
            None
        };
        let resolved_title = detail
            .as_ref()
            .map(|value| value.title.trim())
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or(resolved_title)
            .ok_or_else(|| {
                RadarError::new(
                    "video_metadata_missing",
                    "Le titre de la vidéo est indisponible; réessayez ou fournissez --title.",
                )
            })?;
        let resolved_creator = resolved_creator.unwrap_or_default();
        let resolved_thumbnail = detail
            .as_ref()
            .map(|value| value.thumbnail_url.trim())
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| {
                format!(
                    "https://i.ytimg.com/vi/{}/hqdefault.jpg",
                    reference.video_id
                )
            });
        let is_short = youtube::detect_is_short(
            detail.as_ref().map_or(0, |value| value.duration_sec),
            &video_url,
            &resolved_title,
        );
        let sponsors = detail
            .as_ref()
            .map(|value| youtube::extract_sponsor_hints(&value.description))
            .unwrap_or_default();
        let sponsors_json = serde_json::to_string(&sponsors).map_err(serialization_error)?;
        let existing_creator = if resolved_creator.is_empty() {
            None
        } else {
            self.creator_for_video_owner(&context, &resolved_creator)?
        };
        let now = now_ms();
        let video_id = self
            .video_by_youtube_id(&context, &reference.video_id)?
            .map(|video| video.video_id)
            .unwrap_or_else(|| format!("vid_{}", Uuid::new_v4().simple()));
        self.database
            .connection
            .execute(
                "INSERT INTO radar_videos
                 (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,title,
                  description,thumbnail_url,video_url,published_at_ms,duration_sec,is_short,
                  view_count,like_count,comment_count,outlier_ratio,discovery_ratio,source_kind,
                  status,watched,user_notes,sponsors_json,synced_at_ms,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,0,0,
                        'manual_url',?17,0,'',?18,?19,?19,?19)
                 ON CONFLICT(channel_id,youtube_video_id) DO UPDATE SET
                   creator_id=COALESCE(excluded.creator_id, radar_videos.creator_id),
                   creator_title=CASE WHEN excluded.creator_title<>'' THEN excluded.creator_title
                                      ELSE radar_videos.creator_title END,
                   title=excluded.title,
                   description=CASE WHEN excluded.description<>'' THEN excluded.description
                                    ELSE radar_videos.description END,
                   thumbnail_url=CASE WHEN excluded.thumbnail_url<>'' THEN excluded.thumbnail_url
                                      ELSE radar_videos.thumbnail_url END,
                   video_url=excluded.video_url,
                   published_at_ms=CASE WHEN excluded.published_at_ms>0
                                        THEN excluded.published_at_ms
                                        ELSE radar_videos.published_at_ms END,
                   duration_sec=CASE WHEN excluded.duration_sec>0
                                     THEN excluded.duration_sec ELSE radar_videos.duration_sec END,
                   is_short=CASE WHEN excluded.duration_sec>0 OR excluded.is_short=1
                                 THEN excluded.is_short ELSE radar_videos.is_short END,
                   view_count=CASE WHEN excluded.view_count>0
                                   THEN excluded.view_count ELSE radar_videos.view_count END,
                   like_count=CASE WHEN excluded.like_count>0
                                   THEN excluded.like_count ELSE radar_videos.like_count END,
                   comment_count=CASE WHEN excluded.comment_count>0
                                      THEN excluded.comment_count ELSE radar_videos.comment_count END,
                   sponsors_json=CASE WHEN excluded.sponsors_json<>'[]'
                                      THEN excluded.sponsors_json ELSE radar_videos.sponsors_json END,
                   source_kind=CASE WHEN radar_videos.source_kind='followed_rss'
                                    THEN radar_videos.source_kind ELSE excluded.source_kind END,
                   status=excluded.status,
                   synced_at_ms=excluded.synced_at_ms,
                   updated_at_ms=excluded.updated_at_ms",
                params![
                    video_id,
                    context.account_id,
                    context.channel_id,
                    existing_creator.as_ref().map(|creator| creator.creator_id.as_str()),
                    reference.video_id,
                    resolved_creator,
                    resolved_title,
                    detail.as_ref().map_or("", |value| value.description.as_str()),
                    resolved_thumbnail,
                    video_url,
                    detail.as_ref().map_or(0, |value| value.published_at_ms),
                    detail.as_ref().map_or(0, |value| value.duration_sec as i64),
                    is_short,
                    detail.as_ref().map_or(0, |value| value.view_count),
                    detail.as_ref().map_or(0, |value| value.like_count),
                    detail.as_ref().map_or(0, |value| value.comment_count),
                    status,
                    sponsors_json,
                    now
                ],
            )
            .map_err(database_error)?;
        self.video_by_youtube_id(&context, &reference.video_id)?
            .ok_or_else(|| {
                RadarError::new(
                    "database_error",
                    "La vidéo ajoutée n’a pas pu être relue depuis le stockage.",
                )
            })
    }

    pub fn update_video(
        &self,
        channel_id: Option<&str>,
        video_id: &str,
        status: Option<&str>,
        watched: Option<bool>,
        notes: Option<&str>,
    ) -> RadarResult<CreatorVideoRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let status = status
            .map(super::validate_video_status)
            .transpose()?;
        let notes = notes.map(str::trim);
        if notes.is_some_and(|value| value.chars().count() > 2000) {
            return Err(RadarError::new(
                "invalid_request",
                "Les notes personnelles sont limitées à 2000 caractères.",
            ));
        }
        self.video_by_id(&context, video_id)?.ok_or_else(|| {
            RadarError::new("video_not_found", "Vidéo de référence introuvable dans cette niche.")
        })?;
        self.database
            .connection
            .execute(
                "UPDATE radar_videos SET
                   status=COALESCE(?1,status),
                   watched=COALESCE(?2,watched),
                   user_notes=COALESCE(?3,user_notes),
                   updated_at_ms=?4
                 WHERE account_id=?5 AND channel_id=?6 AND video_id=?7",
                params![
                    status,
                    watched,
                    notes,
                    now_ms(),
                    context.account_id,
                    context.channel_id,
                    video_id
                ],
            )
            .map_err(database_error)?;
        self.video_by_id(&context, video_id)?.ok_or_else(|| {
            RadarError::new("database_error", "La vidéo mise à jour est introuvable.")
        })
    }

    pub(crate) fn ingest_feed_videos(
        &self,
        context: &RadarContext,
        creator: &CreatorRecord,
        feed: &[youtube::ParsedFeedVideo],
        include_shorts: bool,
    ) -> RadarResult<usize> {
        let now = now_ms();
        let mut imported = 0;
        for item in feed {
            let video_url = format!(
                "https://www.youtube.com/watch?v={}",
                item.youtube_video_id
            );
            let is_short = youtube::detect_is_short(0, &video_url, &item.title);
            if is_short && !include_shorts {
                continue;
            }
            let thumbnail_url = if item.thumbnail_url.is_empty() {
                format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", item.youtube_video_id)
            } else {
                item.thumbnail_url.clone()
            };
            let sponsors = youtube::extract_sponsor_hints(&item.description);
            let sponsors_json = serde_json::to_string(&sponsors).map_err(serialization_error)?;
            self.database
                .connection
                .execute(
                    "INSERT INTO radar_videos
                     (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,
                      title,description,thumbnail_url,video_url,published_at_ms,duration_sec,
                      is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,
                      source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,
                      created_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,0,?12,?13,0,0,0,0,
                            'followed_rss','inbox',0,'',?14,?15,?15,?15)
                     ON CONFLICT(channel_id,youtube_video_id) DO UPDATE SET
                       creator_id=excluded.creator_id,
                       creator_title=excluded.creator_title,
                       title=excluded.title,
                       description=CASE WHEN excluded.description<>'' THEN excluded.description
                                        ELSE radar_videos.description END,
                       thumbnail_url=excluded.thumbnail_url,
                       video_url=excluded.video_url,
                       published_at_ms=CASE WHEN excluded.published_at_ms>0
                                            THEN excluded.published_at_ms
                                            ELSE radar_videos.published_at_ms END,
                       is_short=CASE WHEN radar_videos.duration_sec>0
                                     THEN radar_videos.is_short ELSE excluded.is_short END,
                       view_count=CASE WHEN excluded.view_count>0
                                       THEN excluded.view_count ELSE radar_videos.view_count END,
                       source_kind='followed_rss',
                       sponsors_json=CASE WHEN excluded.sponsors_json<>'[]'
                                          THEN excluded.sponsors_json
                                          ELSE radar_videos.sponsors_json END,
                       synced_at_ms=excluded.synced_at_ms,
                       updated_at_ms=excluded.updated_at_ms",
                    params![
                        format!("vid_{}", Uuid::new_v4().simple()),
                        context.account_id,
                        context.channel_id,
                        creator.creator_id,
                        item.youtube_video_id,
                        item.creator_title,
                        item.title,
                        item.description,
                        thumbnail_url,
                        video_url,
                        item.published_at_ms,
                        is_short,
                        item.view_count,
                        sponsors_json,
                        now
                    ],
                )
                .map_err(database_error)?;
            imported += 1;
        }
        Ok(imported)
    }

    pub(crate) fn recompute_creator_outliers(
        &self,
        context: &RadarContext,
        creator_id: &str,
    ) -> RadarResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT view_count FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3
                   AND is_short=0 AND view_count>0",
            )
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![context.account_id, context.channel_id, creator_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(database_error)?;
        let views = rows
            .map(|row| row.map_err(database_error))
            .collect::<RadarResult<Vec<_>>>()?;
        drop(statement);
        let baseline = youtube::compute_median_views(&views);
        self.database
            .connection
            .execute(
                "UPDATE radar_creators SET baseline_views=?1
                 WHERE account_id=?2 AND channel_id=?3 AND creator_id=?4",
                params![baseline, context.account_id, context.channel_id, creator_id],
            )
            .map_err(database_error)?;
        self.database
            .connection
            .execute(
                "UPDATE radar_videos
                 SET outlier_ratio=CASE WHEN is_short=0 AND ?1>0 THEN view_count*1.0/?1 ELSE 0 END
                 WHERE account_id=?2 AND channel_id=?3 AND creator_id=?4",
                params![baseline, context.account_id, context.channel_id, creator_id],
            )
            .map_err(database_error)?;
        Ok(())
    }

    fn video_by_id(
        &self,
        context: &RadarContext,
        video_id: &str,
    ) -> RadarResult<Option<CreatorVideoRecord>> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {} FROM radar_videos
                     WHERE account_id=?1 AND channel_id=?2 AND video_id=?3",
                    super::VIDEO_COLUMNS
                ),
                params![context.account_id, context.channel_id, video_id],
                video_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    pub(super) fn video_by_youtube_id(
        &self,
        context: &RadarContext,
        youtube_video_id: &str,
    ) -> RadarResult<Option<CreatorVideoRecord>> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {} FROM radar_videos
                     WHERE account_id=?1 AND channel_id=?2 AND youtube_video_id=?3",
                    super::VIDEO_COLUMNS
                ),
                params![context.account_id, context.channel_id, youtube_video_id],
                video_from_row,
            )
            .optional()
            .map_err(database_error)
    }

    fn creator_for_video_owner(
        &self,
        context: &RadarContext,
        creator_title: &str,
    ) -> RadarResult<Option<CreatorRecord>> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {} FROM radar_creators
                     WHERE account_id=?1 AND channel_id=?2 AND platform='youtube'
                       AND (title=?3 COLLATE NOCASE OR handle=?3 COLLATE NOCASE)
                     ORDER BY CASE WHEN title=?3 COLLATE NOCASE THEN 0 ELSE 1 END
                     LIMIT 1",
                    super::CREATOR_COLUMNS
                ),
                params![context.account_id, context.channel_id, creator_title],
                super::creator_from_row,
            )
            .optional()
            .map_err(database_error)
    }
}

fn video_from_row(row: &Row<'_>) -> rusqlite::Result<CreatorVideoRecord> {
    let youtube_video_id: String = row.get(4)?;
    let (platform, external_video_id) = match youtube_video_id.strip_prefix(TIKTOK_KEY_PREFIX) {
        Some(id) => (PLATFORM_TIKTOK, id.to_owned()),
        None => (PLATFORM_YOUTUBE, youtube_video_id.clone()),
    };
    Ok(CreatorVideoRecord {
        video_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        creator_id: row.get(3)?,
        youtube_video_id,
        platform: platform.to_owned(),
        external_video_id,
        creator_title: row.get(5)?,
        title: row.get(6)?,
        description: row.get(7)?,
        thumbnail_url: row.get(8)?,
        video_url: row.get(9)?,
        published_at_ms: row.get(10)?,
        duration_sec: row.get(11)?,
        is_short: row.get::<_, i64>(12)? != 0,
        view_count: row.get(13)?,
        like_count: row.get(14)?,
        comment_count: row.get(15)?,
        outlier_ratio: row.get(16)?,
        discovery_ratio: row.get(17)?,
        source_kind: row.get(18)?,
        status: row.get(19)?,
        watched: row.get::<_, i64>(20)? != 0,
        user_notes: row.get(21)?,
        sponsors: parse_sponsors(&row.get::<_, String>(22)?)?,
        synced_at_ms: row.get(23)?,
        created_at_ms: row.get(24)?,
        updated_at_ms: row.get(25)?,
    })
}

impl CreatorsRadarStore {
    pub fn sync(
        &self,
        channel_id: Option<&str>,
        creator_id: Option<&str>,
        include_shorts: bool,
    ) -> RadarResult<SyncReport> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let creators = match creator_id.map(str::trim).filter(|value| !value.is_empty()) {
            Some(creator_id) => {
                let creator = self.creator_by_id(&context, creator_id)?;
                if creator.account_id != context.account_id
                    || creator.channel_id != context.channel_id
                {
                    return Err(RadarError::new(
                        "creator_not_found",
                        "Ce créateur n’appartient pas à la niche active.",
                    ));
                }
                if creator.platform != PLATFORM_YOUTUBE {
                    return Err(RadarError::new(
                        "creator_not_syncable",
                        "TikTok ne publie pas de flux : épingle ses vidéos une par une.",
                    ));
                }
                vec![creator]
            }
            None => self.list_youtube_creators(Some(&context.channel_id))?,
        };
        let mut report = SyncReport::default();
        let auth = match self.resolve_youtube_auth(&context.account_id) {
            Ok(auth) => auth,
            Err(error) => {
                report.warnings.push(format!(
                    "Lecture des identifiants YouTube impossible; la synchronisation RSS continue : {}",
                    error.message
                ));
                None
            }
        };
        let mut synced_youtube_ids = HashSet::new();
        let mut synced_creators = Vec::new();
        for creator in &creators {
            match youtube::fetch_rss_feed(&creator.youtube_channel_id) {
                Ok(mut feed) => {
                    if !include_shorts {
                        feed.retain(|video| !youtube::detect_is_short(0, "", &video.title));
                    }
                    report.video_count +=
                        self.ingest_feed_videos(&context, creator, &feed, include_shorts)?;
                    report.creator_count += 1;
                    synced_youtube_ids.insert(creator.youtube_channel_id.clone());
                    synced_creators.push(creator.clone());
                    let now = now_ms();
                    self.database
                        .connection
                        .execute(
                            "UPDATE radar_creators SET last_synced_at_ms=?1, updated_at_ms=?1
                             WHERE account_id=?2 AND channel_id=?3 AND creator_id=?4",
                            params![
                                now,
                                context.account_id,
                                context.channel_id,
                                creator.creator_id
                            ],
                        )
                        .map_err(database_error)?;
                }
                Err(error) => report.warnings.push(format!(
                    "Flux RSS indisponible pour {} : {}",
                    creator.title, error.message
                )),
            }
        }
        if let Some(auth) = auth.as_ref().filter(|_| !synced_youtube_ids.is_empty()) {
            self.enrich_synced_creators(
                &context,
                &synced_creators,
                &synced_youtube_ids,
                auth,
                &mut report,
            )?;
        }
        for creator in &synced_creators {
            self.recompute_creator_outliers(&context, &creator.creator_id)?;
            self.recompute_creator_telemetry(&context, &creator.creator_id)?;
        }
        Ok(report)
    }

    fn enrich_synced_creators(
        &self,
        context: &RadarContext,
        creators: &[CreatorRecord],
        synced_youtube_ids: &HashSet<String>,
        auth: &youtube::YouTubeAuth,
        report: &mut SyncReport,
    ) -> RadarResult<()> {
        let ids = synced_youtube_ids.iter().cloned().collect::<Vec<_>>();
        match youtube::fetch_channel_details(auth, &ids) {
            Ok(details) => {
                for detail in details {
                    self.database
                        .connection
                        .execute(
                            "UPDATE radar_creators
                             SET subscriber_count=?1,
                                 avatar_url=CASE WHEN ?2<>'' THEN ?2 ELSE avatar_url END,
                                 title=CASE WHEN title='' OR title LIKE 'Chaîne%' THEN ?3 ELSE title END
                             WHERE account_id=?4 AND channel_id=?5 AND youtube_channel_id=?6",
                            params![
                                detail.subscriber_count,
                                detail.avatar_url,
                                detail.title,
                                context.account_id,
                                context.channel_id,
                                detail.youtube_channel_id
                            ],
                        )
                        .map_err(database_error)?;
                }
            }
            Err(error) => report
                .warnings
                .push(format!("Enrichissement des chaînes indisponible : {}", error.message)),
        }
        let video_ids = self.youtube_video_ids(context, creators)?;
        match youtube::fetch_video_details(auth, &video_ids) {
            Ok(details) => {
                for detail in details {
                    report.enriched_count += self.apply_video_detail(context, &detail)?;
                }
            }
            Err(error) => report.warnings.push(format!(
                "Enrichissement des vidéos indisponible : {}",
                error.message
            )),
        }
        Ok(())
    }

    fn youtube_video_ids(
        &self,
        context: &RadarContext,
        creators: &[CreatorRecord],
    ) -> RadarResult<Vec<String>> {
        let mut ids = Vec::new();
        for creator in creators {
            let mut statement = self
                .database
                .connection
                .prepare(
                    "SELECT youtube_video_id FROM radar_videos
                     WHERE account_id=?1 AND channel_id=?2 AND creator_id=?3
                     ORDER BY published_at_ms DESC LIMIT 50",
                )
                .map_err(database_error)?;
            let rows = statement
                .query_map(
                    params![context.account_id, context.channel_id, creator.creator_id],
                    |row| row.get::<_, String>(0),
                )
                .map_err(database_error)?;
            for row in rows {
                ids.push(row.map_err(database_error)?);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    fn apply_video_detail(
        &self,
        context: &RadarContext,
        detail: &youtube::VideoDetail,
    ) -> RadarResult<usize> {
        let video_url = format!(
            "https://www.youtube.com/watch?v={}",
            detail.youtube_video_id
        );
        let is_short = youtube::detect_is_short(detail.duration_sec, &video_url, &detail.title);
        let sponsors = youtube::extract_sponsor_hints(&detail.description);
        let sponsors_json = serde_json::to_string(&sponsors).map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "UPDATE radar_videos SET
                   title=CASE WHEN ?1<>'' THEN ?1 ELSE title END,
                   description=CASE WHEN ?2<>'' THEN ?2 ELSE description END,
                   thumbnail_url=CASE WHEN ?3<>'' THEN ?3 ELSE thumbnail_url END,
                   published_at_ms=CASE WHEN ?4>0 THEN ?4 ELSE published_at_ms END,
                   duration_sec=?5,
                   is_short=?6,
                   view_count=?7,
                   like_count=?8,
                   comment_count=?9,
                   sponsors_json=?10,
                   updated_at_ms=?11
                 WHERE account_id=?12 AND channel_id=?13 AND youtube_video_id=?14",
                params![
                    detail.title,
                    detail.description,
                    detail.thumbnail_url,
                    detail.published_at_ms,
                    detail.duration_sec,
                    is_short,
                    detail.view_count,
                    detail.like_count,
                    detail.comment_count,
                    sponsors_json,
                    now_ms(),
                    context.account_id,
                    context.channel_id,
                    detail.youtube_video_id
                ],
            )
            .map_err(database_error)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SponsorHintSummaryItem {
    pub sponsor: String,
    pub mention_count: usize,
    pub creator_count: usize,
    pub sample_video_ids: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NicheSponsorsSummary {
    pub channel_id: String,
    pub total_videos_with_sponsors: usize,
    pub sponsors: Vec<SponsorHintSummaryItem>,
}

impl CreatorsRadarStore {
    pub fn sponsors_summary(
        &self,
        channel_id: Option<&str>,
        limit: usize,
    ) -> RadarResult<NicheSponsorsSummary> {
        let context = self.active_context(channel_id)?;
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT video_id, creator_id, sponsors_json FROM radar_videos
                 WHERE account_id=?1 AND channel_id=?2 AND sponsors_json <> '[]'",
            )
            .map_err(database_error)?;
        let rows = stmt
            .query_map(params![context.account_id, context.channel_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(database_error)?;

        let mut total_videos_with_sponsors = 0usize;
        let mut by_key: std::collections::HashMap<
            String,
            (String, usize, std::collections::HashSet<String>, Vec<String>),
        > = std::collections::HashMap::new();

        for row in rows {
            let (video_id, creator_id, sponsors_json) = row.map_err(database_error)?;
            let sponsors: Vec<String> = serde_json::from_str(&sponsors_json).unwrap_or_default();
            if sponsors.is_empty() {
                continue;
            }
            total_videos_with_sponsors += 1;
            for raw in sponsors {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let key = trimmed.to_lowercase();
                let entry = by_key.entry(key).or_insert_with(|| {
                    (
                        trimmed.to_owned(),
                        0,
                        std::collections::HashSet::new(),
                        Vec::new(),
                    )
                });
                entry.1 += 1;
                entry.2.insert(creator_id.clone());
                if entry.3.len() < 5 && !entry.3.contains(&video_id) {
                    entry.3.push(video_id.clone());
                }
            }
        }

        let mut items: Vec<SponsorHintSummaryItem> = by_key
            .into_values()
            .map(|(sponsor, mention_count, creators, sample_video_ids)| SponsorHintSummaryItem {
                sponsor,
                mention_count,
                creator_count: creators.len(),
                sample_video_ids,
            })
            .collect();
        items.sort_by(|a, b| {
            b.mention_count
                .cmp(&a.mention_count)
                .then(b.creator_count.cmp(&a.creator_count))
                .then(a.sponsor.cmp(&b.sponsor))
        });
        items.truncate(limit.clamp(1, 100));

        Ok(NicheSponsorsSummary {
            channel_id: context.channel_id,
            total_videos_with_sponsors,
            sponsors: items,
        })
    }
}
