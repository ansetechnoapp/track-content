//! Importeur natif Rust CSV TikTok Studio à 2 niveaux (Lot C3, zéro polling bot).
//!
//! - **Niveau 1 (`parse_tiktok_overview_csv`)** : l’export « Contenu » (une ligne par vidéo)
//!   ou l’export « Vue d’ensemble » (une ligne par jour).
//! - **Niveau 2 (`parse_tiktok_video_retention_csv`)** : la courbe de rétention d’une vidéo.
//!
//! TikTok ne publie pas la liste de ses en-têtes : plusieurs libellés FR/EN sont acceptés, et
//! une colonne absente reste inconnue au lieu de valoir zéro.

use super::{
    AnalyticsError, AnalyticsPlatform, AnalyticsResult, ChannelAnalyticsSnapshot, RetentionPoint,
    VideoAnalyticsSnapshot, csv_table::CsvTable, now_ms, youtube_api::compute_hook_hold_at_seconds,
};
use serde_json::json;
use std::collections::HashSet;

const DAY_MS: i64 = 86_400_000;
const OVERVIEW_PERIOD_DAYS: i64 = 28;
/// La médiane porte sur les vidéos récentes, pas sur tout l’historique.
const MEDIAN_WINDOW: usize = 20;
const MAX_TITLE_CHARS: usize = 200;

const LINK: &[&str] = &[
    "video link", "lien de la video", "lien video", "video id", "id de la video", "id video",
    "post id", "post link", "lien", "url",
];
const TITLE: &[&str] = &["video title", "titre de la video", "post title", "titre", "title", "description", "caption"];
const VIEWS: &[&str] = &["total views", "total des vues", "video views", "vues video", "vues de la video", "vues", "views"];
const SHARES: &[&str] = &["total shares", "total des partages", "shares", "partages"];
const SAVES: &[&str] = &["total saves", "saves", "enregistrements", "favorites", "favoris", "bookmarks"];
const AVERAGE_WATCH: &[&str] = &["average watch time", "temps de visionnage moyen", "duree moyenne de visionnage"];
const COMPLETION: &[&str] = &[
    "watched full video", "completion rate", "taux de completion", "video regardee en entier",
    "ont regarde la video en entier",
];
const NEW_FOLLOWERS: &[&str] = &["new followers", "nouveaux abonnes", "nouveaux followers", "net followers"];
const SEARCH: &[&str] = &["search traffic", "trafic de recherche", "recherche", "search"];
const POSTED: &[&str] = &["post time", "date de publication", "posted on", "publie le"];
const DAY: &[&str] = &["date", "day", "jour"];

#[derive(Clone, Debug, PartialEq)]
pub struct TikTokOverviewImport {
    pub channel_snapshot: ChannelAnalyticsSnapshot,
    pub video_snapshots: Vec<VideoAnalyticsSnapshot>,
    /// Lignes laissées de côté : vidéo sans lien, doublon ou date illisible.
    pub skipped_rows: usize,
}

pub fn parse_tiktok_overview_csv(
    csv_text: &str,
    account_id: &str,
    channel_id: &str,
) -> AnalyticsResult<TikTokOverviewImport> {
    let table = CsvTable::parse(csv_text);
    if table.is_empty() {
        return Err(AnalyticsError::new(
            "empty_tiktok_csv",
            "Le fichier CSV TikTok Studio ne contient aucune ligne de données.",
        ));
    }
    let views = table
        .column(VIEWS)
        .ok_or_else(|| unexpected(&table, "aucune colonne de vues"))?;
    let has_videos = table.column(LINK).is_some() || table.column(TITLE).is_some();
    let mut import = if has_videos {
        video_export(&table, views, account_id, channel_id)?
    } else {
        daily_export(&table, views)?
    };
    import.channel_snapshot.snapshot_id = format!("tiktok_csv:{channel_id}:{}", import.channel_snapshot.snapshot_id);
    import.channel_snapshot.account_id = account_id.to_owned();
    import.channel_snapshot.channel_id = channel_id.to_owned();
    Ok(import)
}

