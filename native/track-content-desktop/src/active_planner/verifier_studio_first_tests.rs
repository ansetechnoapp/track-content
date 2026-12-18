use serde_json::json;

use super::store::ActivePlannerStore;
use super::verifier::{self, CompleteStepRequest};
use super::{ActivePlanRecord, ActivePlanStepRecord};
use crate::editing_studio::{
    AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind,
};
use crate::niche_forge::AutoCheckSpec;

fn register_project(store: &ActivePlannerStore, project_id: &str) {
    store
        .database
        .connection
        .execute(
            "INSERT OR IGNORE INTO project_registry
             (folder_id,project_id,title,draft_id,archived,link_status,
              observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
             VALUES(?1,?2,?3,NULL,0,'missing',NULL,NULL,?4,1)",
            rusqlite::params![
                format!("folder-{project_id}"),
                project_id,
                format!("Projet {project_id}"),
                "0".repeat(64)
            ],
        )
        .unwrap();
}

fn isolated_store() -> ActivePlannerStore {
    let dir = std::env::temp_dir().join(format!(
        "tc_verifier_sf_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    ActivePlannerStore::from_path(&dir).unwrap()
}

fn sample_plan(project_id: &str) -> ActivePlanRecord {
    ActivePlanRecord {
        plan_id: "plan-sf-1".to_owned(),
        account_id: "acc-1".to_owned(),
        channel_id: "chan-1".to_owned(),
        project_id: project_id.to_owned(),
        run_id: None,
        template_id: "tpl-sf-1".to_owned(),
        template_version: 1,
        style_profile_version: 1,
        title: "Plan Studio-First".to_owned(),
        status: "in_progress".to_owned(),
        current_step_id: Some("step-audio".to_owned()),
        total_steps: 1,
        completed_steps: 0,
        last_agent_id: "agent-1".to_owned(),
        last_note: String::new(),
        review_policy: Default::default(),
        created_at_ms: 1_000,
        updated_at_ms: 1_000,
    }
}

fn sample_step(project_id: &str, checks: Vec<AutoCheckSpec>) -> ActivePlanStepRecord {
    ActivePlanStepRecord {
        step_id: "step-audio".to_owned(),
        plan_id: "plan-sf-1".to_owned(),
        account_id: "acc-1".to_owned(),
        channel_id: "chan-1".to_owned(),
        project_id: project_id.to_owned(),
        step_key: "audio_voice".to_owned(),
        order_index: 0,
        phase: "audio".to_owned(),
        title: "Voix off Studio".to_owned(),
        objective: "Poser la voix off sur la timeline".to_owned(),
        status: "in_progress".to_owned(),
        requires_human_gate: false,
        decision_kind: None,
        linked_decision_id: None,
        skill_slug: None,
        allowed_commands: Vec::new(),
        auto_checks: checks,
        attempt_count: 0,
        max_attempts: 3,
        last_check_results: Vec::new(),
        last_error: String::new(),
        artifact_summary: String::new(),
        artifact_paths: Vec::new(),
        preview_meta: json!({}),
        started_at_ms: Some(1_000),
        completed_at_ms: None,
        updated_at_ms: 1_000,
    }
}

fn sample_request(composition_id: Option<&str>) -> CompleteStepRequest {
    CompleteStepRequest {
        composition_id: composition_id.map(str::to_owned),
        ..Default::default()
    }
}

fn audio_asset(asset_id: &str) -> CompositionAsset {
    CompositionAsset {
        asset_id: asset_id.to_owned(),
        kind: CompositionAssetKind::Audio,
        name: format!("{asset_id}.wav"),
        path: format!("C:/tmp/{asset_id}.wav"),
        sha256: "0".repeat(64),
        duration_us: 5_000_000,
        width: 0,
        height: 0,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    }
}

fn audio_clip(clip_id: &str, track_id: &str) -> AudioClip {
    AudioClip {
        clip_id: clip_id.to_owned(),
        asset_id: format!("asset-{clip_id}"),
        track_id: track_id.to_owned(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us: 5_000_000,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: String::new(),
        voiceover_generation: None,
    }
}

#[test]
fn verifier_composition_exists_fails_without_composition_and_passes_after_save() {
    let mut store = isolated_store();
    let project_id = "proj-sf-exists";
    register_project(&store, project_id);
    let plan = sample_plan(project_id);
    let step = sample_step(
        project_id,
        vec![AutoCheckSpec {
            kind: "composition_exists".to_owned(),
            operator: "exists".to_owned(),
            value: json!(true),
            label: "Composition Studio requise".to_owned(),
        }],
    );

    let fail_results = verifier::evaluate(&store, &plan, &step, &sample_request(None)).unwrap();
    assert_eq!(fail_results.len(), 1);
    assert!(!fail_results[0].passed);

    let comp = Composition::blank(project_id, "Main");
    store.studio.save_composition(&comp).unwrap();

    let pass_results =
        verifier::evaluate(&store, &plan, &step, &sample_request(Some(&comp.composition_id)))
            .unwrap();
    assert_eq!(pass_results.len(), 1);
    assert!(pass_results[0].passed);
}

#[test]
fn verifier_min_audio_clip_count_blocks_empty_timeline_and_ignores_disabled_clips() {
    let mut store = isolated_store();
    let project_id = "proj-sf-audio-empty";
    register_project(&store, project_id);
    let plan = sample_plan(project_id);
    let step = sample_step(
        project_id,
        vec![AutoCheckSpec {
            kind: "min_audio_clip_count".to_owned(),
            operator: "gte".to_owned(),
            value: json!(1),
            label: "Au moins 1 clip audio actif".to_owned(),
        }],
    );

    let mut comp = Composition::blank(project_id, "Main");
    comp = store.studio.save_composition(&comp).unwrap();

    let empty_results =
        verifier::evaluate(&store, &plan, &step, &sample_request(Some(&comp.composition_id)))
            .unwrap();
    assert!(!empty_results[0].passed);
    assert_eq!(empty_results[0].measured, json!(0));

    let audio_track_id = comp.tracks.first().expect("track").track_id.clone();
    comp.assets.push(audio_asset("asset-aud-disabled"));
    comp.audio_clips.push(audio_clip("aud-disabled", &audio_track_id));
    comp.disabled_clip_ids.insert("aud-disabled".to_owned());
    store.studio.save_composition(&comp).unwrap();

    let disabled_results =
        verifier::evaluate(&store, &plan, &step, &sample_request(Some(&comp.composition_id)))
            .unwrap();
    assert!(!disabled_results[0].passed);
    assert_eq!(disabled_results[0].measured, json!(0));
}

#[test]
fn verifier_min_audio_clip_count_passes_when_active_voiceover_clip_is_on_timeline() {
    let mut store = isolated_store();
    let project_id = "proj-sf-audio-pass";
    register_project(&store, project_id);
    let plan = sample_plan(project_id);
    let step = sample_step(
        project_id,
        vec![AutoCheckSpec {
            kind: "min_audio_clip_count".to_owned(),
            operator: "gte".to_owned(),
            value: json!(1),
            label: "Au moins 1 clip audio actif".to_owned(),
        }],
    );

    let mut comp = Composition::blank(project_id, "Main");
    let audio_track_id = comp.tracks.first().expect("track").track_id.clone();
    comp.assets.push(audio_asset("asset-aud-voice-1"));
    comp.audio_clips.push(audio_clip("aud-voice-1", &audio_track_id));
    store.studio.save_composition(&comp).unwrap();

    let pass_results =
        verifier::evaluate(&store, &plan, &step, &sample_request(Some(&comp.composition_id)))
            .unwrap();
    assert!(pass_results[0].passed);
    assert_eq!(pass_results[0].measured, json!(1));
}

#[test]
fn schemas_accept_composition_exists_and_min_audio_clip_count_checks() {
    let schemas = [
        (
            "niche-forge-skill-request.v1.schema.json",
            include_str!("../../schemas/niche-forge-skill-request.v1.schema.json"),
        ),
        (
            "niche-forge-template-request.v1.schema.json",
            include_str!("../../schemas/niche-forge-template-request.v1.schema.json"),
        ),
        (
            "active-planner-project-skill-request.v1.schema.json",
            include_str!("../../schemas/active-planner-project-skill-request.v1.schema.json"),
        ),
        (
            "active-planner-update-step-request.v1.schema.json",
            include_str!("../../schemas/active-planner-update-step-request.v1.schema.json"),
        ),
        (
            "active-planner-insert-step-request.v1.schema.json",
            include_str!("../../schemas/active-planner-insert-step-request.v1.schema.json"),
        ),
        (
            "channel-plan-item-request.v1.schema.json",
            include_str!("../../schemas/channel-plan-item-request.v1.schema.json"),
        ),
    ];

    for (name, raw) in schemas {
        let parsed: serde_json::Value =
            serde_json::from_str(raw).unwrap_or_else(|e| panic!("{name}: invalid JSON: {e}"));
        let serialized = parsed.to_string();
        assert!(
            serialized.contains("\"composition_exists\""),
            "{name} missing composition_exists"
        );
        assert!(
            serialized.contains("\"min_audio_clip_count\""),
            "{name} missing min_audio_clip_count"
        );
    }
}
