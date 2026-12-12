use super::{
    CreatorVideoRecord, CreatorsRadarStore, RadarError, RadarResult, database_error,
    keyring_store, now_ms, serialization_error, youtube,
};
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

impl CreatorsRadarStore {
    pub fn discover(
        &self,
        channel_id: Option<&str>,
        query: &str,
        max_results: usize,
    ) -> RadarResult<Vec<CreatorVideoRecord>> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let query = query.trim();
        if query.is_empty() || query.chars().count() > 200 {
            return Err(RadarError::new(
                "invalid_request",
                "La recherche doit contenir entre 1 et 200 caractères.",
            ));
        }
        let api_key = keyring_store::load_youtube_api_key(&context.account_id)?.ok_or_else(|| {
            RadarError::new(
                "youtube_api_key_missing",
                "Ajoutez une clé gratuite YouTube Data API v3 dans le Keyring du compte actif avant de rechercher des outsiders.",
            )
        })?;
        let references = youtube::search_videos(&api_key, query, max_results)?;
        let followed = self
            .list_creators(Some(&context.channel_id))?
            .into_iter()
            .map(|creator| creator.youtube_channel_id)
            .collect::<HashSet<_>>();
        let ids = references
            .iter()
            .map(|reference| reference.youtube_video_id.clone())
            .collect::<Vec<_>>();
        let details = youtube::fetch_video_details(&api_key, &ids)?;
        let channel_ids = references
            .iter()
            .map(|reference| reference.youtube_channel_id.clone())
            .collect::<Vec<_>>();
        let channel_map = youtube::fetch_channel_details(&api_key, &channel_ids)?
            .into_iter()
            .map(|channel| (channel.youtube_channel_id.clone(), channel))
            .collect::<HashMap<_, _>>();
        let reference_map = references
            .into_iter()
            .map(|reference| (reference.youtube_video_id, reference.youtube_channel_id))
            .collect::<HashMap<_, _>>();
        let now = now_ms();
        let mut found = Vec::new();
        for detail in details {
            let Some(youtube_channel_id) = reference_map.get(&detail.youtube_video_id) else {
                continue;
            };
            if followed.contains(youtube_channel_id)
                || youtube::detect_is_short(
                    detail.duration_sec,
                    &format!("https://www.youtube.com/watch?v={}", detail.youtube_video_id),
                    &detail.title,
                )
            {
                continue;
            }
            let channel = channel_map.get(youtube_channel_id);
            let subscriber_count = channel.map_or(0, |value| value.subscriber_count);
            let discovery_ratio = if subscriber_count > 0 {
                detail.view_count as f64 / subscriber_count as f64
            } else {
                0.0
            };
            let sponsors = youtube::extract_sponsor_hints(&detail.description);
            let sponsors_json = serde_json::to_string(&sponsors).map_err(serialization_error)?;
            let video_id = self
                .video_by_youtube_id(&context, &detail.youtube_video_id)?
                .map(|video| video.video_id)
                .unwrap_or_else(|| format!("vid_{}", Uuid::new_v4().simple()));
            let creator_title = channel.map_or("", |value| value.title.as_str());
            let thumbnail = if detail.thumbnail_url.is_empty() {
                format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", detail.youtube_video_id)
            } else {
                detail.thumbnail_url.clone()
            };
            self.database
                .connection
                .execute(
                    "INSERT INTO radar_videos
                     (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,
                      title,description,thumbnail_url,video_url,published_at_ms,duration_sec,
                      is_short,view_count,like_count,comment_count,outlier_ratio,discovery_ratio,
                      source_kind,status,watched,user_notes,sponsors_json,synced_at_ms,
                      created_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,NULL,?4,?5,?6,?7,?8,?9,?10,?11,0,?12,?13,?14,0,?15,
                            'discovery_api','inbox',0,'',?16,?17,?17,?17)
                     ON CONFLICT(channel_id,youtube_video_id) DO UPDATE SET
                       creator_title=excluded.creator_title,
                       title=excluded.title,
                       description=excluded.description,
                       thumbnail_url=excluded.thumbnail_url,
                       video_url=excluded.video_url,
                       published_at_ms=excluded.published_at_ms,
                       duration_sec=excluded.duration_sec,
                       is_short=excluded.is_short,
                       view_count=excluded.view_count,
                       like_count=excluded.like_count,
                       comment_count=excluded.comment_count,
                       discovery_ratio=excluded.discovery_ratio,
                       source_kind='discovery_api',
                       sponsors_json=excluded.sponsors_json,
                       synced_at_ms=excluded.synced_at_ms,
                       updated_at_ms=excluded.updated_at_ms",
                    params![
                        video_id,
                        context.account_id,
                        context.channel_id,
                        detail.youtube_video_id,
                        creator_title,
                        detail.title,
                        detail.description,
                        thumbnail,
                        format!("https://www.youtube.com/watch?v={}", detail.youtube_video_id),
                        detail.published_at_ms,
                        detail.duration_sec,
                        detail.view_count,
                        detail.like_count,
                        detail.comment_count,
                        discovery_ratio,
                        sponsors_json,
                        now
                    ],
                )
                .map_err(database_error)?;
            if let Some(video) = self.video_by_youtube_id(&context, &detail.youtube_video_id)? {
                found.push(video);
            }
        }
        found.sort_by(|left, right| {
            right
                .discovery_ratio
                .total_cmp(&left.discovery_ratio)
                .then_with(|| right.published_at_ms.cmp(&left.published_at_ms))
        });
        Ok(found)
    }
}