/// Export « Contenu » : les vues sont des totaux depuis la publication, pas une période.
fn video_export(
    table: &CsvTable,
    views: usize,
    account_id: &str,
    channel_id: &str,
) -> AnalyticsResult<TikTokOverviewImport> {
    let now = now_ms();
    let links = table.texts(table.column(LINK));
    let titles = table.texts(table.column(TITLE));
    let views = table.counts(Some(views));
    let shares = table.counts(table.column(SHARES));
    let saves = table.counts(table.column(SAVES));
    let watch = table.seconds(table.column(AVERAGE_WATCH));
    let completion = table.percents(table.column(COMPLETION));
    let followers = table.counts(table.column(NEW_FOLLOWERS));
    let search = table.percents(table.column(SEARCH));
    let posted = table.days(table.column(POSTED), now);

    let mut seen = HashSet::new();
    let mut videos = Vec::new();
    for row in 0..table.len() {
        let Some(id) = extract_tiktok_video_id(links[row]).filter(|id| seen.insert(id.clone())) else {
            continue;
        };
        let per_1k = |count: Option<f64>| {
            let views = views[row].filter(|views| *views > 0.0)?;
            Some((count? / views * 10_000.0).round() / 10.0)
        };
        videos.push(VideoAnalyticsSnapshot {
            published_at_ms: posted[row].or_else(|| created_at_ms(&id, now)),
            title: titles[row].chars().take(MAX_TITLE_CHARS).collect(),
            views: views[row].map(whole),
            avg_view_duration_sec: watch[row],
            completion_rate_pct: completion[row],
            subscribers_gained: followers[row].map(|count| count.round() as i64),
            saves_per_1k: per_1k(saves[row]),
            shares_per_1k: per_1k(shares[row]),
            search_traffic_pct: search[row],
            ..blank_video(account_id, channel_id, id, "tiktok_studio_csv_overview", now)
        });
    }
    if videos.is_empty() {
        return Err(unexpected(table, "aucune ligne ne donne le lien de sa vidéo"));
    }
    Ok(TikTokOverviewImport {
        skipped_rows: table.len() - videos.len(),
        channel_snapshot: channel_totals(&videos, now),
        video_snapshots: videos,
    })
}

/// Export « Vue d’ensemble » : une ligne par jour, additionnée sur les 28 derniers jours du fichier.
fn daily_export(table: &CsvTable, views: usize) -> AnalyticsResult<TikTokOverviewImport> {
    let day = table
        .column(DAY)
        .ok_or_else(|| unexpected(table, "ni lien de vidéo, ni date"))?;
    let views = table.counts(Some(views));
    let followers = table.counts(table.column(NEW_FOLLOWERS));
    let days = table.days(Some(day), now_ms());
    let mut rows: Vec<(i64, f64, Option<f64>)> = (0..table.len())
        .filter_map(|row| Some((days[row]?, views[row]?, followers[row])))
        .collect();
    let skipped_rows = table.len() - rows.len();
    let Some(last) = rows.iter().map(|row| row.0).max() else {
        return Err(unexpected(table, "aucune date lisible"));
    };
    rows.retain(|row| row.0 > last - OVERVIEW_PERIOD_DAYS * DAY_MS);
    let first = rows.iter().map(|row| row.0).min().unwrap_or(last);
    Ok(TikTokOverviewImport {
        channel_snapshot: ChannelAnalyticsSnapshot {
            period_days: u32::try_from((last - first) / DAY_MS + 1).ok(),
            views: whole(rows.iter().map(|row| row.1).sum()),
            subscribers_gained: total(rows.iter().map(|row| row.2)).map(|count| count.round() as i64),
            ..blank_channel("daily", now_ms())
        },
        video_snapshots: Vec::new(),
        skipped_rows,
    })
}

fn channel_totals(videos: &[VideoAnalyticsSnapshot], now: i64) -> ChannelAnalyticsSnapshot {
    // Moyenne pondérée par les vues, sur les seules vidéos qui donnent le chiffre.
    let weighted = |read: fn(&VideoAnalyticsSnapshot) -> Option<f64>| {
        let (sum, weight) = videos
            .iter()
            .filter_map(|video| Some((read(video)?, video.views? as f64)))
            .fold((0.0, 0.0), |(sum, weight), (value, views)| (sum + value * views, weight + views));
        (weight > 0.0).then_some((sum, weight))
    };
    let average = |read: fn(&VideoAnalyticsSnapshot) -> Option<f64>| weighted(read).map(|(sum, weight)| (sum / weight * 10.0).round() / 10.0);
    let views = videos.iter().filter_map(|video| video.views).sum::<u64>();
    let watched = weighted(|video| video.avg_view_duration_sec)
        // Un temps total partiel serait lu comme le temps total de la chaîne.
        .filter(|(_, weight)| *weight as u64 == views)
        .map(|(seconds, _)| (seconds / 6.0).round() / 10.0);
    ChannelAnalyticsSnapshot {
        views,
        watch_minutes: watched,
        avg_view_duration_sec: average(|video| video.avg_view_duration_sec),
        completion_rate_pct: average(|video| video.completion_rate_pct),
        subscribers_gained: total(videos.iter().map(|video| video.subscribers_gained.map(|count| count as f64)))
            .map(|count| count.round() as i64),
        median_recent_views: median_recent_views(videos),
        extra_json: json!({ "importedVideos": videos.len() }),
        ..blank_channel("content", now)
    }
}

