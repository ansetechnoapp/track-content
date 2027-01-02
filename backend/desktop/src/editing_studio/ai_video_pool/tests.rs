use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;

use crate::editing_studio::ai_video_pool::planner::{
    build_shot_list_v1, ingest_external_drive_receipts, plan_ai_video_batch,
};
use crate::editing_studio::ai_video_pool::provenance_store::{
    ensure_schema, get_provenance, list_beat_specs, merge_upscale_provenance, upsert_beat_spec,
    upsert_provenance,
};
use crate::editing_studio::ai_video_pool::quota::{AiVideoQuotaStore, utc_day_and_hour};
use crate::editing_studio::ai_video_pool::{
    AiVideoBeatSpec, AiVideoBeatState, AiVideoMode, AiVideoRole, CommercialStatus, EpisodeAiCaps,
    HostClassification, MediaProvenanceV1, OriginKind, WatermarkStatus, build_provenance_from_url,
    classify_url_provider, detect_blacklisted_provider_hint, load_builtin_registry,
};
use crate::editing_studio::script_visuals::{
    ScriptVisualDocument, ScriptVisualPassage, ScriptVisualPlacement,
    ScriptVisualPlacementReviewState, VisualBeatRole, VisualDecision, VisualTargetMedium,
    VisualTimingBasis,
};
use crate::google_drive::scope::sha256_bytes;

fn tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tc_ai_video_pool_{tag}_{}",
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_passage(id: &str, start_s: i64, end_s: i64, role: VisualBeatRole) -> ScriptVisualPassage {
    ScriptVisualPassage {
        passage_id: id.to_owned(),
        start_char: 0,
        end_char: 10,
        text: format!("Narration {id}"),
        meaning: "Explication clé".to_owned(),
        intent: "explain_mechanism".to_owned(),
        act_id: "act_1".to_owned(),
        act_label: "Acte 1".to_owned(),
        visual_role: role,
        target_medium: VisualTargetMedium::VideoClip,
        recommended_skill: String::new(),
        visual_brief: format!("Plan {id}"),
        script_sha256: String::new(),
        word_cues: Vec::new(),
        start_us: Some(start_s * 1_000_000),
        end_us: Some(end_s * 1_000_000),
        timing_basis: Some(VisualTimingBasis::Manual),
        decision: VisualDecision::Unresolved,
        needs_review: false,
        timing_needs_review: false,
        linked_text_passage_id: None,
        contract: Default::default(),
    }
}

#[test]
fn builtin_registry_loads_whitelist_and_blacklist_cleanly() {
    let reg = load_builtin_registry().expect("registry parses");
    assert_eq!(reg.schema_version, 1);
    assert!(reg.providers.iter().any(|p| p.id == "google_flow"));
    assert!(reg.providers.iter().any(|p| p.id == "loremotion"));
    assert!(reg.providers.iter().any(|p| p.id == "hf_zerogpu"));
    assert!(reg.providers.iter().any(|p| p.id == "taaft"));
    assert!(reg.blacklisted_providers.iter().any(|p| p.id == "movoa"));
    assert!(reg.blacklisted_providers.iter().any(|p| p.id == "pavo_app"));
    assert!(reg.blacklisted_providers.iter().any(|p| p.id == "vidou"));
}

#[test]
fn url_classifier_distinguishes_whitelist_blacklist_and_denied_models() {
    let reg = load_builtin_registry().unwrap();
    assert!(matches!(
        classify_url_provider(&reg, "https://labs.google/fx/tools/flow/project/123"),
        HostClassification::Whitelisted(p) if p.id == "google_flow"
    ));
    assert!(matches!(
        classify_url_provider(&reg, "https://app.pavo-ai.work/video"),
        HostClassification::Blacklisted(b) if b.id == "pavo_app"
    ));
    assert!(matches!(
        classify_url_provider(&reg, "https://movoa.ai/video/photo-to-video"),
        HostClassification::Blacklisted(b) if b.id == "movoa"
    ));
    assert!(matches!(
        classify_url_provider(&reg, "https://vidou.ai/generate"),
        HostClassification::Blacklisted(b) if b.id == "vidou"
    ));

    let ltx_ok = build_provenance_from_url(
        &reg,
        "https://loremotion.com/generate/",
        OriginKind::AiVideo,
        Some("ltx-2.5"),
        Some(AiVideoRole::ARollHero),
    )
    .unwrap();
    assert_eq!(ltx_ok.commercial_status, CommercialStatus::VerifiedCommercial);

    let minimax_blocked = build_provenance_from_url(
        &reg,
        "https://loremotion.com/generate/",
        OriginKind::AiVideo,
        Some("minimax-h3"),
        Some(AiVideoRole::ARollHero),
    )
    .unwrap();
    assert_eq!(minimax_blocked.commercial_status, CommercialStatus::NonCommercial);

    let zsky = build_provenance_from_url(
        &reg,
        "https://zsky.ai/create",
        OriginKind::AiVideo,
        None,
        Some(AiVideoRole::BRollInsert),
    )
    .unwrap();
    assert_eq!(zsky.needs_endcard_trim_ms, 1200);
    assert_eq!(zsky.watermark_status, WatermarkStatus::VisibleEndcard);
}

