use super::{store::CreatorsRadarStore, youtube};
use crate::{
    storage::Database,
    workspace_hub::store::WorkspaceHubStore,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

fn isolated_store() -> (CreatorsRadarStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("creators-radar-{}", Uuid::new_v4()));
    let database = Database::open_at(&root).expect("isolated radar database opens");
    let hub_database = Database::open_at(&root).expect("isolated workspace database opens");
    let hub = WorkspaceHubStore::from_database(hub_database).expect("workspace bootstraps");
    let store = CreatorsRadarStore::from_isolated(database, hub).expect("radar schema initializes");
    (store, root)
}

fn creator_payload(title: &str) -> Value {
    json!({
        "youtube_channel_id": "UC1234567890123456789012",
        "title": title
    })
}

fn add_offline_video(store: &CreatorsRadarStore, video_id: &str) -> super::CreatorVideoRecord {
    store
        .add_video_by_url(
            None,
            &format!("https://youtu.be/{video_id}"),
            "inbox",
            Some("Référence locale"),
            Some("Créateur suivi"),
        )
        .expect("metadata supplied, so video import stays offline")
}

fn activate_unique_offline_account(store: &mut CreatorsRadarStore) {
    let account = store
        .hub
        .create_account(
            &json!({
                "handle": "offline",
                "display_name": "Compte hors ligne"
            }),
            false,
        )
        .expect("unique offline account created");
    store
        .hub
        .login_account(&account.account_id, None)
        .expect("unique offline account activated");
}

#[test]
fn youtube_url_and_channel_parsers_handle_standard_shorts_and_handles() {
    let id = "video000001";
    for (url, short) in [
        (format!("https://www.youtube.com/watch?v={id}"), false),
        (format!("https://youtu.be/{id}"), false),
        (format!("https://www.youtube.com/shorts/{id}"), true),
        (format!("https://www.youtube.com/embed/{id}"), false),
        (id.to_owned(), false),
    ] {
        let parsed = youtube::extract_youtube_video_id(&url).expect("accepted YouTube reference");
        assert_eq!(parsed.video_id, id);
        assert_eq!(parsed.url_is_short, short);
    }
    assert!(youtube::extract_youtube_video_id("https://example.com/watch?v=video000001").is_none());
    assert_eq!(
        youtube::parse_channel_reference("@atelier").expect("handle accepted").handle,
        "atelier"
    );
    assert_eq!(
        youtube::parse_channel_reference("UC1234567890123456789012")
            .expect("channel id accepted")
            .youtube_channel_id
            .as_deref(),
        Some("UC1234567890123456789012")
    );
}

#[test]
fn rss_atom_parser_extracts_entries_thumbnails_views_and_entities() {
    let xml = r#"<feed><entry>
      <yt:videoId>video000001</yt:videoId><title>Le &amp; la vidéo</title>
      <published>2026-12-11T12:00:00Z</published><author><name>Créateur&#39;s</name></author>
      <media:group><media:description>Merci &amp; bienvenue</media:description>
      <media:thumbnail url="https://img.example/thumb.jpg"/>
      <media:statistics views="12345"/></media:group>
    </entry></feed>"#;
    let videos = youtube::parse_youtube_rss_feed(xml);
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].title, "Le & la vidéo");
    assert_eq!(videos[0].creator_title, "Créateur's");
    assert_eq!(videos[0].description, "Merci & bienvenue");
    assert_eq!(videos[0].thumbnail_url, "https://img.example/thumb.jpg");
    assert_eq!(videos[0].view_count, 12_345);
    assert!(videos[0].published_at_ms > 0);
}

#[test]
fn iso8601_duration_and_shorts_filter_exclude_sub_60s_videos() {
    for (duration, seconds) in [
        ("PT45S", 45),
        ("PT1M0S", 60),
        ("PT1M1S", 61),
        ("PT16M5S", 965),
        ("PT1H2M3S", 3723),
    ] {
        assert_eq!(youtube::parse_iso8601_duration_sec(duration), seconds);
    }
    assert!(youtube::detect_is_short(60, "", "Titre"));
    assert!(!youtube::detect_is_short(61, "", "Titre"));
    assert!(youtube::detect_is_short(0, "https://youtube.com/shorts/video000001", "Titre"));
    assert!(youtube::detect_is_short(0, "", "Titre #Shorts"));
}

