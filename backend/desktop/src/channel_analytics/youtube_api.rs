//! Adaptateur synchrone YouTube Analytics API v2 (0 Mo CEF, courbe de 100 points).
//!
//! Une seule requête couvre plusieurs vidéos quand la dimension `video` accompagne
//! le filtre `video` ; seule la courbe de rétention se lit vidéo par vidéo.

use super::{
    AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelAnalyticsProvider,
    ChannelAnalyticsSnapshot, RetentionPoint, google_api::GoogleApi, now_ms,
};
use crate::creators_radar::youtube::extract_youtube_video_id;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use url::Url;

pub const YOUTUBE_ANALYTICS_REPORTS_URL: &str = "https://youtubeanalytics.googleapis.com/v2/reports";
pub const YOUTUBE_ANALYTICS_SOURCE: &str = "youtube_analytics_v2";
/// Google refuse un rapport de trafic au-delà de 50 000 couples vidéo × jour.
const MAX_VIDEO_DAYS: i64 = 50_000;
const DAY_MS: i64 = 86_400_000;

/// Jours entiers au fuseau de YouTube (heure du Pacifique).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalyticsWindow {
    pub start: String,
    pub end: String,
    pub days: i64,
}

impl AnalyticsWindow {
    /// Période terminée hier. Google coupe lui-même les 48 à 72 h pas encore traitées.
    pub fn last_days(days: u32, now_ms: i64) -> Self {
        Self::between(now_ms - i64::from(days) * DAY_MS, now_ms - DAY_MS)
    }

    pub fn since(start_ms: i64, now_ms: i64) -> Self {
        Self::between(start_ms.min(now_ms), now_ms)
    }

    fn between(start_ms: i64, end_ms: i64) -> Self {
        let start = pacific_day(start_ms);
        let end = pacific_day(end_ms).max(start);
        Self {
            start: start.to_string(),
            end: end.to_string(),
            days: (end - start).whole_days() + 1,
        }
    }
}

fn pacific_day(epoch_ms: i64) -> time::Date {
    let local = epoch_ms.saturating_sub(8 * 3_600_000).div_euclid(1_000);
    time::OffsetDateTime::from_unix_timestamp(local)
        .unwrap_or(time::OffsetDateTime::UNIX_EPOCH)
        .date()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoTotals {
    pub views: u64,
    pub avg_view_duration_sec: Option<f64>,
    pub avg_view_percentage: Option<f64>,
    pub subscribers_gained: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrafficSources {
    pub views_by_source: Value,
    pub search_pct: Option<f64>,
}

pub struct YouTubeAnalyticsV2Provider {
    api: GoogleApi,
    access_token: String,
}

impl ChannelAnalyticsProvider for YouTubeAnalyticsV2Provider {
    fn platform(&self) -> AnalyticsPlatform {
        AnalyticsPlatform::Youtube
    }

    fn source_kind(&self) -> &'static str {
        YOUTUBE_ANALYTICS_SOURCE
    }
}

impl YouTubeAnalyticsV2Provider {
    pub fn new(access_token: impl Into<String>) -> AnalyticsResult<Self> {
        Ok(Self {
            api: GoogleApi::new("YouTube Analytics API")?,
            access_token: access_token.into(),
        })
    }

    pub fn fetch_channel_summary(
        &self,
        account_id: &str,
        channel_id: &str,
        period_days: u32,
    ) -> AnalyticsResult<ChannelAnalyticsSnapshot> {
        let body = self.query(
            &AnalyticsWindow::last_days(period_days, now_ms()),
            &[(
                "metrics",
                "views,estimatedMinutesWatched,averageViewDuration,averageViewPercentage,subscribersGained,subscribersLost",
            )],
        )?;
        parse_channel_summary_report(&body, account_id, channel_id, period_days)
    }

    pub fn fetch_video_totals(
        &self,
        video_ids: &[String],
        window: &AnalyticsWindow,
    ) -> AnalyticsResult<HashMap<String, VideoTotals>> {
        if video_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let body = self.query(
            window,
            &[
                ("metrics", "views,averageViewDuration,averageViewPercentage,subscribersGained"),
                ("dimensions", "video"),
                ("filters", &video_filter(video_ids)?),
                ("sort", "-views"),
                ("maxResults", "200"),
            ],
        )?;
        parse_video_totals_report(&body)
    }

    pub fn fetch_traffic_sources(
        &self,
        video_ids: &[String],
        window: &AnalyticsWindow,
    ) -> AnalyticsResult<HashMap<String, TrafficSources>> {
        let mut sources = HashMap::new();
        let per_request = usize::try_from(MAX_VIDEO_DAYS / window.days.max(1))
            .unwrap_or(1)
            .max(1);
        for chunk in video_ids.chunks(per_request) {
            let body = self.query(
                window,
                &[
                    ("metrics", "views"),
                    ("dimensions", "video,insightTrafficSourceType"),
                    ("filters", &video_filter(chunk)?),
                ],
            )?;
            sources.extend(parse_traffic_sources_report(&body)?);
        }
        Ok(sources)
    }

    pub fn fetch_retention_curve(
        &self,
        video_id: &str,
        window: &AnalyticsWindow,
    ) -> AnalyticsResult<Vec<RetentionPoint>> {
        let body = self.query(
            window,
            &[
                ("metrics", "audienceWatchRatio,relativeRetentionPerformance"),
                ("dimensions", "elapsedVideoTimeRatio"),
                ("filters", &video_filter(&[video_id.to_owned()])?),
            ],
        )?;
        parse_video_retention_curve(&body)
    }

    fn query(&self, window: &AnalyticsWindow, params: &[(&str, &str)]) -> AnalyticsResult<String> {
        let mut url = Url::parse(YOUTUBE_ANALYTICS_REPORTS_URL)
            .map_err(|error| AnalyticsError::new("invalid_url", error.to_string()))?;
        url.query_pairs_mut()
            .append_pair("ids", "channel==MINE")
            .append_pair("startDate", &window.start)
            .append_pair("endDate", &window.end)
            .extend_pairs(params);
        self.api.get(&url, &self.access_token)
    }
}

/// Refuse tout identifiant qui pourrait ajouter un autre filtre à la requête.
fn video_filter(video_ids: &[String]) -> AnalyticsResult<String> {
    for id in video_ids {
        if extract_youtube_video_id(id).is_none_or(|video| video.video_id != *id) {
            return Err(AnalyticsError::new(
                "invalid_external_video_id",
                format!("« {id} » n’est pas un identifiant de vidéo YouTube."),
            ));
        }
    }
    Ok(format!("video=={}", video_ids.join(",")))
}

fn rows(body: &str, label: &str) -> AnalyticsResult<Vec<Vec<Value>>> {
    let payload: Value = serde_json::from_str(body).map_err(|error| {
        AnalyticsError::new("invalid_json", format!("Réponse YouTube illisible ({label}) : {error}"))
    })?;
    Ok(payload
        .get("rows")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(|row| row.as_array().cloned()).collect())
        .unwrap_or_default())
}

