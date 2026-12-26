//! Met à jour les chiffres d’une chaîne : YouTube par ses API, TikTok par ses exports CSV.

use super::{
    AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelScope, VideoAnalyticsSnapshot,
    now_ms,
    store::ChannelAnalyticsStore,
    tiktok_csv::{parse_tiktok_overview_csv, parse_tiktok_video_retention_csv},
    youtube_api::{
        AnalyticsWindow, YOUTUBE_ANALYTICS_SOURCE, YouTubeAnalyticsV2Provider,
        compute_hook_hold_at_seconds,
    },
    youtube_oauth::{ChannelOAuthState, access_token},
    youtube_reporting::{YouTubeReportingV1Client, parse_reach_basic_csv},
};
use crate::creators_radar::youtube::{YouTubeAuth, fetch_rss_feed, fetch_video_details};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::Path;

pub const SYNC_PERIOD_DAYS: u32 = 28;
/// Vidéos du plan relues à chaque fois, en plus des 15 dernières du flux public.
const MAX_LINKED_VIDEOS: usize = 25;
const MAX_CSV_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeSyncReport {
    pub channel_id: String,
    pub views_28d: u64,
    pub videos: usize,
    pub curves: usize,
    /// Ce qui a manqué sans empêcher le reste.
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachSyncReport {
    pub channel_id: String,
    /// Google prépare le premier fichier en 24 à 48 h après la création du suivi.
    pub job_created: bool,
    pub new_reports: usize,
    pub days: usize,
    pub videos_updated: usize,
    pub videos_unknown: usize,
}

/// Lit la chaîne sur 28 jours, puis ses vidéos depuis leur publication.
pub fn sync_youtube(scope: &ChannelScope) -> AnalyticsResult<YouTubeSyncReport> {
    scope.ensure_unlocked()?;
    scope.require(AnalyticsPlatform::Youtube)?;
    let store = ChannelAnalyticsStore::open()?;
    with_token(scope, &store, |token| pull_videos(scope, &store, token))
}

/// Télécharge seulement les rapports d’impressions pas encore lus.
pub fn sync_reach(scope: &ChannelScope) -> AnalyticsResult<ReachSyncReport> {
    scope.ensure_unlocked()?;
    scope.require(AnalyticsPlatform::Youtube)?;
    let store = ChannelAnalyticsStore::open()?;
    with_token(scope, &store, |token| pull_reach(scope, &store, token))
}

/// Retient l’état de la connexion : un accès révoqué se voit même sans aucun chiffre enregistré.
fn with_token<T>(
    scope: &ChannelScope,
    store: &ChannelAnalyticsStore,
    run: impl FnOnce(&str) -> AnalyticsResult<T>,
) -> AnalyticsResult<T> {
    let channel_id = &scope.channel.channel_id;
    let result = access_token(channel_id).and_then(|token| run(&token));
    let state = match &result {
        Ok(_) => ChannelOAuthState::Connected,
        Err(error) if error.code == "reauth_required" => ChannelOAuthState::ReauthRequired,
        Err(_) => return result,
    };
    store.set_auth_state(&scope.account_id, channel_id, state)?;
    result
}

fn pull_videos(
    scope: &ChannelScope,
    store: &ChannelAnalyticsStore,
    token: &str,
) -> AnalyticsResult<YouTubeSyncReport> {
    let (account_id, channel_id) = (scope.account_id.as_str(), scope.channel.channel_id.as_str());
    let external_channel_id = scope.channel.external_channel_id.as_deref();
    let api = YouTubeAnalyticsV2Provider::new(token)?;
    let now = now_ms();
    let mut warnings = Vec::new();

    let summary = api.fetch_channel_summary(account_id, channel_id, SYNC_PERIOD_DAYS)?;
    store.upsert_channel_snapshot(&summary)?;

    let mut ids = store.published_video_ids(account_id, channel_id)?;
    ids.truncate(MAX_LINKED_VIDEOS);
    match external_channel_id.map(fetch_rss_feed) {
        Some(Ok(feed)) => ids.extend(feed.into_iter().map(|video| video.youtube_video_id)),
        Some(Err(error)) => warnings.push(error.message),
        None => {}
    }
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));

    // Une vidéo supprimée ou passée en privé disparaît de cette réponse.
    // Chaîne neuve, sans vidéo : le résumé suffit, rien d’autre à demander à Google.
    let details = if ids.is_empty() {
        Vec::new()
    } else {
        fetch_video_details(&YouTubeAuth::OAuthBearer(token.to_owned()), &ids)
            .map_err(|error| AnalyticsError::new(error.code, error.message))?
    };
    let ids: Vec<String> = details.iter().map(|video| video.youtube_video_id.clone()).collect();
    let first_day = details
        .iter()
        .map(|video| video.published_at_ms)
        .filter(|published| *published > 0)
        .min()
        .unwrap_or(now);
    let window = AnalyticsWindow::since(first_day, now);
    let totals = api.fetch_video_totals(&ids, &window)?;
    let traffic = tolerate(api.fetch_traffic_sources(&ids, &window), &mut warnings)?.unwrap_or_default();

    let mut curves = 0;
    for video in &details {
        let id = &video.youtube_video_id;
        let window = AnalyticsWindow::since(video.published_at_ms, now);
        let curve = tolerate(api.fetch_retention_curve(id, &window), &mut warnings)?.unwrap_or_default();
        curves += usize::from(!curve.is_empty());
        let duration_us = (video.duration_sec > 0).then(|| i64::from(video.duration_sec) * 1_000_000);
        let hook_sec = AnalyticsPlatform::Youtube.hook_seconds(duration_us);
        let numbers = totals.get(id);
        let sources = traffic.get(id);
        store.upsert_video_snapshot(&VideoAnalyticsSnapshot {
            source_kind: YOUTUBE_ANALYTICS_SOURCE.to_owned(),
            title: video.title.clone(),
            published_at_ms: (video.published_at_ms > 0).then_some(video.published_at_ms),
            published_duration_us: duration_us,
            views: numbers.map(|numbers| numbers.views),
            avg_view_duration_sec: numbers.and_then(|numbers| numbers.avg_view_duration_sec),
            avg_view_percentage: numbers.and_then(|numbers| numbers.avg_view_percentage),
            subscribers_gained: numbers.and_then(|numbers| numbers.subscribers_gained),
            hook_hold_pct: compute_hook_hold_at_seconds(&curve, duration_us, hook_sec),
            search_traffic_pct: sources.and_then(|sources| sources.search_pct),
            traffic_sources_json: sources.map_or_else(|| json!({}), |sources| sources.views_by_source.clone()),
            retention_curve: curve,
            ..VideoAnalyticsSnapshot::unknown(account_id, channel_id, AnalyticsPlatform::Youtube, id.clone())
        })?;
    }
    // Les impressions déjà téléchargées rejoignent aussi les vidéos qui viennent d’arriver.
    if let Some(external_channel_id) = external_channel_id {
        store.merge_video_reach_metrics(account_id, channel_id, external_channel_id)?;
    }
    Ok(YouTubeSyncReport {
        channel_id: channel_id.to_owned(),
        views_28d: summary.views,
        videos: details.len(),
        curves,
        warnings,
    })
}