#[test]
fn outlier_ratio_uses_non_short_median_and_preserves_user_triage_on_resync() {
    let (store, root) = isolated_store();
    let creator = store
        .add_creator(None, &creator_payload("Créateur suivi"))
        .expect("creator created without network for channel id");
    let context = store.active_context(None).expect("active channel resolved");
    let feed = [
        ("video000001", 100, "Vidéo 1"),
        ("video000002", 100, "Vidéo 2"),
        ("video000003", 100, "Vidéo 3"),
        ("video000004", 400, "Vidéo virale"),
        ("video000005", 9000, "Short #shorts"),
    ]
    .into_iter()
    .map(|(youtube_video_id, view_count, title)| youtube::ParsedFeedVideo {
        youtube_video_id: youtube_video_id.to_owned(),
        creator_title: creator.title.clone(),
        title: title.to_owned(),
        view_count,
        ..Default::default()
    })
    .collect::<Vec<_>>();
    store
        .ingest_feed_videos(&context, &creator, &feed, true)
        .expect("feed fixture ingested");
    store
        .recompute_creator_outliers(&context, &creator.creator_id)
        .expect("outlier median calculated");
    let videos = store
        .list_videos(None, "followed", None, true, 20, None, None)
        .expect("video list");
    let viral = videos
        .iter()
        .find(|video| video.youtube_video_id == "video000004")
        .expect("viral video included");
    assert_eq!(viral.outlier_ratio, 4.0);
    assert!(
        videos
            .iter()
            .find(|video| video.youtube_video_id == "video000005")
            .expect("short included when requested")
            .is_short
    );
    let viral = store
        .update_video(
            None,
            &viral.video_id,
            Some("to_study"),
            Some(true),
            Some("À analyser"),
        )
        .expect("triage updated");
    store
        .ingest_feed_videos(&context, &creator, &feed, true)
        .expect("same feed synchronized again");
    let after_resync = store
        .list_videos(None, "followed", None, true, 20, None, None)
        .expect("resynced video list")
        .into_iter()
        .find(|video| video.video_id == viral.video_id)
        .expect("viral reference remains present");
    assert_eq!(after_resync.status, "to_study");
    assert!(after_resync.watched);
    assert_eq!(after_resync.user_notes, "À analyser");
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn sponsor_hint_extractor_detects_brands_and_ignores_social_links() {
    let sponsors = youtube::extract_sponsor_hints(
        "Sponsorisé par Acme Studio (acme.example)\n\
         Merci à https://youtube.com/@creator et https://x.com/creator\n\
         Partenaire : Nova Tools\n\
         Instagram https://instagram.com/brand et Discord https://discord.gg/invite",
    );
    assert!(sponsors.iter().any(|value| value.contains("acme.example")));
    assert!(sponsors.iter().any(|value| value == "Acme"));
    assert!(sponsors.iter().any(|value| value == "Nova"));
    assert!(
        sponsors
            .iter()
            .all(|value| !["youtube.com", "x.com", "instagram.com", "discord.gg"].contains(&value.as_str()))
    );
    assert!(sponsors.len() <= 5);
}

#[test]
fn creators_videos_and_patterns_are_strictly_isolated_per_niche_and_account() {
    let (mut store, root) = isolated_store();
    let default_channel = store
        .hub
        .bootstrap_summary()
        .expect("default workspace")
        .active_channel
        .channel_id;
    let creator_a = store
        .add_creator(None, &creator_payload("Créateur Tech"))
        .expect("creator in default niche");
    let video_a = add_offline_video(&store, "video000001");
    let pattern_a = store
        .add_pattern(
            None,
            &video_a.video_id,
            &json!({
                "start_sec": 1,
                "end_sec": 3,
                "category": "hook",
                "title": "Accroche rapide"
            }),
        )
        .expect("pattern in default niche");

    let niche_b = store
        .hub
        .create_channel(&json!({"name":"Finance","slug":"finance"}), false)
        .expect("second niche created");
    store
        .hub
        .activate_channel(&niche_b.channel_id)
        .expect("second niche activated");
    let creator_b = store
        .add_creator(None, &creator_payload("Créateur Finance"))
        .expect("creator in second niche");
    let video_b = add_offline_video(&store, "video000002");
    let pattern_b = store
        .add_pattern(
            None,
            &video_b.video_id,
            &json!({
                "start_sec": 2,
                "end_sec": 4,
                "category": "pacing",
                "title": "Rythme rapide"
            }),
        )
        .expect("pattern in second niche");

    assert_eq!(store.list_creators(None).expect("niche B creators").len(), 1);
    assert_eq!(
        store
            .list_patterns(None, &video_b.video_id)
            .expect("patterns in niche B")
            .iter()
            .map(|pattern| pattern.pattern_id.as_str())
            .collect::<Vec<_>>(),
        vec![pattern_b.pattern_id.as_str()]
    );
    assert!(
        store
            .list_patterns(None, &video_a.video_id)
            .is_err(),
        "niche B cannot read niche A patterns"
    );
    store
        .hub
        .activate_channel(&default_channel)
        .expect("return to default niche");
    assert_eq!(
        store.list_creators(None).expect("niche A creators")[0].creator_id,
        creator_a.creator_id
    );
    assert_eq!(
        store
            .list_patterns(None, &video_a.video_id)
            .expect("patterns in niche A")[0]
            .pattern_id,
        pattern_a.pattern_id
    );
    assert_ne!(creator_a.creator_id, creator_b.creator_id);

    let second_account = store
        .hub
        .create_account(
            &json!({"handle":"other","display_name":"Autre compte"}),
            false,
        )
        .expect("second account created");
    store
        .hub
        .login_account(&second_account.account_id, None)
        .expect("second account activated");
    assert!(
        store.list_creators(None).expect("second account creators").is_empty()
    );
    assert_eq!(
        store
            .active_context(Some(&default_channel))
            .expect_err("foreign channel is rejected")
            .code,
        "channel_not_found"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn locked_account_blocks_creators_mutations() {
    let (mut store, root) = isolated_store();
    let account = store
        .hub
        .create_account(
            &json!({"handle":"locked","display_name":"Compte verrouillé","pin":"9876"}),
            false,
        )
        .expect("protected account created");
    store
        .hub
        .login_account(&account.account_id, Some("9876"))
        .expect("protected account activated");
    let creator = store
        .add_creator(None, &creator_payload("Créateur suivi"))
        .expect("creator created before locking");
    let video = add_offline_video(&store, "video000001");
    store.hub.lock_account().expect("account locked");

    assert_eq!(
        store
            .add_creator(None, &creator_payload("Autre créateur"))
            .expect_err("creator mutation blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .add_video_by_url(
                None,
                "https://youtu.be/video000002",
                "to_study",
                Some("Référence hors ligne"),
                Some(&creator.title),
            )
            .expect_err("video mutation blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .add_pattern(
                None,
                &video.video_id,
                &json!({
                    "start_sec": 0,
                    "end_sec": 1,
                    "category": "hook",
                    "title": "Pattern bloqué"
                }),
            )
            .expect_err("pattern mutation blocked")
            .code,
        "account_locked"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn creators_request_payloads_validate_against_v1_schemas() {
    let creator_schema: Value = serde_json::from_str(include_str!(
        "../../schemas/creators-creator-request.v1.schema.json"
    ))
    .expect("creator schema parses");
    let pattern_schema: Value = serde_json::from_str(include_str!(
        "../../schemas/creators-pattern-request.v1.schema.json"
    ))
    .expect("pattern schema parses");
    let creator_validator =
        jsonschema::validator_for(&creator_schema).expect("creator schema is valid");
    assert!(creator_validator.is_valid(&json!({
        "youtube_channel_id": "UC1234567890123456789012",
        "title": "Chaîne"
    })));
    assert!(!creator_validator.is_valid(&json!({
        "youtube_channel_id": "not-a-channel",
        "unknown": true
    })));
    let pattern_validator =
        jsonschema::validator_for(&pattern_schema).expect("pattern schema is valid");
    assert!(pattern_validator.is_valid(&json!({
        "start_sec": 0,
        "end_sec": 5,
        "category": "motion",
        "title": "Zoom narratif"
    })));
    assert!(!pattern_validator.is_valid(&json!({
        "start_sec": -1,
        "end_sec": 5,
        "category": "unknown",
        "title": ""
    })));

    let (store, root) = isolated_store();
    assert_eq!(
        store
            .add_creator(None, &json!({"channel_input": "", "unknown": true}))
            .expect_err("store rejects the invalid creator request")
            .code,
        "invalid_request"
    );
    assert_eq!(
        store
            .add_creator(
                None,
                &json!({
                    "youtube_channel_id": "UC1234567890123456789012",
                    "handle": "@invalid handle"
                }),
            )
            .expect_err("invalid optional handle is surfaced")
            .code,
        "invalid_channel_reference"
    );
    let video = add_offline_video(&store, "video000001");
    assert_eq!(
        store
            .add_pattern(
                None,
                &video.video_id,
                &json!({
                    "start_sec": 0,
                    "end_sec": 5,
                    "category": "unknown",
                    "title": "Invalid"
                }),
            )
            .expect_err("store rejects the invalid pattern request")
            .code,
        "invalid_request"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn corrupted_sponsor_metadata_is_reported_instead_of_silently_discarded() {
    let (store, root) = isolated_store();
    let video = add_offline_video(&store, "video000001");
    store
        .database
        .connection
        .execute(
            "UPDATE radar_videos SET sponsors_json='not-json' WHERE video_id=?1",
            rusqlite::params![video.video_id],
        )
        .expect("corrupt sponsor fixture written");

    let error = store
        .list_videos(None, "followed", None, true, 20, None, None)
        .expect_err("corrupt sponsor JSON is not replaced with an empty list");
    assert_eq!(error.code, "database_error");
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn offline_short_url_sets_is_short_and_default_thumbnail_without_api_key() {
    let (mut store, root) = isolated_store();
    activate_unique_offline_account(&mut store);
    assert!(
        !store
            .summary(None)
            .expect("summary confirms no API key")
            .api_key_configured
    );
    let video = store
        .add_video_by_url(
            None,
            "https://www.youtube.com/shorts/video000009",
            "to_study",
            Some("Short local"),
            Some("Créateur local"),
        )
        .expect("short can be added without an API key");

    assert!(video.is_short);
    assert_eq!(
        video.thumbnail_url,
        "https://i.ytimg.com/vi/video000009/hqdefault.jpg"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn summary_excludes_discovery_from_followed_and_orders_followed_chronologically() {
    let (mut store, root) = isolated_store();
    activate_unique_offline_account(&mut store);
    let creator = store
        .add_creator(None, &creator_payload("Créateur suivi"))
        .expect("creator created without network for channel id");
    let recent = add_offline_video(&store, "video000010");
    let viral = add_offline_video(&store, "video000011");
    let discovery = add_offline_video(&store, "video000012");

    store
        .database
        .connection
        .execute(
            "UPDATE radar_videos
             SET source_kind='followed_rss', creator_id=?1, published_at_ms=200,
                 view_count=100, outlier_ratio=1.0
             WHERE video_id=?2",
            rusqlite::params![creator.creator_id, recent.video_id],
        )
        .expect("recent followed fixture updated");
    store
        .database
        .connection
        .execute(
            "UPDATE radar_videos
             SET source_kind='followed_rss', creator_id=?1, published_at_ms=100,
                 view_count=10000, outlier_ratio=10.0
             WHERE video_id=?2",
            rusqlite::params![creator.creator_id, viral.video_id],
        )
        .expect("viral followed fixture updated");
    store
        .database
        .connection
        .execute(
            "UPDATE radar_videos SET source_kind='discovery_api', published_at_ms=300
             WHERE video_id=?1",
            rusqlite::params![discovery.video_id],
        )
        .expect("discovery fixture updated");

    let summary = store.summary(None).expect("summary remains available offline");
    assert_eq!(summary.followed_video_count, 2);
    let followed = store
        .list_videos(None, "followed", None, false, 20, None, None)
        .expect("followed list");
    assert_eq!(
        followed
            .iter()
            .map(|video| video.video_id.as_str())
            .collect::<Vec<_>>(),
        vec![recent.video_id.as_str(), viral.video_id.as_str()]
    );
    let outliers = store
        .list_videos(None, "outliers", None, false, 20, None, None)
        .expect("outlier list");
    assert_eq!(outliers[0].video_id, viral.video_id);

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}


#[test]
fn legacy_radar_creators_table_migrates_idempotently_with_tier_defaults() {
    let root = std::env::temp_dir().join(format!("creators-radar-legacy-{}", Uuid::new_v4()));
    {
        let db = Database::open_at(&root).expect("open db");
        db.connection
            .execute_batch(
                "CREATE TABLE radar_creators (
                    creator_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    youtube_channel_id TEXT NOT NULL,
                    handle TEXT NOT NULL DEFAULT '',
                    title TEXT NOT NULL,
                    avatar_url TEXT NOT NULL DEFAULT '',
                    subscriber_count INTEGER,
                    baseline_views REAL NOT NULL DEFAULT 0.0,
                    notes TEXT NOT NULL DEFAULT '',
                    last_synced_at_ms INTEGER,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(channel_id, youtube_channel_id)
                );
                INSERT INTO radar_creators
                (creator_id,account_id,channel_id,youtube_channel_id,handle,title,avatar_url,subscriber_count,baseline_views,notes,last_synced_at_ms,created_at_ms,updated_at_ms)
                VALUES('cr_legacy','acc_default','ch_default','UC0000000000000000000001','@legacy','Legacy Creator','',1000,100.0,'',NULL,1000,1000);",
            )
            .expect("seed legacy table");
    }
    let database = Database::open_at(&root).expect("reopen db");
    let hub_database = Database::open_at(&root).expect("open hub db");
    let hub = WorkspaceHubStore::from_database(hub_database).expect("workspace");
    let store = CreatorsRadarStore::from_isolated(database, hub).expect("migrate");
    let creators = store.list_creators(None).expect("list creators");
    assert_eq!(creators.len(), 1);
    assert_eq!(creators[0].creator_id, "cr_legacy");
    assert_eq!(creators[0].reference_tier, "us_vanguard");
    assert_eq!(creators[0].market_lang, "en");
    assert_eq!(creators[0].freshness_status, "unknown");
    assert_eq!(creators[0].uploads_last_30d, 0);
}

#[test]
fn telemetry_computes_median_cadence_freshness_and_velocity_per_tier() {
    let day = 86_400_000_i64;
    let now = 1_000 * day;

    let empty = super::telemetry::compute_creator_telemetry("us_vanguard", None, Some(10_000), &[], now);
    assert_eq!(empty.freshness_status, "unknown");
    assert_eq!(empty.median_upload_interval_days, None);

    let single = super::telemetry::compute_creator_telemetry(
        "us_vanguard",
        None,
        Some(10_000),
        &[(now - 3 * day, 20_000)],
        now,
    );
    assert_eq!(single.freshness_status, "fresh");
    assert_eq!(single.median_upload_interval_days, None);
    assert_eq!(single.uploads_last_30d, 1);

    let us_fresh = super::telemetry::compute_creator_telemetry(
        "us_vanguard",
        None,
        Some(50_000),
        &[(now - 2 * day, 200_000), (now - 8 * day, 200_000), (now - 14 * day, 200_000)],
        now,
    );
    assert_eq!(us_fresh.freshness_status, "fresh");
    assert_eq!(us_fresh.median_upload_interval_days, Some(6.0));
    assert_eq!(us_fresh.uploads_last_30d, 3);
    assert_eq!(us_fresh.uploads_last_90d, 3);
    assert_eq!(us_fresh.growth_velocity_score, 4.0);

    let us_slow = super::telemetry::compute_creator_telemetry(
        "us_vanguard",
        None,
        Some(50_000),
        &[(now - 12 * day, 100_000), (now - 24 * day, 100_000)],
        now,
    );
    assert_eq!(us_slow.freshness_status, "slow");

    let us_override = super::telemetry::compute_creator_telemetry(
        "us_vanguard",
        Some(14),
        Some(50_000),
        &[(now - 12 * day, 100_000), (now - 24 * day, 100_000)],
        now,
    );
    assert_eq!(us_override.freshness_status, "fresh");

    let us_stale = super::telemetry::compute_creator_telemetry(
        "us_vanguard",
        None,
        Some(50_000),
        &[(now - 40 * day, 100_000), (now - 80 * day, 100_000)],
        now,
    );
    assert_eq!(us_stale.freshness_status, "stale");

    let local_fresh = super::telemetry::compute_creator_telemetry(
        "local_leaders",
        None,
        Some(50_000),
        &[(now - 10 * day, 50_000), (now - 28 * day, 50_000)],
        now,
    );
    assert_eq!(local_fresh.freshness_status, "fresh");

    let rising = super::telemetry::compute_creator_telemetry(
        "rising_challengers",
        None,
        Some(50_000),
        &[(now - 5 * day, 200_000), (now - 15 * day, 200_000)],
        now,
    );
    assert_eq!(rising.freshness_status, "fresh");
    assert_eq!(rising.growth_velocity_score, 4.0);
}

#[test]
fn update_creator_reclassifies_tier_and_recomputes_freshness_preserving_videos_and_patterns() {
    let (store, _root) = isolated_store();
    let creator = store
        .add_creator(
            None,
            &json!({
                "youtube_channel_id": "UC0000000000000000000002",
                "title": "Reclass Test",
                "reference_tier": "us_vanguard",
                "market_lang": "en"
            }),
        )
        .expect("add creator");
    let now = super::now_ms();
    let day = 86_400_000_i64;
    let db = &store.database;
    db.connection
        .execute(
            "INSERT INTO radar_videos
             (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,title,video_url,published_at_ms,duration_sec,is_short,view_count,source_kind,status,synced_at_ms,created_at_ms,updated_at_ms)
             VALUES('vid_r1',?1,?2,?3,'yt_r1','Reclass Test','Video 1','https://youtube.com/watch?v=yt_r1',?4,600,0,1000,'rss','inbox',?5,?5,?5),
                   ('vid_r2',?1,?2,?3,'yt_r2','Reclass Test','Video 2','https://youtube.com/watch?v=yt_r2',?6,600,0,1000,'rss','inbox',?5,?5,?5)",
            rusqlite::params![creator.account_id, creator.channel_id, creator.creator_id, now - 10 * day, now, now - 25 * day],
        )
        .expect("insert videos");
    let pattern = store
        .add_pattern(
            None,
            "vid_r1",
            &json!({
                "start_sec": 0,
                "end_sec": 10,
                "category": "hook",
                "title": "Hook"
            }),
        )
        .expect("add pattern");

    let updated = store
        .update_creator(
            None,
            &creator.creator_id,
            &json!({
                "referenceTier": "local_leaders",
                "marketLang": "fr"
            }),
        )
        .expect("update creator");
    assert_eq!(updated.reference_tier, "local_leaders");
    assert_eq!(updated.market_lang, "fr");
    assert_eq!(updated.freshness_status, "fresh");
    let videos = store
        .list_videos(None, "followed", Some(&creator.creator_id), false, 20, None, None)
        .expect("list videos");
    assert_eq!(videos.len(), 2);
    let patterns = store.list_patterns(None, "vid_r1").expect("list patterns");
    assert_eq!(patterns.len(), 1);
    assert_eq!(patterns[0].pattern_id, pattern.pattern_id);

    let with_cadence = store
        .update_creator(
            None,
            &creator.creator_id,
            &json!({ "cadenceTargetDays": 14 }),
        )
        .expect("set cadenceTargetDays");
    assert_eq!(with_cadence.cadence_target_days, Some(14));

    let cleared = store
        .update_creator(
            None,
            &creator.creator_id,
            &json!({ "clearCadenceTarget": true }),
        )
        .expect("clear cadenceTargetDays");
    assert!(cleared.cadence_target_days.is_none());
}

#[test]
fn health_report_detects_missing_tiers_stale_creators_and_ready_flag() {
    let (store, _root) = isolated_store();
    let now = super::now_ms();
    let day = 86_400_000_i64;

    let c_us1 = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000011", "title": "US1", "reference_tier": "us_vanguard" }),
        )
        .expect("c_us1");
    let c_us2 = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000012", "title": "US2", "reference_tier": "us_vanguard" }),
        )
        .expect("c_us2");
    let c_stale = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000013", "title": "Stale", "reference_tier": "us_vanguard" }),
        )
        .expect("c_stale");

    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='fresh', last_upload_at_ms=?1, median_upload_interval_days=5.0 WHERE creator_id=?2",
        rusqlite::params![now - 2 * day, c_us1.creator_id],
    ).expect("u1");
    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='slow', last_upload_at_ms=?1, median_upload_interval_days=12.0 WHERE creator_id=?2",
        rusqlite::params![now - 12 * day, c_us2.creator_id],
    ).expect("u2");
    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='stale', last_upload_at_ms=?1, median_upload_interval_days=60.0 WHERE creator_id=?2",
        rusqlite::params![now - 60 * day, c_stale.creator_id],
    ).expect("u3");

    let report_incomplete = store.health_report(None).expect("health incomplete");
    assert!(!report_incomplete.ready_for_tri_tier_synthesis);
    assert_eq!(report_incomplete.stale_creators.len(), 1);
    assert_eq!(report_incomplete.slow_us_vanguard_creators.len(), 1);
    assert!(!report_incomplete.recommendations.is_empty());

    let c_loc = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000014", "title": "LOC", "reference_tier": "local_leaders" }),
        )
        .expect("c_loc");
    let c_ris = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000015", "title": "RIS", "reference_tier": "rising_challengers" }),
        )
        .expect("c_ris");
    store.database.connection.execute(
        "UPDATE radar_creators SET freshness_status='fresh', last_upload_at_ms=?1 WHERE creator_id IN (?2, ?3)",
        rusqlite::params![now - 3 * day, c_loc.creator_id, c_ris.creator_id],
    ).expect("u4");

    let report_ready = store.health_report(None).expect("health ready");
    assert!(report_ready.ready_for_tri_tier_synthesis);
    assert_eq!(report_ready.tiers.len(), 3);
}

#[test]
fn list_videos_filters_by_reference_tier_and_published_within_days() {
    let (store, _root) = isolated_store();
    let now = super::now_ms();
    let day = 86_400_000_i64;

    let c_loc = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000021", "title": "LOC", "reference_tier": "local_leaders" }),
        )
        .expect("c_loc");
    let c_us = store
        .add_creator(
            None,
            &json!({ "youtube_channel_id": "UC0000000000000000000022", "title": "US", "reference_tier": "us_vanguard" }),
        )
        .expect("c_us");

    store.database.connection.execute(
        "INSERT INTO radar_videos
         (video_id,account_id,channel_id,creator_id,youtube_video_id,creator_title,title,video_url,published_at_ms,duration_sec,is_short,view_count,source_kind,status,synced_at_ms,created_at_ms,updated_at_ms)
         VALUES('v_loc_recent',?1,?2,?3,'yt_l1','LOC','Loc Recent','https://youtube.com/watch?v=yt_l1',?4,600,0,1000,'rss','inbox',?5,?5,?5),
               ('v_loc_old',?1,?2,?3,'yt_l2','LOC','Loc Old','https://youtube.com/watch?v=yt_l2',?6,600,0,1000,'rss','inbox',?5,?5,?5),
               ('v_us_recent',?1,?2,?7,'yt_u1','US','US Recent','https://youtube.com/watch?v=yt_u1',?4,600,0,1000,'rss','inbox',?5,?5,?5)",
        rusqlite::params![c_loc.account_id, c_loc.channel_id, c_loc.creator_id, now - 5 * day, now, now - 200 * day, c_us.creator_id],
    ).expect("insert videos");

    let loc_recent = store
        .list_videos(None, "followed", None, false, 20, Some("local_leaders"), Some(30))
        .expect("loc recent");
    assert_eq!(loc_recent.len(), 1);
    assert_eq!(loc_recent[0].video_id, "v_loc_recent");

    let us_only = store
        .list_videos(None, "followed", None, false, 20, Some("us_vanguard"), None)
        .expect("us only");
    assert_eq!(us_only.len(), 1);
    assert_eq!(us_only[0].video_id, "v_us_recent");
}

