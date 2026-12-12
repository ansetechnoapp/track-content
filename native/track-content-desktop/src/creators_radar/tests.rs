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
        .list_videos(None, "followed", None, true, 20)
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
        .list_videos(None, "followed", None, true, 20)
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
        .list_videos(None, "followed", None, true, 20)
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
        .list_videos(None, "followed", None, false, 20)
        .expect("followed list");
    assert_eq!(
        followed
            .iter()
            .map(|video| video.video_id.as_str())
            .collect::<Vec<_>>(),
        vec![recent.video_id.as_str(), viral.video_id.as_str()]
    );
    let outliers = store
        .list_videos(None, "outliers", None, false, 20)
        .expect("outlier list");
    assert_eq!(outliers[0].video_id, viral.video_id);

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

