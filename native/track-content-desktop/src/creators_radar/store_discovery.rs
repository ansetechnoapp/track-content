use super::{
    CreatorVideoRecord, CreatorsRadarStore, RadarError, RadarResult, database_error,
    keyring_store, now_ms, serialization_error, youtube,
};
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

#[derive(Clone, Debug, Default)]
pub struct DiscoverOptions {
    pub max_results: usize,
    pub tier: Option<String>,
    pub lang: Option<String>,
    pub max_subs: Option<i64>,
    pub published_within_days: Option<u32>,
}

impl CreatorsRadarStore {
    pub fn discover(
        &self,
        channel_id: Option<&str>,
        query: &str,
        max_results: usize,
    ) -> RadarResult<Vec<CreatorVideoRecord>> {
        self.discover_with_options(
            channel_id,
            query,
            DiscoverOptions {
                max_results,
                ..DiscoverOptions::default()
            },
        )
    }

    pub fn discover_with_options(
        &self,
        channel_id: Option<&str>,
        query: &str,
        options: DiscoverOptions,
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
        let validated_tier = options
            .tier
            .as_deref()
            .map(super::telemetry::validate_reference_tier)
            .transpose()?;
        let normalized_lang = options
            .lang
            .as_deref()
            .map(super::telemetry::normalize_market_lang)
            .transpose()?;
        let effective_max_subs = options.max_subs.or_else(|| {
            if validated_tier == Some("rising_challengers") {
                Some(150_000)
            } else {
                None
            }
        });
        let cutoff_ms = options
            .published_within_days
            .filter(|d| *d > 0)
            .map(|days| now_ms() - i64::from(days) * 86_400_000);
        let published_after = cutoff_ms.and_then(format_rfc3339_utc);
        let api_key = keyring_store::load_youtube_api_key(&context.account_id)?.ok_or_else(|| {
            RadarError::new(
                "youtube_api_key_missing",
                "Ajoutez une clé gratuite YouTube Data API v3 dans le Keyring du compte actif avant de rechercher des outsiders.",
            )
        })?;
        let references = youtube::search_videos_with_options(
            &api_key,
            query,
            options.max_results.max(1),
            normalized_lang.as_deref(),
            published_after.as_deref(),
        )?;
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
            if let Some(max_subs) = effective_max_subs
                && subscriber_count > max_subs
            {
                continue;
            }
            if let Some(cutoff) = cutoff_ms
                && detail.published_at_ms > 0
                && detail.published_at_ms < cutoff
            {
                continue;
            }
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

fn format_rfc3339_utc(ms: i64) -> Option<String> {
    if ms < 0 {
        return None;
    }
    let total_secs = ms / 1000;
    let days = total_secs / 86_400;
    let rem = total_secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    // Civil from days (Howard Hinnant algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    Some(format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z"))
}
