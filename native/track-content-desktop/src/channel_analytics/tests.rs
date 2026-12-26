use super::*;
use crate::channel_analytics::probes::{
    BrowserActivity, ProbePreconditions, ProbeRecipeId, build_probe_plan, prepare,
};
use crate::channel_analytics::store::{
    ChannelAnalyticsStore, PULSE_MAX_BYTES, ProbeRunRecord, ReachTotals, ReportingJobRecord,
};
use crate::channel_analytics::tiktok_csv::{
    parse_tiktok_overview_csv, parse_tiktok_video_retention_csv,
};
use crate::channel_analytics::youtube_api::{
    compute_hook_hold_at_seconds, parse_channel_summary_report, parse_traffic_sources_report,
    parse_video_retention_curve, parse_video_totals_report,
};
use crate::channel_analytics::youtube_oauth::{ChannelOAuthState, parse_mine_channel_identity};
use crate::channel_analytics::youtube_reporting::{ReportFile, parse_reach_basic_csv};
use serde_json::json;

const ACCOUNT: &str = "acc_default";
const SESSION: &str = "11111111-1111-1111-1111-111111111111";

fn temp_store() -> (std::path::PathBuf, ChannelAnalyticsStore) {
    let dir = std::env::temp_dir().join(format!("tc-analytics-test-{}", uuid::Uuid::new_v4()));
    let store = ChannelAnalyticsStore::open_at(&dir).expect("open temp analytics store");
    (dir, store)
}

fn channel(id: &str, platform: &str, name: &str) -> ChannelRecord {
    serde_json::from_value(json!({
        "channelId": id, "accountId": ACCOUNT, "slug": id, "name": name,
        "nicheTopic": "", "language": "fr", "targetFormat": "16:9", "description": "",
        "accentColor": "#ffffff", "dna": {}, "isDefault": false, "archived": false,
        "projectCount": 0, "platform": platform, "cefSessionId": SESSION,
        "externalChannelId": "UC1234567890123456789012",
    }))
    .unwrap()
}

fn channel_snapshot(id: &str, period_days: Option<u32>) -> ChannelAnalyticsSnapshot {
    ChannelAnalyticsSnapshot {
        snapshot_id: format!("test:{id}:{period_days:?}"),
        account_id: ACCOUNT.into(),
        channel_id: id.into(),
        platform: AnalyticsPlatform::Youtube,
        source_kind: "youtube_analytics_v2".into(),
        period_days,
        views: 42_500,
        watch_minutes: Some(120_000.0),
        avg_view_duration_sec: Some(318.0),
        avg_view_percentage: Some(53.2),
        completion_rate_pct: None,
        impressions: Some(320_000),
        ctr_pct: Some(6.4),
        subscribers_gained: Some(410),
        subscribers_lost: Some(18),
        median_recent_views: None,
        captured_at_ms: now_ms(),
        extra_json: json!({}),
    }
}

fn video(id: &str) -> VideoAnalyticsSnapshot {
    VideoAnalyticsSnapshot::unknown(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube, id.into())
}

fn point(ratio: f64, watch_pct: f64) -> RetentionPoint {
    RetentionPoint { ratio, watch_pct, relative_performance: None }
}