fn pull_reach(
    scope: &ChannelScope,
    store: &ChannelAnalyticsStore,
    token: &str,
) -> AnalyticsResult<ReachSyncReport> {
    let channel_id = scope.channel.channel_id.as_str();
    let external_channel_id = scope.channel.external_channel_id.as_deref().ok_or_else(|| {
        AnalyticsError::new("not_connected", "Connecte d’abord le compte YouTube de cette chaîne.")
    })?;
    let client = YouTubeReportingV1Client::new(token)?;
    let (mut job, mut job_created) = client.ensure_reach_job(store, channel_id)?;
    let reports = match client.list_reports(&job.job_id) {
        // Suivi supprimé côté Google, ou créé par un autre compte : on le recrée une seule fois.
        Err(error) if error.code == "google_not_found" => {
            store.forget_reporting_job(channel_id)?;
            (job, job_created) = client.ensure_reach_job(store, channel_id)?;
            client.list_reports(&job.job_id)?
        }
        listed => listed?,
    };
    let known = store.imported_report_ids(channel_id)?;
    let mut new_reports = 0;
    for report in reports.iter().filter(|report| !known.contains(&report.report_id)) {
        let rows = parse_reach_basic_csv(&client.download_report_csv(report)?)?;
        store.import_reach_report(channel_id, report, &rows)?;
        new_reports += 1;
    }
    let totals = store.merge_video_reach_metrics(&scope.account_id, channel_id, external_channel_id)?;
    store.mark_reach_synced(channel_id)?;
    Ok(ReachSyncReport {
        channel_id: channel_id.to_owned(),
        job_created,
        new_reports,
        days: totals.days,
        videos_updated: totals.videos_updated,
        videos_unknown: totals.videos_unknown,
    })
}

