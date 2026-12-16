use super::store::CreatorsRadarStore;
use super::{CreatorRecord, CreatorVideoRecord, RadarResult};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheReferenceVideo {
    pub video_id: String,
    pub youtube_video_id: String,
    pub video_url: String,
    pub embed_url: String,
    pub title: String,
    pub creator_id: Option<String>,
    pub creator_title: String,
    pub reference_tier: String,
    pub published_at_ms: i64,
    pub age_days: u32,
    pub duration_sec: u32,
    pub view_count: i64,
    pub outlier_ratio: f64,
    pub thumbnail_url: String,
    pub score: f64,
    pub selection_reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NicheReferencePack {
    pub channel_id: String,
    pub channel_name: String,
    pub target_count: usize,
    pub applied_window_days: u32,
    pub window_relaxed: bool,
    pub ready: bool,
    pub warnings: Vec<String>,
    pub videos: Vec<NicheReferenceVideo>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn age_days_from_ms(published_at_ms: i64, now: i64) -> u32 {
    if published_at_ms <= 0 || now <= published_at_ms {
        return 0;
    }
    ((now - published_at_ms) / 86_400_000).max(0) as u32
}

fn score_video(
    video: &CreatorVideoRecord,
    creator: Option<&CreatorRecord>,
    pattern_count: usize,
    age_days: u32,
    window_days: u32,
) -> f64 {
    let ratio = video.outlier_ratio.max(video.discovery_ratio).clamp(0.0, 5.0);
    let ratio_norm = ratio / 5.0;
    let views_norm = if video.view_count > 0 {
        ((video.view_count as f64).log10() / 7.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let performance_score = (ratio_norm * 0.75 + views_norm * 0.25) * 50.0;

    let max_days = f64::from(window_days.max(90));
    let freshness_ratio = (1.0 - (f64::from(age_days) / max_days) * 0.85).clamp(0.15, 1.0);
    let freshness_score = freshness_ratio * 30.0;

    let mut velocity_bonus = 0.0_f64;
    if let Some(c) = creator {
        if c.freshness_status == "fresh" {
            velocity_bonus += 8.0;
        }
        if c.growth_velocity_score >= 1.5 {
            velocity_bonus += 6.0;
        }
    }
    if pattern_count > 0 || video.status == "to_study" {
        velocity_bonus += 6.0;
    }

    ((performance_score + freshness_score + velocity_bonus.min(20.0)) * 100.0).round() / 100.0
}

fn to_reference_video(
    video: &CreatorVideoRecord,
    creator: Option<&CreatorRecord>,
    age_days: u32,
    score: f64,
    reason: String,
) -> NicheReferenceVideo {
    let tier = creator
        .map(|c| c.reference_tier.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "local_leaders".to_owned());
    let yt_id = video.youtube_video_id.trim().to_owned();
    let video_url = if video.video_url.trim().is_empty() {
        format!("https://www.youtube.com/watch?v={yt_id}")
    } else {
        video.video_url.clone()
    };
    let embed_url = format!(
        "https://www.youtube-nocookie.com/embed/{yt_id}?rel=0&modestbranding=1&enablejsapi=1"
    );
    NicheReferenceVideo {
        video_id: video.video_id.clone(),
        youtube_video_id: yt_id,
        video_url,
        embed_url,
        title: video.title.clone(),
        creator_id: video.creator_id.clone(),
        creator_title: video.creator_title.clone(),
        reference_tier: tier,
        published_at_ms: video.published_at_ms,
        age_days,
        duration_sec: video.duration_sec,
        view_count: video.view_count,
        outlier_ratio: video.outlier_ratio,
        thumbnail_url: video.thumbnail_url.clone(),
        score,
        selection_reason: reason,
    }
}

pub fn select_niche_reference_pack(
    store: &CreatorsRadarStore,
    channel_id: &str,
    min_count: usize,
    max_age_days: u32,
    min_duration_sec: u32,
) -> RadarResult<NicheReferencePack> {
    let target_count = min_count.clamp(1, 8);
    let context = store.active_context(Some(channel_id))?;
    let creators = store.list_creators(Some(&context.channel_id))?;
    let creators_by_id: HashMap<String, CreatorRecord> = creators
        .into_iter()
        .map(|c| (c.creator_id.clone(), c))
        .collect();

    let mut all_videos: Vec<CreatorVideoRecord> = Vec::new();
    let mut seen_video_ids: HashSet<String> = HashSet::new();
    for tab in ["followed", "to_study", "discovery"] {
        if let Ok(list) = store.list_videos(
            Some(&context.channel_id),
            tab,
            None,
            false,
            500,
            None,
            None,
        ) {
            for v in list {
                if seen_video_ids.insert(v.video_id.clone()) {
                    all_videos.push(v);
                }
            }
        }
    }

    let now = now_ms();
    let eligible_all: Vec<(CreatorVideoRecord, u32)> = all_videos
        .into_iter()
        .filter(|v| {
            v.status != "dismissed"
                && !v.is_short
                && (v.duration_sec == 0 || v.duration_sec >= min_duration_sec)
                && !v.youtube_video_id.trim().is_empty()
        })
        .map(|v| {
            let age = age_days_from_ms(v.published_at_ms, now);
            (v, age)
        })
        .collect();

    let mut warnings = Vec::new();
    let pass1: Vec<(CreatorVideoRecord, u32)> = eligible_all
        .iter()
        .filter(|(_, age)| *age <= max_age_days)
        .cloned()
        .collect();

    let (pool, applied_window_days, window_relaxed) = if pass1.len() >= target_count {
        (pass1, max_age_days, false)
    } else {
        let pass2: Vec<(CreatorVideoRecord, u32)> = eligible_all
            .iter()
            .filter(|(_, age)| *age <= 180)
            .cloned()
            .collect();
        if pass2.len() >= target_count {
            warnings.push(format!(
                "Fenêtre élargie de {max_age_days} j à 180 j pour atteindre {target_count} références."
            ));
            (pass2, 180, true)
        } else {
            warnings.push(
                "Fenêtre élargie à tout l'historique non-Short disponible (moins de 3 vidéos récentes <= 180 j)."
                    .to_owned(),
            );
            (eligible_all, 0, true)
        }
    };

    let mut scored: Vec<(CreatorVideoRecord, u32, f64, String)> = pool
        .into_iter()
        .map(|(v, age)| {
            let creator = v.creator_id.as_deref().and_then(|id| creators_by_id.get(id));
            let pcount = store
                .list_patterns(Some(&context.channel_id), &v.video_id)
                .map(|p| p.len())
                .unwrap_or(0);
            let s = score_video(&v, creator, pcount, age, applied_window_days);
            let tier = creator
                .map(|c| c.reference_tier.clone())
                .unwrap_or_else(|| "local_leaders".to_owned());
            (v, age, s, tier)
        })
        .collect();

    scored.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.0.published_at_ms.cmp(&a.0.published_at_ms))
            .then_with(|| a.0.video_id.cmp(&b.0.video_id))
    });

    let mut selected: Vec<NicheReferenceVideo> = Vec::new();
    let mut used_videos: HashSet<String> = HashSet::new();
    let mut used_creators: HashSet<String> = HashSet::new();

    // Tri-tier diversity pass: 1 from local_leaders, 1 from us_vanguard, 1 from rising_challengers
    for target_tier in ["local_leaders", "us_vanguard", "rising_challengers"] {
        if selected.len() >= target_count {
            break;
        }
        if let Some((v, age, s, _)) = scored.iter().find(|(v, _, _, tier)| {
            tier == target_tier
                && !used_videos.contains(&v.video_id)
                && v.creator_id
                    .as_deref()
                    .is_none_or(|cid| !used_creators.contains(cid))
        }) {
            used_videos.insert(v.video_id.clone());
            if let Some(cid) = v.creator_id.as_deref() {
                used_creators.insert(cid.to_owned());
            }
            let creator = v.creator_id.as_deref().and_then(|id| creators_by_id.get(id));
            selected.push(to_reference_video(
                v,
                creator,
                *age,
                *s,
                format!("Pôle {target_tier} · score {s:.1}"),
            ));
        }
    }

    // Fill remaining up to target_count with distinct creators first
    for (v, age, s, tier) in &scored {
        if selected.len() >= target_count {
            break;
        }
        if used_videos.contains(&v.video_id) {
            continue;
        }
        if v.creator_id
            .as_deref()
            .is_some_and(|cid| used_creators.contains(cid))
        {
            continue;
        }
        used_videos.insert(v.video_id.clone());
        if let Some(cid) = v.creator_id.as_deref() {
            used_creators.insert(cid.to_owned());
        }
        let creator = v.creator_id.as_deref().and_then(|id| creators_by_id.get(id));
        selected.push(to_reference_video(
            v,
            creator,
            *age,
            *s,
            format!("Complément {tier} · score {s:.1}"),
        ));
    }

    // Final fallback if fewer than target_count distinct creators exist
    for (v, age, s, tier) in &scored {
        if selected.len() >= target_count {
            break;
        }
        if used_videos.contains(&v.video_id) {
            continue;
        }
        used_videos.insert(v.video_id.clone());
        let creator = v.creator_id.as_deref().and_then(|id| creators_by_id.get(id));
        selected.push(to_reference_video(
            v,
            creator,
            *age,
            *s,
            format!("Repli {tier} · score {s:.1}"),
        ));
    }

    let ready = selected.len() >= target_count;
    Ok(NicheReferencePack {
        channel_id: context.channel_id,
        channel_name: context.channel_name,
        target_count,
        applied_window_days,
        window_relaxed,
        ready,
        warnings,
        videos: selected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_pack_selects_top3_recent_across_tri_tiers_and_relaxes_window_when_needed() {
        let dir = std::env::temp_dir().join(format!(
            "track_content_ref_pack_isolated_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db_path = dir.join("app.db");
        let db = crate::storage::Database::open_at(&db_path).expect("open db");
        let store = CreatorsRadarStore::from_database(db).expect("open radar");
        let channel = store.active_context(None).expect("active context");
        let now = now_ms();

        let tiers = [
            ("c_fr", "FR Leader", "local_leaders", now - 10 * 86_400_000, 0),
            ("c_us", "US Vanguard", "us_vanguard", now - 20 * 86_400_000, 600),
            ("c_rise", "Rising Challenger", "rising_challengers", now - 120 * 86_400_000, 600),
            ("c_short", "Short Creator", "local_leaders", now - 2 * 86_400_000, 45),
        ];
        {
            let conn = &store.database.connection;
            for (cid, title, tier, pub_ms, dur) in tiers {
                let is_short = if dur > 0 && dur < 60 { 1 } else { 0 };
                conn.execute(
                    "INSERT INTO radar_creators (creator_id, account_id, channel_id, youtube_channel_id, handle, title, avatar_url, baseline_views, notes, reference_tier, market_lang, uploads_last_30d, uploads_last_90d, freshness_status, growth_velocity_score, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, '', 10000.0, '', ?7, 'fr', 2, 6, 'fresh', 2.0, ?8, ?8)",
                    rusqlite::params![cid, channel.account_id, channel.channel_id, format!("yt_{cid}"), format!("@{cid}"), title, tier, now],
                )
                .expect("insert creator");
                conn.execute(
                    "INSERT INTO radar_videos (video_id, account_id, channel_id, creator_id, youtube_video_id, creator_title, title, description, thumbnail_url, video_url, published_at_ms, duration_sec, is_short, view_count, like_count, comment_count, outlier_ratio, discovery_ratio, source_kind, status, watched, user_notes, sponsors_json, synced_at_ms, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', '', ?8, ?9, ?10, ?11, 50000, 1000, 100, 3.2, 1.0, 'channel_sync', 'to_study', 0, '', '[]', ?12, ?12, ?12)",
                    rusqlite::params![
                        format!("v_{cid}"),
                        channel.account_id,
                        channel.channel_id,
                        cid,
                        format!("ytv_{cid}"),
                        title,
                        format!("Video {title}"),
                        format!("https://www.youtube.com/watch?v=ytv_{cid}"),
                        pub_ms,
                        dur,
                        is_short,
                        now
                    ],
                )
                .expect("insert video");
            }
        }

        let pack = select_niche_reference_pack(&store, &channel.channel_id, 3, 90, 240)
            .expect("select pack");
        assert!(pack.ready);
        assert!(pack.window_relaxed);
        assert_eq!(pack.applied_window_days, 180);
        assert_eq!(pack.videos.len(), 3);
        let tiers_selected: HashSet<&str> = pack
            .videos
            .iter()
            .map(|v| v.reference_tier.as_str())
            .collect();
        assert_eq!(tiers_selected.len(), 3);
        assert!(pack.videos.iter().any(|v| v.duration_sec == 0));
        assert!(pack.videos.iter().all(|v| v.youtube_video_id != "ytv_c_short"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