#[test]
fn compact_pulse_stays_under_1400_bytes_and_preserves_reauth_alert() {
    let (dir, store) = temp_store();
    store.upsert_channel_snapshot(&channel_snapshot("ch_1", Some(28))).unwrap();
    store.set_auth_state(ACCOUNT, "ch_1", ChannelOAuthState::ReauthRequired).unwrap();

    let records: Vec<ChannelRecord> = (0..12)
        .map(|index| channel(&format!("ch_{index}"), "youtube", "Investigation Tech et enquêtes longues"))
        .collect();
    let pulse = store
        .build_compact_pulse(ACCOUNT, Some("ch_1"), &records.iter().collect::<Vec<_>>())
        .unwrap();

    let encoded = serde_json::to_string(&pulse).unwrap();
    assert!(encoded.len() < PULSE_MAX_BYTES, "pulse too large: {} B", encoded.len());
    // La chaîne active passe devant, et les chaînes retirées sont annoncées.
    assert_eq!(pulse.channels[0].id, "ch_1");
    assert_eq!(pulse.channels[0].auth_state, "reauth_required");
    assert!(pulse.channels[0].alerts.contains(&"reauth_required".to_owned()));
    assert_eq!(pulse.channels[0].views_28d, Some(42_500));
    assert!(pulse.omitted_channels > 0);
    assert_eq!(pulse.channels.len() + pulse.omitted_channels, records.len());

    let schema: Value = serde_json::from_str(include_str!(
        "../../schemas/analytics-pulse-response.v1.schema.json"
    ))
    .unwrap();
    let allowed = |value: &Value, schema: &Value| {
        value.as_object().unwrap().keys().all(|key| schema["properties"].get(key).is_some())
    };
    let value = serde_json::to_value(&pulse).unwrap();
    assert!(allowed(&value, &schema));
    assert!(allowed(&value["channels"][0], &schema["properties"]["channels"]["items"]));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_tiktok_lifetime_total_is_never_shown_as_28_days() {
    let (dir, store) = temp_store();
    let mut content = channel_snapshot("ch_tt", None);
    content.platform = AnalyticsPlatform::Tiktok;
    content.median_recent_views = Some(900);
    store.upsert_channel_snapshot(&content).unwrap();
    let record = channel("ch_tt", "tiktok", "TikTok");
    let pulse = |store: &ChannelAnalyticsStore| {
        store.build_compact_pulse(ACCOUNT, None, &[&record]).unwrap().channels.remove(0)
    };
    assert_eq!((pulse(&store).views_28d, pulse(&store).auth_state), (None, "csv_imported".to_owned()));

    // L’export par jour donne la période ; l’export des vidéos garde sa médiane.
    let mut daily = channel_snapshot("ch_tt", Some(28));
    daily.platform = AnalyticsPlatform::Tiktok;
    daily.views = 700;
    store.upsert_channel_snapshot(&daily).unwrap();
    assert_eq!(pulse(&store).views_28d, Some(700));
    let merged = store
        .latest_channel_snapshot(ACCOUNT, "ch_tt", AnalyticsPlatform::Tiktok)
        .unwrap()
        .unwrap();
    assert_eq!((merged.views, merged.median_recent_views), (700, Some(900)));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_new_reading_completes_a_video_without_erasing_it() {
    let (dir, store) = temp_store();
    store
        .upsert_video_snapshot(&VideoAnalyticsSnapshot {
            title: "EP01".into(),
            views: Some(1_200),
            source_kind: "tiktok_studio_csv_overview".into(),
            ..video("7345678901234567890")
        })
        .unwrap();
    store
        .upsert_video_snapshot(&VideoAnalyticsSnapshot {
            hook_hold_pct: Some(71.5),
            retention_curve: vec![point(0.0, 100.0), point(1.0, 40.0)],
            source_kind: "tiktok_studio_csv_video".into(),
            ..video("7345678901234567890")
        })
        .unwrap();
    let videos = store.list_video_snapshots(ACCOUNT, "ch_1", 10).unwrap();
    assert_eq!(videos.len(), 1);
    assert_eq!((videos[0].title.as_str(), videos[0].views), ("EP01", Some(1_200)));
    assert_eq!((videos[0].hook_hold_pct, videos[0].retention_curve.len()), (Some(71.5), 2));
    assert!(store.video_snapshot_by_external_id("autre_compte", None, "7345678901234567890").unwrap().is_none());
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn retention_drops_and_post_mortem_match_clips_and_detect_duration_drift() {
    let snap = VideoAnalyticsSnapshot {
        title: "EP01 ASML".into(),
        published_duration_us: Some(100_000_000),
        views: Some(12_000),
        hook_hold_pct: Some(75.0),
        retention_curve: vec![
            point(0.00, 100.0),
            point(0.05, 78.0), // -22 pts
            point(0.10, 75.0),
            point(0.50, 60.0),
            point(0.55, 48.5), // -11.5 pts
            point(1.00, 41.0),
        ],
        ..video("dQw4w9WgXcQ")
    };
    let clip = |id: &str, start_us: i64, end_us: i64| TimelineClipSpan {
        clip_id: id.into(),
        track_id: "track-1".into(),
        kind: "video".into(),
        label: id.into(),
        start_us,
        end_us,
    };
    let mut clips = vec![
        clip("musique", 0, 100_000_000),
        clip("clip-hook-1", 0, 6_000_000),
        clip("clip-mid-2", 49_000_000, 58_000_000),
    ];

    let report = build_post_mortem_report(&snap, Some(103_000_000), &clips);
    assert!(report.duration_drift_warning);
    assert!(report.has_retention_curve);
    assert_eq!(report.hook_sec, 30.0);
    assert_eq!(report.top_drops.len(), 2);
    assert_eq!(report.top_drops[0].drop.drop_pts, 22.0);
    // Le clip court situe la chute mieux que la musique qui couvre tout le montage.
    assert_eq!(report.top_drops[0].overlapping_clips[0].clip_id, "clip-hook-1");
    assert_eq!(report.top_drops[1].overlapping_clips[0].clip_id, "clip-mid-2");
    assert_eq!(report.top_drops[0].omitted_clips, 0);

    clips.extend((0..20).map(|index| clip(&format!("coupe-{index}"), 1_000_000, 1_100_000)));
    let report = build_post_mortem_report(&snap, None, &clips);
    assert_eq!(report.top_drops[0].overlapping_clips.len(), 12);
    assert_eq!(report.top_drops[0].omitted_clips, 10);
    assert!(!report.duration_drift_warning);
}

#[test]
fn pillar_drift_guard_enforces_statistical_floors_before_warning() {
    let now = 1_000_000_000_000i64;
    let make_video = |id: &str, subscribers: Option<i64>| VideoAnalyticsSnapshot {
        pillar_id: Some("pil_a".into()),
        published_at_ms: Some(now - DRIFT_MIN_VIDEO_AGE_MS - 10_000),
        views: Some(2_000),
        impressions: Some(5_000),
        subscribers_gained: subscribers,
        ..video(id)
    };
    let status = |videos: &[VideoAnalyticsSnapshot]| {
        evaluate_pillar_drift("pil_a", AnalyticsPlatform::Youtube, videos, now).status
    };

    let mut videos = vec![make_video("v1", Some(4)), make_video("v2", Some(3))];
    assert_eq!(status(&videos), DriftStatus::InsufficientData);
    // Un gain d’abonnés absent n’est pas un gain nul.
    videos.push(make_video("v3", None));
    assert_eq!(status(&videos), DriftStatus::InsufficientData);
    videos.push(make_video("v4", Some(5)));
    assert_eq!(status(&videos), DriftStatus::Warning);
    videos.extend([make_video("v5", Some(1)), make_video("v6", Some(0))]);
    assert_eq!(status(&videos), DriftStatus::SplitRecommended);
    assert_eq!(status(&vec![make_video("v7", Some(40)); 3]), DriftStatus::Healthy);
    // Publiée hier : trop tôt pour conclure.
    let young: Vec<_> = videos
        .iter()
        .map(|video| VideoAnalyticsSnapshot { published_at_ms: Some(now - 86_400_000), ..video.clone() })
        .collect();
    assert_eq!(status(&young), DriftStatus::InsufficientData);
}

#[test]
fn parsers_handle_youtube_v2_reporting_v1_and_tiktok_2_level_csv() {
    let summary = parse_channel_summary_report(
        r#"{"rows":[[12000,45000.5,225.0,48.5,140,12]]}"#,
        "acc",
        "ch",
        28,
    )
    .unwrap();
    assert_eq!((summary.views, summary.period_days), (12_000, Some(28)));
    assert_eq!((summary.subscribers_gained, summary.subscribers_lost), (Some(140), Some(12)));

    let curve = parse_video_retention_curve(r#"{"rows":[[0.0,1.0,0.5],[0.05,0.74,0.6]]}"#).unwrap();
    assert_eq!(curve.len(), 2);
    assert_eq!(compute_hook_hold_at_seconds(&curve, Some(600_000_000), 30.0), Some(74.0));

    let totals = parse_video_totals_report(r#"{"rows":[["abc12345678",900,120,41.5,7]]}"#).unwrap();
    assert_eq!(totals["abc12345678"].views, 900);
    assert_eq!(totals["abc12345678"].subscribers_gained, Some(7));

    let sources = parse_traffic_sources_report(
        r#"{"rows":[["abc12345678","YT_SEARCH",250],["abc12345678","BROWSE",750],["dQw4w9WgXcQ","BROWSE",10]]}"#,
    )
    .unwrap();
    assert_eq!(sources["abc12345678"].search_pct, Some(25.0));
    assert_eq!(sources["dQw4w9WgXcQ"].search_pct, Some(0.0));

    let tt_overview = parse_tiktok_overview_csv(
        "\u{FEFF}Lien;Titre;Vues vidéo;Partages;Enregistrements;Temps de visionnage moyen;Taux de complétion;Nouveaux abonnés\n\
         https://www.tiktok.com/@brand/video/7345678901234567890;Hook test;4 000;80;120;18,5s;42,5%;35\n",
        "acc",
        "ch_tt",
    )
    .unwrap();
    assert_eq!(tt_overview.channel_snapshot.snapshot_id, "tiktok_csv:ch_tt:content");
    assert_eq!(tt_overview.channel_snapshot.median_recent_views, Some(4_000));
    let imported = &tt_overview.video_snapshots[0];
    assert_eq!(imported.external_video_id, "7345678901234567890");
    assert_eq!((imported.saves_per_1k, imported.shares_per_1k), (Some(30.0), Some(20.0)));
    assert_eq!((imported.completion_rate_pct, imported.avg_view_percentage), (Some(42.5), None));

    let tt_ret = parse_tiktok_video_retention_csv(
        "Seconde;Spectateurs restants\n0;100%\n3;71,5%\n30;38,0%\n",
        "acc",
        "ch_tt",
        "7345678901234567890",
        30_000_000,
    )
    .unwrap();
    assert_eq!(tt_ret.hook_hold_pct, Some(71.5));
    assert_eq!(tt_ret.completion_rate_pct, Some(38.0));

    let identity = parse_mine_channel_identity(
        r#"{"items":[{"id":"UC1234567890123456789012","snippet":{"title":"Lab","customUrl":"@lab"}}]}"#,
    )
    .unwrap();
    assert_eq!(identity.external_handle.as_deref(), Some("@lab"));
}

const REACH_HEADER: &str = "date,channel_id,video_id,video_thumbnail_impressions,video_thumbnail_impressions_ctr\n";

fn import_day(store: &ChannelAnalyticsStore, report_id: &str, lines: &str) {
    let rows = parse_reach_basic_csv(&format!("{REACH_HEADER}{lines}")).unwrap();
    let report = ReportFile {
        report_id: report_id.into(),
        download_url: String::new(),
        start_time: String::new(),
        create_time: String::new(),
    };
    store.import_reach_report("ch_1", &report, &rows).unwrap();
}

#[test]
fn daily_reach_files_add_up_and_a_corrected_file_replaces_its_day() {
    let (dir, store) = temp_store();
    store.upsert_channel_snapshot(&channel_snapshot("ch_1", Some(28))).unwrap();
    store
        .upsert_video_snapshot(&VideoAnalyticsSnapshot {
            retention_curve: vec![point(0.0, 100.0), point(1.0, 30.0)],
            ..video("abc12345678")
        })
        .unwrap();
    import_day(&store, "r1", "20261224,UC_a,abc12345678,9000,0.01\n");
    import_day(&store, "r2", "20261225,UC_a,abc12345678,3000,0.09\n20261225,UC_a,inconnue001,500,0.02\n");
    import_day(&store, "r1-corrige", "20261224,UC_a,abc12345678,1000,0.05\n");

    let totals = store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_a").unwrap();
    assert_eq!(totals, ReachTotals { days: 2, videos_updated: 1, videos_unknown: 1 });
    let updated = store.list_video_snapshots(ACCOUNT, "ch_1", 5).unwrap().remove(0);
    assert_eq!((updated.impressions, updated.ctr_pct), (Some(4_000), Some(8.0)));
    assert_eq!(updated.retention_curve.len(), 2);
    let summary = store.latest_channel_snapshot(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube).unwrap().unwrap();
    assert_eq!((summary.impressions, summary.ctr_pct), (Some(4_500), Some(7.33)));
    assert_eq!(store.imported_report_ids("ch_1").unwrap().len(), 3);
    // Un autre compte Google relié ensuite ne reprend pas les impressions de l’ancien.
    store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_b").unwrap();
    let summary = store.latest_channel_snapshot(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube).unwrap().unwrap();
    assert_eq!(summary.impressions, Some(4_500));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn deleted_videos_stay_in_the_channel_total_without_becoming_a_video() {
    let (dir, store) = temp_store();
    store.upsert_channel_snapshot(&channel_snapshot("ch_1", Some(28))).unwrap();
    store.upsert_video_snapshot(&video("abc12345678")).unwrap();
    import_day(
        &store,
        "r1",
        "20261224,UC_a,abc12345678,1000,0.05\n20261224,UC_a,,300,0.02\n20261224,UC_a,,100,0.06\n",
    );
    let totals = store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_a").unwrap();
    assert_eq!(totals, ReachTotals { days: 1, videos_updated: 1, videos_unknown: 0 });
    let updated = store.list_video_snapshots(ACCOUNT, "ch_1", 5).unwrap().remove(0);
    assert_eq!((updated.impressions, updated.ctr_pct), (Some(1_000), Some(5.0)));
    let summary = store.latest_channel_snapshot(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube).unwrap().unwrap();
    // (1000 × 5 % + 300 × 2 % + 100 × 6 %) / 1400
    assert_eq!((summary.impressions, summary.ctr_pct), (Some(1_400), Some(4.43)));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_published_video_is_read_only_from_its_account_and_requested_channel() {
    let (dir, store) = temp_store();
    store
        .database
        .connection
        .execute_batch(
            "CREATE TABLE channel_plan_items (item_id TEXT, account_id TEXT, channel_id TEXT,
                pillar_id TEXT, linked_project_id TEXT, published_external_id TEXT, published_at_ms INTEGER);
             INSERT INTO channel_plan_items VALUES ('i1', 'acc_default', 'ch_1', NULL, 'projet', 'abc12345678', 1);",
        )
        .unwrap();
    store.upsert_video_snapshot(&video("abc12345678")).unwrap();
    for (account, channel, found) in [
        (ACCOUNT, None, true),
        (ACCOUNT, Some("ch_1"), true),
        (ACCOUNT, Some("ch_2"), false),
        ("autre_compte", None, false),
    ] {
        let by_project = store.video_snapshot_for_project(account, channel, "projet").unwrap();
        let by_video = store.video_snapshot_by_external_id(account, channel, "abc12345678").unwrap();
        assert_eq!((by_project.is_some(), by_video.is_some()), (found, found), "{account} {channel:?}");
    }
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_locked_account_refuses_every_write_before_any_file_or_network() {
    let (dir, store) = temp_store();
    let scope = |platform: AnalyticsPlatform, name: &str| ChannelScope {
        account_id: ACCOUNT.into(),
        channel: channel("ch_1", name, "Labo"),
        platform,
        locked: true,
    };
    let youtube = scope(AnalyticsPlatform::Youtube, "youtube");
    let tiktok = scope(AnalyticsPlatform::Tiktok, "tiktok");
    let missing = dir.join("absent.csv");
    let probe = prepare(
        &store,
        &dir.join("plans"),
        &tiktok,
        ProbeRecipeId::TiktokStudioOverview,
        None,
        false,
        Ok(BrowserActivity::default()),
    );
    for (name, error) in [
        ("sync_youtube", sync::sync_youtube(&youtube).err()),
        ("sync_reach", sync::sync_reach(&youtube).err()),
        ("import", sync::import_tiktok_csv(&tiktok, &missing, None).err()),
        ("accord Google", youtube_oauth::ChannelOAuthAttempt::begin(&youtube).err()),
        ("déconnexion", youtube_oauth::disconnect(&youtube).err()),
        ("sonde", probe.err()),
    ] {
        assert_eq!(error.map(|error| error.code), Some("account_locked"), "{name}");
    }
    assert!(!dir.join("plans").exists());
    let journal: i64 = store
        .database
        .connection
        .query_row("SELECT COUNT(*) FROM analytics_probe_runs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal, 0);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn another_youtube_account_never_mixes_with_the_previous_one() {
    let (dir, store) = temp_store();
    store.upsert_channel_snapshot(&channel_snapshot("ch_1", Some(28))).unwrap();
    store.upsert_video_snapshot(&video("abc12345678")).unwrap();
    store.upsert_video_snapshot(&video("def12345678")).unwrap();
    let numbers = |id: &str| {
        let videos = store.list_video_snapshots(ACCOUNT, "ch_1", 5).unwrap();
        let found = videos.into_iter().find(|video| video.external_video_id == id).unwrap();
        (found.impressions, found.ctr_pct)
    };
    // Ancien compte : jour récent, taux en pourcentage.
    import_day(&store, "r1", "20261225,UC_a,abc12345678,1000,5.2\n");
    store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_a").unwrap();
    // Nouveau compte relié, avant son premier rapport : rien ne bouge.
    let totals = store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_b").unwrap();
    assert_eq!(totals, ReachTotals::default());
    assert_eq!(numbers("abc12345678"), (Some(1_000), Some(5.2)));
    // Son jour plus ancien compte, avec sa propre échelle.
    import_day(&store, "r2", "20261101,UC_b,def12345678,400,0.05\n");
    let totals = store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_b").unwrap();
    assert_eq!(totals, ReachTotals { days: 1, videos_updated: 1, videos_unknown: 0 });
    assert_eq!(numbers("abc12345678"), (Some(1_000), Some(5.2)));
    assert_eq!(numbers("def12345678"), (Some(400), Some(5.0)));
    let summary = store.latest_channel_snapshot(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube).unwrap().unwrap();
    assert_eq!((summary.impressions, summary.ctr_pct), (Some(400), Some(5.0)));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_ctr_above_one_proves_the_file_is_already_in_percent() {
    let (dir, store) = temp_store();
    store.upsert_video_snapshot(&video("abc12345678")).unwrap();
    // Un petit taux, seul, ressemblerait à un ratio ; l’autre jour prouve l’unité.
    import_day(&store, "r1", "20261224,UC_a,abc12345678,1000,0.8\n");
    import_day(&store, "r2", "20261225,UC_a,abc12345678,1000,5.2\n");
    store.merge_video_reach_metrics(ACCOUNT, "ch_1", "UC_a").unwrap();
    let updated = store.list_video_snapshots(ACCOUNT, "ch_1", 5).unwrap().remove(0);
    assert_eq!(updated.ctr_pct, Some(3.0));
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_an_account_forgets_its_job_and_keeps_the_numbers() {
    let (dir, store) = temp_store();
    store
        .upsert_reporting_job(&ReportingJobRecord {
            channel_id: "ch_1".into(),
            report_type_id: "channel_reach_basic_a1".into(),
            job_id: "job_42".into(),
            last_synced_at_ms: None,
            created_at_ms: 1,
        })
        .unwrap();
    let job = |store: &ChannelAnalyticsStore| {
        store.get_reporting_job("ch_1", "channel_reach_basic_a1").unwrap().map(|job| job.job_id)
    };
    assert_eq!(job(&store).as_deref(), Some("job_42"));
    store.set_auth_state(ACCOUNT, "ch_1", ChannelOAuthState::Connected).unwrap();
    store.upsert_channel_snapshot(&channel_snapshot("ch_1", Some(28))).unwrap();
    store.forget_connection("ch_1").unwrap();
    assert_eq!(job(&store), None);
    assert_eq!(store.auth_state("ch_1").unwrap(), ChannelOAuthState::NotConnected);
    assert!(store.latest_channel_snapshot(ACCOUNT, "ch_1", AnalyticsPlatform::Youtube).unwrap().is_some());

    store
        .record_probe_run(&ProbeRunRecord {
            run_id: "run-1",
            account_id: ACCOUNT,
            channel_id: "ch_1",
            recipe_id: ProbeRecipeId::YtRealtimeH6.as_str(),
            status: "refused",
            pulse_path: None,
            capture_paths: &[],
            summary: &json!({ "code": "manual_browser_session_active" }),
        })
        .unwrap();
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn probe_plan_fails_closed_on_default_session_or_manual_mode() {
    let ready = ProbePreconditions {
        channel_id: "../ch_1".into(),
        platform: AnalyticsPlatform::Youtube,
        cef_session_id: Some(SESSION.into()),
        external_video_id: Some("https://youtu.be/abc12345678".into()),
        visual_capture: false,
        browser: BrowserActivity::default(),
    };
    let plan = build_probe_plan(ProbeRecipeId::YtRealtimeH6, &ready).unwrap();
    assert!(plan.background_tab && plan.read_only);
    assert!(plan.target_url.starts_with("https://studio.youtube.com/video/abc12345678/"));
    assert_eq!(plan.expected_output_file, "studio-pulse-ch_1-yt_realtime_h6.json");
    assert_eq!(plan.capture_target_selector, None, "une image coûte cher : seulement sur demande");
    let visual = ProbePreconditions { visual_capture: true, ..ready.clone() };
    let visual = build_probe_plan(ProbeRecipeId::YtRealtimeH6, &visual).unwrap();
    assert!(visual.capture_target_selector.is_some());

    let refusal = |change: fn(&mut ProbePreconditions)| {
        let mut state = ready.clone();
        change(&mut state);
        build_probe_plan(ProbeRecipeId::YtRealtimeH6, &state).unwrap_err().code
    };
    assert_eq!(refusal(|state| state.cef_session_id = Some("default".into())), "missing_isolated_cef_session");
    assert_eq!(refusal(|state| state.cef_session_id = None), "missing_isolated_cef_session");
    assert_eq!(refusal(|state| state.platform = AnalyticsPlatform::Tiktok), "platform_mismatch");
    assert_eq!(refusal(|state| state.browser.tabs_locked = true), "browser_capture_locked");
    assert_eq!(
        refusal(|state| state.browser.manual_session_active = true),
        "manual_browser_session_active"
    );
    assert_eq!(
        refusal(|state| state.browser.human_verification_gate = Some("captcha".into())),
        "human_verification_required"
    );
    assert_eq!(refusal(|state| state.external_video_id = None), "missing_external_video_id");
    assert_eq!(
        refusal(|state| state.external_video_id = Some("../../edit?x=1".into())),
        "invalid_external_video_id"
    );
    assert_eq!(ProbeRecipeId::parse("inconnue").unwrap_err().code, "unknown_probe_recipe");
}

#[test]
fn a_probe_stops_when_nobody_can_tell_what_the_browser_is_doing() {
    let free = json!({
        "tabsLocked": false, "manualSessionActive": false, "humanVerificationGate": null
    });
    assert_eq!(BrowserActivity::from_snapshot(&free).unwrap(), BrowserActivity::default());
    for missing in ["tabsLocked", "manualSessionActive", "humanVerificationGate"] {
        let mut partial = free.clone();
        partial.as_object_mut().unwrap().remove(missing);
        let error = BrowserActivity::from_snapshot(&partial).unwrap_err();
        assert_eq!(error.code, "browser_state_unknown", "{missing}");
    }
    let busy = BrowserActivity { manual_session_active: true, ..Default::default() };
    assert!(BrowserActivity::default().merge(busy).manual_session_active);
}

#[test]
fn every_probe_leaves_a_journal_line_and_only_an_accepted_one_writes_its_plan() {
    let (dir, store) = temp_store();
    let scope = ChannelScope {
        account_id: ACCOUNT.into(),
        channel: channel("ch_tt", "tiktok", "Labo"),
        platform: AnalyticsPlatform::Tiktok,
        locked: false,
    };
    let probe = |browser| {
        let recipe = ProbeRecipeId::TiktokStudioOverview;
        prepare(&store, &dir.join("plans"), &scope, recipe, None, false, browser)
    };
    assert!(probe(Err(BrowserActivity::unknown("test"))).is_err());
    assert!(!dir.join("plans").exists());
    let run = probe(Ok(BrowserActivity::default())).unwrap();
    let written = std::fs::read_to_string(&run.plan_path).unwrap();
    assert!(written.contains("https://www.tiktok.com/tiktokstudio/analytics"));
    assert!(run.plan_path.ends_with("studio-pulse-ch_tt-tiktok_studio_overview.json"));

    let journal: Vec<(String, bool)> = store
        .database
        .connection
        .prepare("SELECT status, pulse_path IS NOT NULL FROM analytics_probe_runs ORDER BY rowid")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(journal, [("blocked".to_owned(), false), ("planned".to_owned(), true)]);
    drop(store);
    let _ = std::fs::remove_dir_all(dir);
}
