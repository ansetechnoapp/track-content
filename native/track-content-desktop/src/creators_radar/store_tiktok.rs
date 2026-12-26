//! Vidéos TikTok épinglées à la main : des références à regarder, jamais des mesures.
//!
//! TikTok ne donne ici ni vues, ni durée. Ces lignes restent donc hors des calculs YouTube
//! (rythme, fraîcheur, médianes, étude de niche) et leurs chiffres ne sont pas affichés.

use super::{
    CreatorVideoRecord, CreatorsRadarStore, RadarContext, RadarError, RadarResult, database_error,
    now_ms, validate_video_status,
};
use crate::creators_radar::tiktok_oembed::{self, TikTokMetadata, TikTokVideoLink};
use crate::creators_radar::{PLATFORM_TIKTOK, TIKTOK_KEY_PREFIX, TIKTOK_PIN_SOURCE};
use rusqlite::params;
use uuid::Uuid;

const TITLE_MAX_CHARS: usize = 300;

impl CreatorsRadarStore {
    pub fn pin_tiktok_url(
        &self,
        channel_id: Option<&str>,
        raw_url: &str,
        status: &str,
        title: Option<&str>,
    ) -> RadarResult<CreatorVideoRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let status = validate_video_status(status)?;
        let link = tiktok_oembed::parse_video_url(raw_url)?;
        // Le lien suffit : une panne de TikTok n’empêche pas de ranger la référence.
        let metadata = tiktok_oembed::fetch_metadata(&link).unwrap_or_default();
        self.save_tiktok_pin(&context, &link, &status, title, &metadata)
    }

    pub(crate) fn save_tiktok_pin(
        &self,
        context: &RadarContext,
        link: &TikTokVideoLink,
        status: &str,
        title: Option<&str>,
        metadata: &TikTokMetadata,
    ) -> RadarResult<CreatorVideoRecord> {
        let now = now_ms();
        let handle = format!("@{}", link.handle);
        let creator_key = format!("{TIKTOK_KEY_PREFIX}{}", link.handle.to_ascii_lowercase());
        let video_key = format!("{TIKTOK_KEY_PREFIX}{}", link.video_id);
        let creator_title = metadata.author_name.as_deref().unwrap_or(&handle);
        let known_title = [title, metadata.title.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|title| !title.is_empty())
            .map(|title| title.chars().take(TITLE_MAX_CHARS).collect::<String>());
        let video_title = known_title.clone().unwrap_or_else(|| format!("Vidéo TikTok de {handle}"));

        let transaction =
            self.database.connection.unchecked_transaction().map_err(database_error)?;
        // Même pôle par défaut que le formulaire d’ajout ; il se change dans « Gérer ».
        transaction
            .execute(
                "INSERT INTO radar_creators
                 (creator_id,account_id,channel_id,youtube_channel_id,handle,title,reference_tier,
                  market_lang,platform,external_creator_id,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,'local_leaders','fr',?7,?5,?8,?8)
                 ON CONFLICT(channel_id,youtube_channel_id) DO UPDATE SET
                   updated_at_ms=excluded.updated_at_ms",
                params![
                    format!("cr_{}", Uuid::new_v4().simple()),
                    context.account_id,
                    context.channel_id,
                    creator_key,
                    handle,
                    creator_title,
                    PLATFORM_TIKTOK,
                    now,
                ],
            )
            .map_err(database_error)?;
        transaction
            .execute(
                "INSERT INTO radar_videos
                 (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,title,
                  thumbnail_url,video_url,published_at_ms,is_short,source_kind,status,
                  synced_at_ms,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,
                        (SELECT creator_id FROM radar_creators
                         WHERE channel_id=?3 AND youtube_channel_id=?4),
                        ?5,?6,?7,?8,?9,?10,1,?11,?12,?13,?13,?13)
                 ON CONFLICT(channel_id,youtube_video_id) DO UPDATE SET
                   creator_id=excluded.creator_id,
                   title=CASE WHEN ?14 THEN excluded.title ELSE radar_videos.title END,
                   thumbnail_url=CASE WHEN excluded.thumbnail_url<>'' THEN excluded.thumbnail_url
                                      ELSE radar_videos.thumbnail_url END,
                   status=excluded.status,
                   synced_at_ms=excluded.synced_at_ms,
                   updated_at_ms=excluded.updated_at_ms",
                params![
                    format!("vid_{}", Uuid::new_v4().simple()),
                    context.account_id,
                    context.channel_id,
                    creator_key,
                    video_key,
                    creator_title,
                    video_title,
                    metadata.thumbnail_url.as_deref().unwrap_or_default(),
                    link.canonical_url,
                    tiktok_oembed::created_at_ms(&link.video_id, now).unwrap_or(0),
                    TIKTOK_PIN_SOURCE,
                    status,
                    now,
                    known_title.is_some(),
                ],
            )
            .map_err(database_error)?;
        transaction.commit().map_err(database_error)?;
        self.video_by_youtube_id(context, &video_key)?.ok_or_else(|| {
            RadarError::new("database_error", "La vidéo épinglée n’a pas pu être relue.")
        })
    }
}