pub fn parse_channel_summary_report(
    body: &str,
    account_id: &str,
    channel_id: &str,
    period_days: u32,
) -> AnalyticsResult<ChannelAnalyticsSnapshot> {
    // Aucune ligne : aucune vue sur la période, les moyennes n’existent pas.
    let row = rows(body, "chaîne")?.into_iter().next().unwrap_or_default();
    Ok(ChannelAnalyticsSnapshot {
        snapshot_id: format!("ytv2:{channel_id}:{period_days}d"),
        account_id: account_id.to_owned(),
        channel_id: channel_id.to_owned(),
        platform: AnalyticsPlatform::Youtube,
        source_kind: YOUTUBE_ANALYTICS_SOURCE.to_owned(),
        period_days: Some(period_days),
        views: count(row.first()).unwrap_or(0),
        watch_minutes: number(row.get(1)),
        avg_view_duration_sec: number(row.get(2)),
        avg_view_percentage: number(row.get(3)),
        completion_rate_pct: None,
        impressions: None,
        ctr_pct: None,
        subscribers_gained: signed(row.get(4)),
        subscribers_lost: signed(row.get(5)),
        median_recent_views: None,
        captured_at_ms: now_ms(),
        extra_json: json!({}),
    })
}

pub fn parse_video_retention_curve(body: &str) -> AnalyticsResult<Vec<RetentionPoint>> {
    let mut curve: Vec<RetentionPoint> = rows(body, "rétention")?
        .iter()
        .filter_map(|row| {
            // `audienceWatchRatio` vaut 1.0 pour 100 % ; il dépasse 1.0 quand un passage est revu.
            Some(RetentionPoint {
                ratio: number(row.first())?.clamp(0.0, 1.0),
                watch_pct: (number(row.get(1))? * 1_000.0).round() / 10.0,
                relative_performance: number(row.get(2)),
            })
        })
        .collect();
    curve.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
    Ok(curve)
}

pub fn parse_video_totals_report(body: &str) -> AnalyticsResult<HashMap<String, VideoTotals>> {
    Ok(rows(body, "vidéos")?
        .iter()
        .filter_map(|row| {
            Some((
                row.first()?.as_str()?.to_owned(),
                VideoTotals {
                    views: count(row.get(1))?,
                    avg_view_duration_sec: number(row.get(2)),
                    avg_view_percentage: number(row.get(3)),
                    subscribers_gained: signed(row.get(4)),
                },
            ))
        })
        .collect())
}

pub fn parse_traffic_sources_report(body: &str) -> AnalyticsResult<HashMap<String, TrafficSources>> {
    let mut by_video: HashMap<String, Map<String, Value>> = HashMap::new();
    for row in rows(body, "sources de trafic")? {
        if let (Some(video), Some(source), Some(views)) = (
            row.first().and_then(Value::as_str),
            row.get(1).and_then(Value::as_str),
            count(row.get(2)),
        ) {
            by_video
                .entry(video.to_owned())
                .or_default()
                .insert(source.to_owned(), json!(views));
        }
    }
    Ok(by_video
        .into_iter()
        .map(|(video, sources)| {
            let total: u64 = sources.values().filter_map(Value::as_u64).sum();
            let search = sources.get("YT_SEARCH").and_then(Value::as_u64).unwrap_or(0);
            let search_pct =
                (total > 0).then(|| (search as f64 / total as f64 * 1_000.0).round() / 10.0);
            (
                video,
                TrafficSources {
                    views_by_source: Value::Object(sources),
                    search_pct,
                },
            )
        })
        .collect())
}