/// Niveau 2 : lit la courbe de rétention d’une vidéo TikTok et calcule le maintien à 3 secondes.
pub fn parse_tiktok_video_retention_csv(
    csv_text: &str,
    account_id: &str,
    channel_id: &str,
    external_video_id: &str,
    published_duration_us: i64,
) -> AnalyticsResult<VideoAnalyticsSnapshot> {
    let video_id = extract_tiktok_video_id(external_video_id).ok_or_else(|| {
        AnalyticsError::new(
            "invalid_external_video_id",
            format!("« {external_video_id} » n’est ni un lien ni un identifiant de vidéo TikTok."),
        )
    })?;
    if published_duration_us <= 0 {
        return Err(AnalyticsError::new("invalid_duration", "Indique la durée de la vidéo en secondes."));
    }
    let table = CsvTable::parse(csv_text);
    let time = table.column(&["second", "seconds", "seconde", "secondes", "time", "temps", "video time", "position", "ratio"]);
    let audience = table.column(&[
        "retention", "retention rate", "taux de retention", "viewers remaining", "spectateurs restants",
        "percentage", "pourcentage",
    ]);
    if time.is_none() || audience.is_none() {
        return Err(AnalyticsError::new(
            "invalid_tiktok_retention_csv",
            format!("Il faut une colonne de temps et une colonne de rétention. Colonnes reçues : {}.", table.header_line()),
        ));
    }
    let duration_sec = published_duration_us as f64 / 1_000_000.0;
    let in_percent = table.texts(time).iter().any(|cell| cell.contains('%'));
    let positions = if in_percent { table.percents(time) } else { table.seconds(time) };
    let end = positions.iter().flatten().copied().fold(0.0, f64::max);
    let scale = match (in_percent, end) {
        (true, _) => 100.0,
        (false, end) if end <= 1.0 && table.len() > 2 => 1.0,
        // Une durée trop courte écraserait la fin de la courbe sur le dernier point.
        (false, end) if end > duration_sec + 1.0 => {
            return Err(AnalyticsError::new(
                "tiktok_duration_mismatch",
                format!("La courbe va jusqu’à {end:.0} s, mais la durée indiquée est de {duration_sec:.0} s."),
            ));
        }
        _ => duration_sec,
    };
    let mut curve: Vec<RetentionPoint> = positions
        .into_iter()
        .zip(table.percents(audience))
        .filter_map(|(position, watch_pct)| {
            Some(RetentionPoint {
                ratio: (position? / scale).clamp(0.0, 1.0),
                watch_pct: (watch_pct? * 10.0).round() / 10.0,
                relative_performance: None,
            })
        })
        .collect();
    if curve.len() < 2 {
        return Err(AnalyticsError::new(
            "empty_tiktok_retention_csv",
            "Le CSV de rétention TikTok ne contient pas deux points lisibles.",
        ));
    }
    curve.sort_by(|a, b| a.ratio.total_cmp(&b.ratio));
    let hook_sec = AnalyticsPlatform::Tiktok.hook_seconds(Some(published_duration_us));
    Ok(VideoAnalyticsSnapshot {
        published_duration_us: Some(published_duration_us),
        hook_hold_pct: compute_hook_hold_at_seconds(&curve, Some(published_duration_us), hook_sec),
        // Une courbe coupée avant la fin ne dit pas combien de personnes ont tout regardé.
        completion_rate_pct: curve.last().filter(|point| point.ratio >= 0.95).map(|point| point.watch_pct),
        retention_curve: curve,
        ..blank_video(account_id, channel_id, video_id, "tiktok_studio_csv_video", now_ms())
    })
}