#[test]
fn blacklist_hint_detector_catches_movoa_and_minimax_filenames() {
    let reg = load_builtin_registry().unwrap();
    assert_eq!(
        detect_blacklisted_provider_hint(&reg, "C:/medias/movoa_clip_01.mp4").as_deref(),
        Some("movoa")
    );
    assert_eq!(
        detect_blacklisted_provider_hint(&reg, "clip_minimax-h3_test.mp4").as_deref(),
        Some("minimax_h3_restricted")
    );
    assert!(detect_blacklisted_provider_hint(&reg, "google_flow_veo_01.mp4").is_none());
}

#[test]
fn quota_store_enforces_wat_peak_pause_and_daily_resets() {
    let reg = load_builtin_registry().unwrap();
    let dir = tmp_dir("quota");
    let mut store = AiVideoQuotaStore::load_from(dir.join("quotas.json"));

    let peak_ts = 1_798_297_200i64;
    let (_, utc_h) = utc_day_and_hour(peak_ts);
    assert_eq!(utc_h, 15);
    let report_peak = store.pool_status_report(&reg, peak_ts);
    assert!(report_peak.flow_peak_pause_active);
    assert_eq!(report_peak.wat_hour, 16);
    let rec_peak = store.recommend_provider(
        &reg,
        AiVideoRole::ARollHero,
        AiVideoMode::FirstFrameI2v,
        "16:9",
        None,
        peak_ts,
    );
    assert_eq!(rec_peak.as_deref(), Some("loremotion"));

    let morning_ts = peak_ts - 6 * 3_600;
    let rec_morning = store.recommend_provider(
        &reg,
        AiVideoRole::ARollHero,
        AiVideoMode::FirstFrameI2v,
        "16:9",
        None,
        morning_ts,
    );
    assert_eq!(rec_morning.as_deref(), Some("google_flow"));

    let st = store
        .record_clip_usage(&reg, "google_flow", Some("veo-3.1-lite"), 5, morning_ts)
        .unwrap();
    assert_eq!(st.remaining, 0);
    assert!(!st.available_now);
    assert_eq!(
        store
            .recommend_provider(
                &reg,
                AiVideoRole::ARollHero,
                AiVideoMode::FirstFrameI2v,
                "16:9",
                None,
                morning_ts + 60,
            )
            .as_deref(),
        Some("loremotion")
    );

    assert!(
        store
            .record_clip_usage(&reg, "loremotion", Some("minimax-h3"), 1, morning_ts)
            .is_err()
    );

    let next_day_ts = morning_ts + 86_460;
    let rep_next = store.pool_status_report(&reg, next_day_ts);
    let flow_next = rep_next.providers.iter().find(|p| p.id == "google_flow").unwrap();
    assert_eq!(flow_next.remaining, 5);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn upsampler_is_excluded_from_primary_generation_and_broll_falls_back_to_taaft() {
    let reg = load_builtin_registry().unwrap();
    let dir = tmp_dir("taaft_upsampler");
    let mut store = AiVideoQuotaStore::load_from(dir.join("q.json"));
    let peak_ts = 1_798_297_200i64; // 15:00 UTC = 16:00 WAT (Flow en pause pointe)

    // Épuiser tous les générateurs I2V 720p+ (LoreMotion 12, HF ZeroGPU 3, ZSky 10) + Vheer 8
    store.record_clip_usage(&reg, "loremotion", Some("ltx-2.5"), 12, peak_ts).unwrap();
    store.record_clip_usage(&reg, "hf_zerogpu", Some("wan-2.2-ti2v-5b"), 3, peak_ts).unwrap();
    store.record_clip_usage(&reg, "zsky", Some("zsky-720p"), 10, peak_ts).unwrap();
    store.record_clip_usage(&reg, "vheer", Some("vheer-video-quality"), 8, peak_ts).unwrap();

    // Upsampler (utility_upscaler, 3/j) NE DOIT PAS être choisi en génération primaire
    assert_eq!(
        store.recommend_provider(&reg, AiVideoRole::BRollInsert, AiVideoMode::FirstFrameI2v, "16:9", None, peak_ts),
        None
    );
    // Mais reste disponible si demandé explicitement ou via recommend_upscaler()
    assert_eq!(store.recommend_upscaler(&reg, peak_ts).as_deref(), Some("upsampler"));

    // Dans plan_ai_video_batch, un B-roll insert bascule proprement sur TAAFT (background_batch + needsUpscale -> upsampler)
    let mut doc = ScriptVisualDocument::new("proj_taaft");
    doc.passages.push(sample_passage("p1", 0, 20, VisualBeatRole::ArchiveProof));
    let mut broll = sample_passage("p2", 20, 24, VisualBeatRole::BrollAction);
    broll.target_medium = VisualTargetMedium::AiVideoClip;
    doc.passages.push(broll);

    let plan = plan_ai_video_batch(
        &doc,
        &BTreeMap::new(),
        &HashSet::new(),
        &reg,
        &store,
        &EpisodeAiCaps::default(),
        "16:9",
        peak_ts,
    );
    assert!(plan.within_monetization_caps);
    assert_eq!(plan.beats.len(), 1);
    let beat = &plan.beats[0];
    assert_eq!(beat.mode, AiVideoMode::TextToVideo);
    assert_eq!(beat.recommended_provider.as_deref(), Some("taaft"));
    assert_eq!(beat.dispatch_strategy, "background_batch");
    assert!(beat.needs_upscale);
    assert_eq!(beat.recommended_upscaler.as_deref(), Some("upsampler"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn sqlite_provenance_persists_across_projects_and_blocks_upscale_laundering() {
    let conn = Connection::open_in_memory().unwrap();
    ensure_schema(&conn).unwrap();
    let sha_in = sha256_bytes(b"movoa-non-commercial-clip");
    let non_comm = MediaProvenanceV1 {
        provider_id: "movoa".to_owned(),
        origin_kind: OriginKind::AiVideo,
        commercial_status: CommercialStatus::NonCommercial,
        watermark_status: WatermarkStatus::Clean,
        has_embedded_ai_audio: true,
        ..MediaProvenanceV1::default()
    };
    upsert_provenance(&conn, &sha_in, "proj_A", &non_comm).unwrap();
    let loaded = get_provenance(&conn, &sha_in).unwrap().unwrap();
    assert_eq!(loaded.commercial_status, CommercialStatus::NonCommercial);

    let colab_out = MediaProvenanceV1 {
        provider_id: "colab_gpu_notebook".to_owned(),
        model_id: "realesrgan-upscale".to_owned(),
        origin_kind: OriginKind::AiVideo,
        commercial_status: CommercialStatus::VerifiedCommercial,
        license_spdx: "Apache-2.0".to_owned(),
        watermark_status: WatermarkStatus::Clean,
        ..MediaProvenanceV1::default()
    };
    let merged = merge_upscale_provenance(Some(&loaded), colab_out);
    assert_eq!(merged.commercial_status, CommercialStatus::NonCommercial);
    assert_eq!(merged.license_spdx, "NON_COMMERCIAL_INHERITED");
    assert!(merged.has_embedded_ai_audio);
}

#[test]
fn batch_planner_derives_states_enforces_caps_and_allows_zero_ai_episodes() {
    let reg = load_builtin_registry().unwrap();
    let dir = tmp_dir("planner");
    let store = AiVideoQuotaStore::load_from(dir.join("q.json"));
    let caps = EpisodeAiCaps::default();
    let morning_ts = 1_798_275_600i64;

    let mut doc = ScriptVisualDocument::new("proj_1");
    doc.passages.push(sample_passage("p1", 0, 10, VisualBeatRole::ArchiveProof));
    doc.passages.push(sample_passage("p2", 10, 20, VisualBeatRole::SchemaMotion));
    let empty_plan = plan_ai_video_batch(
        &doc,
        &BTreeMap::new(),
        &HashSet::new(),
        &reg,
        &store,
        &caps,
        "16:9",
        morning_ts,
    );
    assert!(empty_plan.within_monetization_caps);
    assert_eq!(empty_plan.beats.len(), 0);

    doc.passages.push(sample_passage("p3", 20, 25, VisualBeatRole::ARoll));
    doc.candidates.push(
        serde_json::from_value(serde_json::json!({
            "candidate_id": "cand_anchor",
            "kind": "image",
            "title": "Anchor",
            "provider": "frame_studio",
            "declared_use": "own_or_licensed",
            "media_path": "medias/00000001/02_generations/flow_images/anchor.png",
            "media_sha256": sha256_bytes(b"anchor")
        }))
        .unwrap(),
    );
    doc.placements.push(ScriptVisualPlacement {
        placement_id: "pl_1".to_owned(),
        candidate_id: "cand_anchor".to_owned(),
        review_state: ScriptVisualPlacementReviewState::Approved,
        passage_ids: vec!["p3".to_owned()],
        start_us: 20_000_000,
        end_us: 25_000_000,
        timing_basis: VisualTimingBasis::Manual,
        source_in_us: 0,
        timing_needs_review: false,
    });
    let mut specs = BTreeMap::new();
    specs.insert(
        "p3".to_owned(),
        AiVideoBeatSpec {
            role: Some(AiVideoRole::ARollHero),
            mode: AiVideoMode::FirstFrameI2v,
            format_id: Some("cinematic_ai_hero_shot".to_owned()),
            preferred_provider: None,
            start_frame_candidate_id: Some("cand_anchor".to_owned()),
            end_frame_candidate_id: None,
            motion_prompt: "Slow cinematic push-in on semiconductor cleanroom".to_owned(),
            target_duration_sec: Some(5),
        },
    );
    let plan = plan_ai_video_batch(
        &doc,
        &specs,
        &HashSet::new(),
        &reg,
        &store,
        &caps,
        "16:9",
        morning_ts,
    );
    assert!(plan.within_monetization_caps, "{:?}", plan.violations);
    assert_eq!(plan.beats.len(), 1);
    assert_eq!(plan.beats[0].state, AiVideoBeatState::AnchorReady);
    assert_eq!(plan.beats[0].recommended_provider.as_deref(), Some("google_flow"));
    assert!(!plan.beats[0].needs_upscale);
    assert_eq!(plan.beats[0].dispatch_strategy, "on_demand");
    assert!(plan.beats[0].mute_ai_audio);

    let shot_list = build_shot_list_v1(&doc, &specs, "documentary_investigation", "16:9");
    assert_eq!(shot_list["schemaVersion"], 1);
    assert_eq!(shot_list["scenes"].as_array().unwrap().len(), 3);
    assert_eq!(shot_list["scenes"][2]["generationMethod"], "ai_generative");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn beat_specs_roundtrip_in_sqlite() {
    let conn = Connection::open_in_memory().unwrap();
    let spec = AiVideoBeatSpec {
        role: Some(AiVideoRole::BRollInsert),
        mode: AiVideoMode::StartEndI2v,
        format_id: Some("cinematic_ai_hero_shot".to_owned()),
        preferred_provider: Some("vheer".to_owned()),
        start_frame_candidate_id: None,
        end_frame_candidate_id: None,
        motion_prompt: "Gentle camera pan".to_owned(),
        target_duration_sec: Some(5),
    };
    upsert_beat_spec(&conn, "proj_x", "pas_4", &spec).unwrap();
    let map = list_beat_specs(&conn, "proj_x").unwrap();
    assert_eq!(map.get("pas_4"), Some(&spec));
}

#[test]
fn colab_drive_receipt_ingester_verifies_sha256_and_enforces_anti_laundering() {
    let conn = Connection::open_in_memory().unwrap();
    ensure_schema(&conn).unwrap();
    let dir = tmp_dir("colab_ingest");
    let project_dir = dir.join("project").join("00000099");
    let media_dir = dir.join("medias").join("00000099");
    let jobs_dir = project_dir.join("production").join("ai-video-jobs");
    let videos_dir = media_dir.join("02_generations").join("ai_videos");
    fs::create_dir_all(&jobs_dir).unwrap();
    fs::create_dir_all(&videos_dir).unwrap();

    let clip_bytes = b"fake-mp4-colab-wan22-bytes";
    let clip_sha = sha256_bytes(clip_bytes);
    fs::write(videos_dir.join("hero_01.mp4"), clip_bytes).unwrap();
    fs::write(
        jobs_dir.join("colab-job1.provenance.json"),
        serde_json::json!({
            "schemaVersion": 1,
            "providerId": "colab_gpu_notebook",
            "modelId": "wan-2.2-ti2v-5b",
            "licenseSpdx": "Apache-2.0",
            "commercialStatus": "verified_commercial",
            "generationMethod": "first_frame_i2v",
            "outputRelativeMediaPath": "02_generations/ai_videos/hero_01.mp4",
            "outputSha256": clip_sha,
            "hasEmbeddedAiAudio": false
        })
        .to_string(),
    )
    .unwrap();

    let bad_src_sha = sha256_bytes(b"movoa-source");
    upsert_provenance(
        &conn,
        &bad_src_sha,
        "proj_99",
        &MediaProvenanceV1 {
            provider_id: "movoa".to_owned(),
            origin_kind: OriginKind::AiVideo,
            commercial_status: CommercialStatus::NonCommercial,
            ..MediaProvenanceV1::default()
        },
    )
    .unwrap();
    let upscaled_bytes = b"fake-mp4-upscaled-from-movoa";
    let upscaled_sha = sha256_bytes(upscaled_bytes);
    fs::write(videos_dir.join("upscaled_bad.mp4"), upscaled_bytes).unwrap();
    fs::write(
        jobs_dir.join("colab-job2.provenance.json"),
        serde_json::json!({
            "schemaVersion": 1,
            "providerId": "colab_gpu_notebook",
            "modelId": "realesrgan-upscale",
            "licenseSpdx": "Apache-2.0",
            "commercialStatus": "verified_commercial",
            "generationMethod": "upscale",
            "outputRelativeMediaPath": "02_generations/ai_videos/upscaled_bad.mp4",
            "outputSha256": upscaled_sha,
            "inputSha256": bad_src_sha,
            "hasEmbeddedAiAudio": false
        })
        .to_string(),
    )
    .unwrap();

    fs::write(
        jobs_dir.join("colab-job3.provenance.json"),
        serde_json::json!({
            "schemaVersion": 1,
            "providerId": "colab_gpu_notebook",
            "modelId": "wan-2.2-ti2v-5b",
            "licenseSpdx": "Apache-2.0",
            "commercialStatus": "verified_commercial",
            "generationMethod": "text_to_video",
            "outputRelativeMediaPath": "02_generations/ai_videos/hero_01.mp4",
            "outputSha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "hasEmbeddedAiAudio": false
        })
        .to_string(),
    )
    .unwrap();

    let report = ingest_external_drive_receipts(&conn, "proj_99", &project_dir, &media_dir).unwrap();
    assert_eq!(report.scanned, 3);
    assert_eq!(report.ingested, 2);
    assert_eq!(report.rejected.len(), 1);
    assert_eq!(report.inherited_non_commercial, 1);

    let p1 = get_provenance(&conn, &clip_sha).unwrap().unwrap();
    assert_eq!(p1.commercial_status, CommercialStatus::VerifiedCommercial);
    let p2 = get_provenance(&conn, &upscaled_sha).unwrap().unwrap();
    assert_eq!(p2.commercial_status, CommercialStatus::NonCommercial);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn target_medium_ai_video_clip_is_detected_without_explicit_spec() {
    let reg = load_builtin_registry().unwrap();
    let dir = tmp_dir("target_medium_ai_video");
    let store = AiVideoQuotaStore::load_from(dir.join("q.json"));
    let caps = EpisodeAiCaps::default();
    let morning_ts = 1_798_275_600i64;

    let mut doc = ScriptVisualDocument::new("proj_ai_medium");
    doc.passages.push(sample_passage("p1", 0, 20, VisualBeatRole::ArchiveProof));
    let mut ai_passage = sample_passage("p2", 20, 24, VisualBeatRole::BrollAction);
    ai_passage.target_medium = crate::editing_studio::script_visuals::VisualTargetMedium::AiVideoClip;
    doc.passages.push(ai_passage);

    let specs = BTreeMap::new();
    let plan = plan_ai_video_batch(
        &doc,
        &specs,
        &HashSet::new(),
        &reg,
        &store,
        &caps,
        "16:9",
        morning_ts,
    );
    assert!(plan.within_monetization_caps, "{:?}", plan.violations);
    assert_eq!(plan.beats.len(), 1);
    assert_eq!(plan.beats[0].passage_id, "p2");

    let shot_list = build_shot_list_v1(&doc, &specs, "documentary_investigation", "16:9");
    assert_eq!(shot_list["scenes"][1]["generationMethod"], "ai_generative");
    let _ = fs::remove_dir_all(dir);
}