/// Part de l’audience encore présente à `target_sec`, interpolée entre deux points.
/// `None` si la vidéo finit avant ou si sa durée est inconnue.
pub fn compute_hook_hold_at_seconds(
    curve: &[RetentionPoint],
    published_duration_us: Option<i64>,
    target_sec: f64,
) -> Option<f64> {
    let duration_sec = published_duration_us.filter(|duration| *duration > 0)? as f64 / 1_000_000.0;
    if duration_sec < target_sec {
        return None;
    }
    let target = target_sec / duration_sec;
    let after = curve.iter().position(|point| point.ratio >= target)?;
    let next = &curve[after];
    let value = match after.checked_sub(1).map(|index| &curve[index]) {
        Some(previous) if next.ratio > previous.ratio => {
            let share = (target - previous.ratio) / (next.ratio - previous.ratio);
            previous.watch_pct + (next.watch_pct - previous.watch_pct) * share
        }
        _ => next.watch_pct,
    };
    Some((value * 10.0).round() / 10.0)
}

fn number(value: Option<&Value>) -> Option<f64> {
    value.and_then(Value::as_f64).filter(|value| value.is_finite())
}

fn count(value: Option<&Value>) -> Option<u64> {
    number(value).map(|value| value.max(0.0).round() as u64)
}

fn signed(value: Option<&Value>) -> Option<i64> {
    number(value).map(|value| value.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_uses_pacific_days_and_counts_them() {
        // 26/12/2026 03:00 UTC : encore le 25 en heure du Pacifique.
        let now = 1_798_254_000_000;
        let window = AnalyticsWindow::last_days(28, now);
        assert_eq!((window.start.as_str(), window.end.as_str()), ("2026-11-27", "2026-12-24"));
        assert_eq!(window.days, 28);
        assert_eq!(AnalyticsWindow::since(now + DAY_MS, now).days, 1);
    }

    /// Jeton faux : le moindre appel à Google échouerait.
    #[test]
    fn a_channel_without_video_asks_google_nothing() {
        let api = YouTubeAnalyticsV2Provider::new("faux-jeton").unwrap();
        let window = AnalyticsWindow::last_days(28, now_ms());
        assert!(api.fetch_video_totals(&[], &window).unwrap().is_empty());
        assert!(api.fetch_traffic_sources(&[], &window).unwrap().is_empty());
        let auth = crate::creators_radar::youtube::YouTubeAuth::OAuthBearer("faux-jeton".into());
        assert!(crate::creators_radar::youtube::fetch_video_details(&auth, &[]).unwrap().is_empty());
    }

    #[test]
    fn a_video_id_cannot_inject_a_filter() {
        assert_eq!(
            video_filter(&["abc12345678".into(), "dQw4w9WgXcQ".into()]).unwrap(),
            "video==abc12345678,dQw4w9WgXcQ"
        );
        for bad in ["abc;country==FR", "", "https://youtu.be/dQw4w9WgXcQ"] {
            assert_eq!(
                video_filter(&[bad.to_owned()]).unwrap_err().code,
                "invalid_external_video_id"
            );
        }
    }

    #[test]
    fn the_hook_is_interpolated_and_unknown_for_shorter_videos() {
        let curve = parse_video_retention_curve(r#"{"rows":[[0.05,0.70,0.6],[0.0,1.0,0.5],[0.15,0.50]]}"#).unwrap();
        assert_eq!(curve.len(), 3);
        // 30 s sur 300 s : à mi-chemin entre 70 % et 50 %.
        assert_eq!(compute_hook_hold_at_seconds(&curve, Some(300_000_000), 30.0), Some(60.0));
        assert_eq!(compute_hook_hold_at_seconds(&curve, Some(20_000_000), 30.0), None);
        assert_eq!(compute_hook_hold_at_seconds(&curve, None, 30.0), None);
        assert_eq!(compute_hook_hold_at_seconds(&[], Some(300_000_000), 30.0), None);
    }

    #[test]
    fn an_empty_report_never_becomes_a_zero_average() {
        let summary = parse_channel_summary_report(r#"{"columnHeaders":[]}"#, "acc", "ch", 28).unwrap();
        assert_eq!(summary.views, 0);
        assert_eq!(summary.avg_view_percentage, None);
        assert_eq!(summary.subscribers_gained, None);
        assert!(parse_video_totals_report("{}").unwrap().is_empty());
        assert_eq!(parse_channel_summary_report("<html>", "acc", "ch", 28).unwrap_err().code, "invalid_json");
    }
}
