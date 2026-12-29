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
    #[serde(default)]
    pub is_faceless: bool,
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
    #[serde(default)]
    pub prefer_faceless: bool,
    pub ready: bool,
    pub warnings: Vec<String>,
    pub videos: Vec<NicheReferenceVideo>,
}

/// Source de vérité unique pour résoudre `prefer_faceless_references` d'une niche
/// depuis `NicheForgeStore` (UI bridge, CLI, Comparaison).
pub fn resolve_prefer_faceless_for_channel(channel_id: Option<&str>) -> bool {
    let normalized = channel_id.map(str::trim).filter(|id| !id.is_empty());
    crate::niche_forge::store::NicheForgeStore::open()
        .ok()
        .and_then(|nf| nf.style_get(normalized).ok().flatten())
        .map(|style| style.visual_grammar.design_tokens.prefer_faceless_references)
        .unwrap_or(false)
}

/// Variante sur connexion SQLite déjà ouverte (préserve l'isolation des bases de test
/// dans `active_planner/verifier.rs`).
pub fn resolve_prefer_faceless_in_connection(
    conn: &rusqlite::Connection,
    channel_id: &str,
) -> bool {
    let trimmed = channel_id.trim();
    if trimmed.is_empty() {
        return false;
    }
    let raw: Option<String> = conn
        .query_row(
            "SELECT visual_grammar_json FROM niche_style_profiles WHERE channel_id = ?1 LIMIT 1",
            rusqlite::params![trimmed],
            |row| row.get(0),
        )
        .ok();
    let Some(raw) = raw else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let tokens = value
        .get("designTokens")
        .or_else(|| value.get("design_tokens"));
    match tokens.and_then(|t| {
        t.get("preferFacelessReferences")
            .or_else(|| t.get("prefer_faceless_references"))
    }) {
        Some(flag) => flag.as_bool().unwrap_or(true),
        None => true,
    }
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
    prefer_faceless: bool,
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
    let faceless_bonus = if prefer_faceless && creator.is_some_and(|c| c.is_faceless) {
        35.0
    } else {
        0.0
    };

    ((performance_score + freshness_score + velocity_bonus.min(20.0) + faceless_bonus) * 100.0)
        .round()
        / 100.0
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
    let is_faceless = creator.is_some_and(|c| c.is_faceless);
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
        is_faceless,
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
    select_niche_reference_pack_with_options(
        store,
        channel_id,
        min_count,
        max_age_days,
        min_duration_sec,
        false,
    )
}