pub fn extract_tiktok_video_id(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let digits: String = match raw.split_once("/video/") {
        Some((_, rest)) => rest.chars().take_while(char::is_ascii_digit).collect(),
        None if raw.chars().all(|ch| ch.is_ascii_digit()) => raw.to_owned(),
        None => return None,
    };
    (8..=20).contains(&digits.len()).then_some(digits)
}

/// Les 32 bits de poids fort d’un identifiant TikTok sont sa date de création. Ce format n’est
/// pas documenté : une date invraisemblable est ignorée.
fn created_at_ms(video_id: &str, now: i64) -> Option<i64> {
    const FIRST_VIDEOS_MS: i64 = 1_451_606_400_000; // 2016
    let created = i64::try_from(video_id.parse::<u64>().ok()? >> 32).ok()? * 1_000;
    (FIRST_VIDEOS_MS..=now + DAY_MS).contains(&created).then_some(created)
}

fn median_recent_views(videos: &[VideoAnalyticsSnapshot]) -> Option<u64> {
    let mut recent: Vec<(i64, u64)> = videos
        .iter()
        .filter_map(|video| Some((video.published_at_ms.unwrap_or(0), video.views?)))
        .collect();
    recent.sort_by_key(|(published, _)| std::cmp::Reverse(*published));
    let mut views: Vec<u64> = recent.into_iter().take(MEDIAN_WINDOW).map(|(_, views)| views).collect();
    views.sort_unstable();
    let middle = views.len() / 2;
    if views.len() % 2 == 1 {
        views.get(middle).copied()
    } else {
        Some((views.get(middle.checked_sub(1)?)? + views.get(middle)?) / 2)
    }
}

/// `None` si aucune ligne ne donne le chiffre.
fn total(values: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    values.flatten().fold(None, |sum, value| Some(sum.unwrap_or(0.0) + value))
}

fn whole(value: f64) -> u64 {
    value.max(0.0).round() as u64
}

fn unexpected(table: &CsvTable, cause: &str) -> AnalyticsError {
    AnalyticsError::new(
        "invalid_tiktok_csv",
        format!(
            "Export TikTok Studio non reconnu : {cause}. Exporte « Contenu » ou « Vue d’ensemble » en CSV. Colonnes reçues : {}.",
            table.header_line()
        ),
    )
}

fn blank_channel(export: &str, now: i64) -> ChannelAnalyticsSnapshot {
    ChannelAnalyticsSnapshot {
        snapshot_id: export.to_owned(),
        account_id: String::new(),
        channel_id: String::new(),
        platform: AnalyticsPlatform::Tiktok,
        source_kind: "tiktok_studio_csv_overview".to_owned(),
        period_days: None,
        views: 0,
        watch_minutes: None,
        avg_view_duration_sec: None,
        avg_view_percentage: None,
        completion_rate_pct: None,
        impressions: None,
        ctr_pct: None,
        subscribers_gained: None,
        subscribers_lost: None,
        median_recent_views: None,
        captured_at_ms: now,
        extra_json: json!({}),
    }
}