fn pin_offline(
    store: &CreatorsRadarStore,
    video_id: &str,
    title: Option<&str>,
) -> super::CreatorVideoRecord {
    let link = super::tiktok_oembed::parse_video_url(&format!(
        "https://www.tiktok.com/@Bench.Lab/video/{video_id}"
    ))
    .expect("full TikTok link");
    let context = store.active_context(None).expect("active niche");
    store
        .save_tiktok_pin(&context, &link, "to_study", title, &Default::default())
        .expect("pin saved")
}

#[test]
fn a_pinned_tiktok_video_is_listed_with_only_what_its_link_proves() {
    let (store, root) = isolated_store();
    let id = "6718335390845095173";
    let pinned = pin_offline(&store, id, None);
    assert_eq!(pinned.title, "Vidéo TikTok de @Bench.Lab");
    assert_eq!((pinned.platform.as_str(), pinned.external_video_id.as_str()), ("tiktok", id));
    assert_eq!(pinned.video_url, format!("https://www.tiktok.com/@Bench.Lab/video/{id}"));
    assert_eq!(pinned.published_at_ms, 1_564_234_353_000, "date lue dans l’identifiant");
    assert_eq!((pinned.view_count, pinned.duration_sec), (0, 0));

    // Une épingle reste visible sans cocher « Shorts », et le compteur dit la même chose.
    for tab in ["followed", "to_study"] {
        let listed = store.list_videos(None, tab, None, false, 50, None, None).expect("list");
        assert_eq!(listed.len(), 1, "onglet {tab}");
    }
    assert_eq!(store.summary(None).expect("summary").to_study_count, 1);

    assert_eq!(pin_offline(&store, id, Some("  Test 30 s ")).title, "Test 30 s");
    let kept = pin_offline(&store, id, None);
    assert_eq!((kept.title.as_str(), kept.video_id), ("Test 30 s", pinned.video_id));
    assert_eq!(pin_offline(&store, "7345678901234567890", None).creator_id, pinned.creator_id);
    let creators = store.list_creators(None).expect("creators");
    assert_eq!(creators.len(), 1, "un compte TikTok, un créateur");
    assert_eq!(creators[0].external_creator_id.as_deref(), Some("@Bench.Lab"));
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn tiktok_pins_stay_out_of_every_youtube_calculation() {
    let (store, root) = isolated_store();
    let pinned = pin_offline(&store, "7345678901234567890", None);
    let creator_id = pinned.creator_id.expect("creator");
    assert!(store.list_youtube_creators(None).expect("youtube only").is_empty());
    let health = store.health_report(None).expect("health");
    assert!(health.tiers.iter().all(|tier| tier.total == 0), "{health:?}");
    let summary = store.summary(None).expect("summary");
    assert_eq!((summary.creator_count, summary.local_leaders_count), (1, 0));
    let refused = store.sync(None, Some(&creator_id), false).expect_err("no TikTok feed");
    assert_eq!(refused.code, "creator_not_syncable");
    let pack = super::select_niche_reference_pack(&store, "", 3, 90, 0).expect("pack");
    assert!(pack.videos.is_empty());

    let youtube = store
        .add_video_by_url(
            None,
            "https://youtu.be/video000009",
            "inbox",
            Some("Même nom"),
            Some("@Bench.Lab"),
        )
        .expect("offline youtube video");
    assert_eq!((youtube.platform.as_str(), youtube.creator_id), ("youtube", None));
    assert_eq!(youtube.external_video_id, "video000009");
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn video_pattern_persists_visual_format_id_and_enforces_length_guard() {
    let (store, root) = isolated_store();
    let video = add_offline_video(&store, "video000099");

    let p1 = store
        .add_pattern(
            None,
            &video.video_id,
            &json!({
                "start_sec": 0,
                "end_sec": 6,
                "category": "motion",
                "title": "Planche manga animée",
                "visual_format_id": "comic_manga_panel_flow"
            }),
        )
        .expect("add pattern with visual_format_id");
    assert_eq!(p1.visual_format_id, "comic_manga_panel_flow");

    let p2 = store
        .add_pattern(
            None,
            &video.video_id,
            &json!({
                "start_sec": 10,
                "end_sec": 14,
                "category": "hook",
                "title": "Hook sans format"
            }),
        )
        .expect("add pattern without visual_format_id");
    assert_eq!(p2.visual_format_id, "");

    let listed = store
        .list_patterns(None, &video.video_id)
        .expect("list patterns");
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].visual_format_id, "comic_manga_panel_flow");
    assert_eq!(listed[1].visual_format_id, "");

    let too_long = "a".repeat(81);
    assert!(
        store
            .add_pattern(
                None,
                &video.video_id,
                &json!({
                    "start_sec": 20,
                    "end_sec": 25,
                    "category": "pacing",
                    "title": "Trop long",
                    "visual_format_id": too_long
                }),
            )
            .is_err()
    );

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}