/// Une vidéo refusée n’arrête pas les autres. Un accès, un quota ou un réseau en panne, si.
fn tolerate<T>(result: AnalyticsResult<T>, warnings: &mut Vec<String>) -> AnalyticsResult<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if matches!(error.code, "google_http_error" | "google_not_found" | "invalid_json") => {
            if !warnings.contains(&error.message) {
                warnings.push(error.message);
            }
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// `video` (lien ou identifiant, durée en secondes) importe la courbe d’une vidéo ; sinon,
/// le fichier est un export « Contenu » ou « Vue d’ensemble ».
pub fn import_tiktok_csv(
    scope: &ChannelScope,
    path: &Path,
    video: Option<(&str, f64)>,
) -> AnalyticsResult<Value> {
    scope.ensure_unlocked()?;
    scope.require(AnalyticsPlatform::Tiktok)?;
    let csv = read_csv(path)?;
    let (account_id, channel_id) = (scope.account_id.as_str(), scope.channel.channel_id.as_str());
    if let Some((video, seconds)) = video {
        let duration_us = (seconds * 1_000_000.0).round() as i64;
        let curve = parse_tiktok_video_retention_csv(&csv, account_id, channel_id, video, duration_us)?;
        ChannelAnalyticsStore::open()?.upsert_video_snapshot(&curve)?;
        return Ok(json!({
            "level": "video",
            "channelId": channel_id,
            "externalVideoId": curve.external_video_id,
            "points": curve.retention_curve.len(),
            "hookHoldPct": curve.hook_hold_pct,
            "completionRatePct": curve.completion_rate_pct,
        }));
    }
    let import = parse_tiktok_overview_csv(&csv, account_id, channel_id)?;
    let store = ChannelAnalyticsStore::open()?;
    for video in &import.video_snapshots {
        store.upsert_video_snapshot(video)?;
    }
    store.upsert_channel_snapshot(&import.channel_snapshot)?;
    Ok(json!({
        "level": "overview",
        "channelId": channel_id,
        "videos": import.video_snapshots.len(),
        "skippedRows": import.skipped_rows,
        "periodDays": import.channel_snapshot.period_days,
        "views": import.channel_snapshot.views,
        "medianRecentViews": import.channel_snapshot.median_recent_views,
    }))
}

fn read_csv(path: &Path) -> AnalyticsResult<String> {
    let unreadable = |cause: String| AnalyticsError::new("tiktok_csv_unreadable", cause);
    let size = std::fs::metadata(path)
        .map_err(|error| unreadable(format!("Fichier CSV illisible ({}) : {error}", path.display())))?
        .len();
    if size > MAX_CSV_BYTES {
        return Err(unreadable("Ce fichier dépasse 10 Mo : ce n’est pas un export TikTok Studio.".to_owned()));
    }
    let bytes = std::fs::read(path)
        .map_err(|error| unreadable(format!("Fichier CSV illisible ({}) : {error}", path.display())))?;
    String::from_utf8(bytes).map_err(|_| {
        unreadable(
            "Ce fichier n’est pas un CSV en UTF-8. Choisis le format CSV dans TikTok Studio et importe-le sans le modifier dans Excel."
                .to_owned(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_refused_video_does_not_stop_the_sync_but_a_lost_access_does() {
        let mut warnings = Vec::new();
        for _ in 0..2 {
            let refused: AnalyticsResult<u8> = Err(AnalyticsError::new("google_http_error", "refus"));
            assert_eq!(tolerate(refused, &mut warnings), Ok(None));
        }
        assert_eq!(warnings, ["refus"]);
        for code in ["reauth_required", "google_quota_exceeded", "network_error"] {
            let lost: AnalyticsResult<u8> = Err(AnalyticsError::new(code, "arrêt"));
            assert_eq!(tolerate(lost, &mut warnings).unwrap_err().code, code);
        }
    }

    #[test]
    fn a_spreadsheet_renamed_csv_is_refused_with_a_way_out() {
        let path = std::env::temp_dir().join(format!("tc-analytics-{}.csv", uuid::Uuid::new_v4()));
        std::fs::write(&path, [0x50, 0x4b, 0x03, 0x04, 0xff, 0xfe]).unwrap();
        let error = read_csv(&path).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert_eq!(error.code, "tiktok_csv_unreadable");
        assert!(error.message.contains("format CSV"));
        assert_eq!(read_csv(&path).unwrap_err().code, "tiktok_csv_unreadable");
    }
}