fn blank_video(
    account_id: &str,
    channel_id: &str,
    external_video_id: String,
    source_kind: &str,
    now: i64,
) -> VideoAnalyticsSnapshot {
    VideoAnalyticsSnapshot {
        source_kind: source_kind.to_owned(),
        captured_at_ms: now,
        ..VideoAnalyticsSnapshot::unknown(
            account_id,
            channel_id,
            AnalyticsPlatform::Tiktok,
            external_video_id,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: &str = "7345678901234567890";

    fn overview(csv: &str) -> AnalyticsResult<TikTokOverviewImport> {
        parse_tiktok_overview_csv(csv, "acc", "ch")
    }

    #[test]
    fn a_daily_export_fills_the_channel_and_invents_no_video() {
        let days: String = (1..=30)
            .map(|day| format!("2026-11-{day:02},{},7,1,0,0\n", day * 10))
            .collect();
        let import = overview(&format!("Date,Video Views,Profile Views,Likes,Comments,Shares\n{days}")).unwrap();
        assert!(import.video_snapshots.is_empty());
        let channel = import.channel_snapshot;
        assert_eq!(channel.period_days, Some(28));
        assert_eq!(channel.views, (3..=30).map(|day| day * 10).sum::<u64>());
        assert_eq!((channel.subscribers_gained, channel.avg_view_duration_sec), (None, None));
        assert_eq!(channel.account_id, "acc");
    }

    #[test]
    fn a_missing_column_stays_unknown_and_rows_without_a_link_are_counted() {
        let import = overview(&format!(
            "Video title,Video link,Post time,Total likes,Total views\n\
             \"Titre, avec\nretour\",https://www.tiktok.com/@a/video/{VIDEO},2026-12-05,3,\"1,234\"\n\
             Sans lien,,2026-12-06,3,9\n\
             Doublon,https://www.tiktok.com/@a/video/{VIDEO},2026-12-05,3,1234\n"
        ))
        .unwrap();
        assert_eq!((import.video_snapshots.len(), import.skipped_rows), (1, 2));
        let video = &import.video_snapshots[0];
        assert_eq!(video.title, "Titre, avec\nretour");
        assert_eq!(video.views, Some(1_234));
        assert_eq!(video.published_at_ms, Some(1_796_428_800_000));
        assert_eq!((video.saves_per_1k, video.subscribers_gained, video.avg_view_percentage), (None, None, None));
        assert_eq!(import.channel_snapshot.period_days, None);
        assert_eq!(import.channel_snapshot.watch_minutes, None);
    }

    #[test]
    fn the_id_dates_a_video_when_the_export_does_not() {
        let import = overview(&format!("Lien;Vues\n{VIDEO};10\n12345678;5\n")).unwrap();
        // 7345678901234567890 >> 32 = 1 710 299 146 s, soit mars 2024.
        assert_eq!(import.video_snapshots[0].published_at_ms, Some((7_345_678_901_234_567_890_i64 >> 32) * 1_000));
        assert_eq!(import.video_snapshots[1].published_at_ms, None);
    }

    #[test]
    fn channel_averages_follow_the_views_and_the_median_the_latest_videos() {
        let recent: String = (0..20)
            .map(|index| format!("{};100;10;50\n", 7_500_000_000_000_000_000_u64 + (index << 32)))
            .collect();
        let import = overview(&format!(
            "Lien;Vues;Temps de visionnage moyen;Taux de complétion\n7000000000000000000;8000;20;10\n{recent}"
        ))
        .unwrap();
        let channel = import.channel_snapshot;
        assert_eq!(channel.median_recent_views, Some(100));
        assert_eq!(channel.avg_view_duration_sec, Some(18.0));
        assert_eq!(channel.completion_rate_pct, Some(18.0));
        assert_eq!(channel.watch_minutes, Some(3_000.0));
    }

    #[test]
    fn an_unknown_export_names_what_is_missing() {
        assert_eq!(overview("Date,Vues\n").unwrap_err().code, "empty_tiktok_csv");
        for csv in ["Date,Followers\n2026-12-05,12\n", "Titre,Vues\nSans lien,9\n", "Date,Vues\nhier,9\n", "Vues\n9\n"] {
            assert_eq!(overview(csv).unwrap_err().code, "invalid_tiktok_csv", "{csv}");
        }
    }

    #[test]
    fn a_retention_curve_is_refused_when_the_duration_cannot_be_right() {
        let curve = |csv: &str, seconds: i64| {
            parse_tiktok_video_retention_csv(csv, "acc", "ch", VIDEO, seconds * 1_000_000)
        };
        let csv = "Seconde;Spectateurs restants\n0;100%\n3;71,5%\n30;38,0%\n";
        assert_eq!(curve(csv, 12).unwrap_err().code, "tiktok_duration_mismatch");
        assert_eq!(curve(csv, 0).unwrap_err().code, "invalid_duration");
        // La courbe s’arrête à la moitié : le maintien à 3 s est connu, pas le taux de fin.
        let half = curve(csv, 60).unwrap();
        assert_eq!((half.hook_hold_pct, half.completion_rate_pct), (Some(71.5), None));
        let ratios = curve("Position,Retention\n0,1\n0.5,0.6\n1,0.4\n", 30).unwrap();
        assert_eq!(ratios.retention_curve[1].watch_pct, 60.0);
        assert_eq!(ratios.completion_rate_pct, Some(40.0));
        assert_eq!(
            parse_tiktok_video_retention_csv(csv, "acc", "ch", "pas-un-lien", 30_000_000).unwrap_err().code,
            "invalid_external_video_id"
        );
    }
}