pub fn select_niche_reference_pack_with_options(
    store: &CreatorsRadarStore,
    channel_id: &str,
    min_count: usize,
    max_age_days: u32,
    min_duration_sec: u32,
    prefer_faceless: bool,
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

    let (mut pool, applied_window_days, window_relaxed) = if pass1.len() >= target_count {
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
            (eligible_all.clone(), 0, true)
        }
    };

    if prefer_faceless {
        let mut pool_ids: HashSet<String> = pool.iter().map(|(v, _)| v.video_id.clone()).collect();
        let faceless_creators_in_pool: HashSet<&str> = pool
            .iter()
            .filter_map(|(v, _)| v.creator_id.as_deref())
            .filter(|cid| creators_by_id.get(*cid).is_some_and(|c| c.is_faceless))
            .collect();
        if faceless_creators_in_pool.len() < target_count {
            for (v, age) in &eligible_all {
                let is_fl = v
                    .creator_id
                    .as_deref()
                    .and_then(|id| creators_by_id.get(id))
                    .is_some_and(|c| c.is_faceless);
                if is_fl && pool_ids.insert(v.video_id.clone()) {
                    pool.push((v.clone(), *age));
                }
            }
        }
    }

    let mut scored: Vec<(CreatorVideoRecord, u32, f64, String, bool)> = pool
        .into_iter()
        .map(|(v, age)| {
            let creator = v.creator_id.as_deref().and_then(|id| creators_by_id.get(id));
            let pcount = store
                .list_patterns(Some(&context.channel_id), &v.video_id)
                .map(|p| p.len())
                .unwrap_or(0);
            let s = score_video(&v, creator, pcount, age, applied_window_days, prefer_faceless);
            let tier = creator
                .map(|c| c.reference_tier.clone())
                .unwrap_or_else(|| "local_leaders".to_owned());
            let is_faceless = creator.is_some_and(|c| c.is_faceless);
            (v, age, s, tier, is_faceless)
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

    if prefer_faceless {
        for target_tier in ["local_leaders", "us_vanguard", "rising_challengers"] {
            if selected.len() >= target_count {
                break;
            }
            if let Some((v, age, s, _, _)) = scored.iter().find(|(v, _, _, tier, is_fl)| {
                *is_fl
                    && tier == target_tier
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
                    format!("Faceless · Pôle {target_tier} · score {s:.1}"),
                ));
            }
        }
        for (v, age, s, tier, is_fl) in &scored {
            if selected.len() >= target_count {
                break;
            }
            if !*is_fl || used_videos.contains(&v.video_id) {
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
                format!("Faceless · {tier} · score {s:.1}"),
            ));
        }
    }

    for target_tier in ["local_leaders", "us_vanguard", "rising_challengers"] {
        if selected.len() >= target_count {
            break;
        }
        if let Some((v, age, s, _, _)) = scored.iter().find(|(v, _, _, tier, _)| {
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

    for (v, age, s, tier, _) in &scored {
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

    for (v, age, s, tier, _) in &scored {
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
        prefer_faceless,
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

    #[test]
    fn reference_pack_prioritizes_faceless_creators_when_enabled() {
        let dir = std::env::temp_dir().join(format!(
            "track_content_ref_pack_faceless_{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let db = crate::storage::Database::open_at(&dir.join("app.db")).expect("open db");
        let store = CreatorsRadarStore::from_database(db).expect("open radar");
        let channel = store.active_context(None).expect("active context");
        let now = now_ms();

        let entries = [
            ("c_face_1", "FaceCam 1", "local_leaders", 0, 4.8, now - 5 * 86_400_000),
            ("c_face_2", "FaceCam 2", "us_vanguard", 0, 4.5, now - 6 * 86_400_000),
            ("c_face_3", "FaceCam 3", "rising_challengers", 0, 4.2, now - 7 * 86_400_000),
            ("c_fl_1", "ByteByteGo", "us_vanguard", 1, 1.2, now - 8 * 86_400_000),
            ("c_fl_2", "Fireship", "us_vanguard", 1, 1.4, now - 12 * 86_400_000),
            ("c_fl_3", "CodeHead", "rising_challengers", 1, 1.1, now - 100 * 86_400_000),
        ];
        {
            let conn = &store.database.connection;
            for (cid, title, tier, is_fl, outlier, pub_ms) in entries {
                conn.execute(
                    "INSERT INTO radar_creators (creator_id, account_id, channel_id, youtube_channel_id, handle, title, avatar_url, baseline_views, notes, reference_tier, market_lang, uploads_last_30d, uploads_last_90d, freshness_status, growth_velocity_score, is_faceless, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, '', 10000.0, '', ?7, 'en', 2, 6, 'fresh', 1.2, ?8, ?9, ?9)",
                    rusqlite::params![cid, channel.account_id, channel.channel_id, format!("yt_{cid}"), format!("@{cid}"), title, tier, is_fl, now],
                )
                .expect("insert creator");
                conn.execute(
                    "INSERT INTO radar_videos (video_id, account_id, channel_id, creator_id, youtube_video_id, creator_title, title, description, thumbnail_url, video_url, published_at_ms, duration_sec, is_short, view_count, like_count, comment_count, outlier_ratio, discovery_ratio, source_kind, status, watched, user_notes, sponsors_json, synced_at_ms, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', '', ?8, ?9, 420, 0, 80000, 1000, 100, ?10, 1.0, 'channel_sync', 'inbox', 0, '', '[]', ?11, ?11, ?11)",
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
                        outlier,
                        now
                    ],
                )
                .expect("insert video");
            }
        }

        let pack = select_niche_reference_pack_with_options(
            &store,
            &channel.channel_id,
            3,
            90,
            240,
            true,
        )
        .expect("select faceless pack");
        assert!(pack.ready);
        assert!(pack.prefer_faceless);
        assert_eq!(pack.videos.len(), 3);
        assert!(pack.videos.iter().all(|v| v.is_faceless));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_prefer_faceless_in_connection_reads_style_profile_or_defaults_false() {
        let conn = rusqlite::Connection::open_in_memory().expect("mem db");
        assert!(!resolve_prefer_faceless_in_connection(&conn, "ch_1"));
        conn.execute(
            "CREATE TABLE niche_style_profiles (channel_id TEXT PRIMARY KEY, visual_grammar_json TEXT NOT NULL)",
            [],
        )
        .expect("create table");
        conn.execute(
            "INSERT INTO niche_style_profiles(channel_id, visual_grammar_json) VALUES (?1, ?2)",
            rusqlite::params!["ch_fl", r#"{"designTokens":{"preferFacelessReferences":true}}"#],
        )
        .expect("insert faceless");
        conn.execute(
            "INSERT INTO niche_style_profiles(channel_id, visual_grammar_json) VALUES (?1, ?2)",
            rusqlite::params!["ch_face", r#"{"designTokens":{"preferFacelessReferences":false}}"#],
        )
        .expect("insert facecam");
        assert!(resolve_prefer_faceless_in_connection(&conn, "ch_fl"));
        assert!(!resolve_prefer_faceless_in_connection(&conn, "ch_face"));
        assert!(!resolve_prefer_faceless_in_connection(&conn, "ch_missing"));
    }
}
