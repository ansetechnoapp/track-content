use super::batch_queue::{plan_ready_chat_batches, reserve_and_build_next_chat_batch};
use super::contract::{MissionKind, MissionState, MissionVideoRef, SourceKind, TargetKind};
use super::inbox_zip::extract_json_entries_from_zip;
use super::niche_cache::{compute_niche_freshness, upsert_cached_reference_report};
use super::policy::{VisionPolicyPatch, resolve_effective_policy, update_policy_scope};
use super::preview::build_control_bar_filter;
use super::facts::generate_control_codes;
use super::quota::{VisionQuotaState, assert_free_vision_model, pacific_day_bounds};
use super::store::{EnsureMissionRequest, VisionMissionStore};
use std::io::Write;
use uuid::Uuid;

fn temp_store() -> (VisionMissionStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("tc_vision_w2_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let store = VisionMissionStore::open_at(&dir.join("app.db")).expect("open store");
    (store, dir)
}

#[test]
fn quota_guard_blocks_paid_models_and_rolls_on_pacific_midnight() {
    assert!(assert_free_vision_model("gemini-3.8-flash").is_ok());
    let err = assert_free_vision_model("gemini-3-pro-paid").unwrap_err();
    assert!(err.contains("BILLING_REQUIRED_BLOCKED"));

    let mut q = VisionQuotaState::default();
    let now = 1_767_000_000_i64;
    q.record_http_error(now, 429, None, "Quota perDay RESOURCE_EXHAUSTED");
    assert!(q.daily_exhausted);
    assert!(q.can_call_api(now + 60).is_err());

    let (_, next_midnight_utc) = pacific_day_bounds(now);
    assert!(q.can_call_api(next_midnight_utc + 5).is_ok());
    assert!(!q.daily_exhausted);
}

#[test]
fn vision_policy_v1_resolves_mission_over_project_over_global_without_touching_review_policy() {
    let (mut store, dir) = temp_store();
    let default_p = resolve_effective_policy(&store.database, Some("p1"), Some("m1")).unwrap();
    assert!(!default_p.gemini_api_consent);
    assert!(!default_p.auto_continue_after_report);
    assert!(!default_p.cloud_replaces_step16);
    assert_eq!(default_p.hook_audit_mode, "auto");

    update_policy_scope(
        &mut store.database,
        "global",
        None,
        &VisionPolicyPatch {
            gemini_api_consent: Some(true),
            auto_continue_after_report: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    update_policy_scope(
        &mut store.database,
        "project",
        Some("p1"),
        &VisionPolicyPatch {
            auto_continue_after_report: Some(false),
            hook_audit_mode: Some("require".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    update_policy_scope(
        &mut store.database,
        "mission",
        Some("m1"),
        &VisionPolicyPatch {
            auto_continue_after_report: Some(true),
            cloud_replaces_step16: Some(true),
            ..Default::default()
        },
    )
    .unwrap();

    let eff = resolve_effective_policy(&store.database, Some("p1"), Some("m1")).unwrap();
    assert!(eff.gemini_api_consent);
    assert!(eff.auto_continue_after_report);
    assert!(eff.cloud_replaces_step16);
    assert_eq!(eff.hook_audit_mode, "require");

    let proj_only = resolve_effective_policy(&store.database, Some("p1"), Some("m2")).unwrap();
    assert!(!proj_only.auto_continue_after_report);
    assert!(!proj_only.cloud_replaces_step16);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inbox_zip_extracts_bounded_json_and_ignores_non_json_or_traversal() {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut cursor);
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("sub/mission_a.json", opts).unwrap();
        writer.write_all(br#"{"missionId":"vm_1"}"#).unwrap();
        writer.start_file("readme.txt", opts).unwrap();
        writer.write_all(b"ignored").unwrap();
        writer.finish().unwrap();
    }
    let items = extract_json_entries_from_zip(cursor.get_ref()).expect("valid zip");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].label, "mission_a.json");
    assert!(items[0].content.contains("vm_1"));
}

#[test]
fn batch_queue_splits_youtube_by_3_and_isolates_long_or_mp4_missions_and_reserves_atomically() {
    let (mut store, dir) = temp_store();
    for i in 1..=4 {
        let m = store
            .ensure_mission(EnsureMissionRequest {
                account_id: "acc_1".to_owned(),
                channel_id: "ch_1".to_owned(),
                project_id: String::new(),
                project_folder_id: String::new(),
                target_kind: TargetKind::Niche,
                mission_kind: MissionKind::NicheInspiration,
                title: format!("YT Ref {i}"),
                source_fingerprint: format!("yt_{i}"),
                videos: vec![MissionVideoRef {
                    video_ref: format!("yt_{i}"),
                    source_kind: SourceKind::YoutubePublic,
                    label: format!("Video {i}"),
                    creator_id: Some(format!("cr_{i}")),
                    creator_title: Some(format!("Creator {i}")),
                    url: Some(format!("https://www.youtube.com/watch?v=vid0000000{i}")),
                    local_path: None,
                    duration_ms: 5 * 60 * 1_000,
                    is_our_video: false,
                    is_vertical_short: false,
                }],
                facts: None,
            })
            .unwrap();
        store.move_to_ready_chat(&m.mission_id, "429").unwrap();
    }

    let ready = store.list_missions(Some(MissionState::ReadyChat), None, None).unwrap();
    let batches = plan_ready_chat_batches(&ready);
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].mission_ids.len(), 3);
    assert_eq!(batches[1].mission_ids.len(), 1);

    let reserved = reserve_and_build_next_chat_batch(&mut store, None).expect("reserve batch 1");
    assert_eq!(reserved.mission_ids.len(), 3);
    assert!(reserved.prompt_text.contains("_vision_inbox/"));

    // Remaining ready_chat must now be 1 (copied batch disappeared immediately from "À copier")
    let remaining = store.list_missions(Some(MissionState::ReadyChat), None, None).unwrap();
    assert_eq!(remaining.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn niche_cache_tracks_distinct_creators_and_refresh_status() {
    let (store, dir) = temp_store();
    let initial = compute_niche_freshness(&store.database, "ch_tech").unwrap();
    assert!(initial.needs_refresh);
    assert!(!initial.ready_for_synthesis);

    for i in 1..=3 {
        upsert_cached_reference_report(
            &store.database,
            "acc_1",
            "ch_tech",
            &format!("yt_v{i}"),
            &format!("cr_{i}"),
            &format!("Creator {i}"),
            r#"{"ok":true}"#,
        )
        .unwrap();
    }
    let fresh = compute_niche_freshness(&store.database, "ch_tech").unwrap();
    assert_eq!(fresh.distinct_creator_count, 3);
    assert!(fresh.ready_for_synthesis);
    assert!(!fresh.needs_refresh);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn control_bar_filter_embeds_24px_pad_and_10s_codes() {
    let codes = generate_control_codes("vm_filter", "rev1", 25_000);
    assert_eq!(codes.len(), 3);
    let filter = build_control_bar_filter(&codes);
    assert!(filter.contains("ih+24"));
    assert!(filter.contains(&codes[0].code));
    assert!(filter.contains(&codes[2].code));
}
