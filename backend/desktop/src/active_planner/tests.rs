use super::store::ActivePlannerStore;
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, ImageClip, stage_worlds::StageWorldConfig,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

fn isolated() -> (ActivePlannerStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("active-planner-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("temp root");
    let store = ActivePlannerStore::from_path(&root).expect("store");
    (store, root)
}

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
        .expect("project");
}

fn check(kind: &str, operator: &str, value: Value) -> Value {
    json!({ "kind": kind, "operator": operator, "value": value, "label": format!("{kind}") })
}

fn step(key: &str, phase: &str, gate: Option<&str>, checks: Vec<Value>) -> Value {
    json!({
        "stepKey": key,
        "phase": phase,
        "title": format!("Étape {key}"),
        "objective": "Objectif de test",
        "requiresHumanGate": gate.is_some(),
        "decisionKind": gate,
        "allowedCommands": ["active-planner next"],
        "autoChecks": checks,
    })
}

fn plan_with_steps(store: &mut ActivePlannerStore, project_id: &str, steps: Vec<Value>) {
    let mut steps = steps;
    while steps.len() < 3 {
        steps.push(step(
            &format!("filler_{}", steps.len() + 1),
            "delivery",
            None,
            Vec::new(),
        ));
    }
    store
        .forge
        .compile_template(
            None,
            Some(&json!({ "mode": "custom", "title": "Gabarit test", "steps": steps })),
        )
        .expect("template");
    store.init_plan(project_id, None).expect("plan initialised");
}

fn image_composition(
    store: &mut ActivePlannerStore,
    project_id: &str,
    spans: &[(i64, i64)],
    world: Option<&str>,
    base: Option<&Composition>,
) -> Composition {
    let mut composition = match base {
        Some(base) => base.clone(),
        None => Composition::blank(project_id, "Montage de test"),
    };
    composition.assets.clear();
    composition.image_clips.clear();
    composition.assets.push(CompositionAsset {
        asset_id: "asset_img".to_owned(),
        kind: CompositionAssetKind::Image,
        name: "Image".to_owned(),
        path: "captures/scene.png".to_owned(),
        sha256: "a".repeat(64),
        duration_us: 60_000_000,
        width: 1920,
        height: 1080,
        fps_num: 0,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    for (index, (start, duration)) in spans.iter().enumerate() {
        let asset_id = format!("asset_img_{}", index + 1);
        composition.assets.push(CompositionAsset {
            asset_id: asset_id.clone(),
            kind: CompositionAssetKind::Image,
            name: format!("Image {}", index + 1),
            path: "captures/scene.png".to_owned(),
            sha256: "a".repeat(64),
            duration_us: 60_000_000,
            width: 1920,
            height: 1080,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
            source_path: None,
        });
        composition.image_clips.push(ImageClip {
            clip_id: format!("clip_{}", index + 1),
            asset_id,
            track_id: "track-1".to_owned(),
            start_us: *start,
            duration_us: *duration,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
    }
    composition.stage_world = world.map(|world_id| StageWorldConfig {
        world_id: world_id.to_owned(),
        background_hex: "#101010".to_owned(),
        gradient_hex: None,
        texture_kind: Default::default(),
        texture_opacity: 0.0,
        blend_with_original: 0.0,
        warmth: 0.0,
        contrast: 0.0,
        saturation: 0.0,
        vignette: 0.0,
        grain: 0.0,
    });
    store.studio.save_composition(&composition).expect("save")
}

fn receipt(summary: &str, artifacts: Vec<&str>, metrics: Value, flags: Value) -> Value {
    json!({
        "agentId": "small-agent-v1",
        "summary": summary,
        "artifacts": artifacts,
        "metrics": metrics,
        "flags": flags,
    })
}

fn auto_plan(store: &mut ActivePlannerStore, project_id: &str) {
    store.init_plan(project_id, None).expect("auto plan");
}

#[test]
fn init_plan_auto_compiles_missing_niche_template_creates_19_steps_and_is_idempotent() {
    let (mut store, _root) = isolated();
    let detail = store.init_plan("proj_init", None).expect("init");
    assert_eq!(detail.steps.len(), 19);
    assert_eq!(detail.plan.total_steps, 19);
    // Étape 1 (idea_angle_selection) est une porte humaine : HG-1 ouvre automatiquement la carte ◆.
    assert_eq!(detail.steps[0].status, "waiting_human");
    assert_eq!(detail.plan.status, "waiting_human");
    assert!(detail.steps[0].linked_decision_id.is_some());
    assert_eq!(
        detail.plan.current_step_id.as_deref(),
        Some(detail.steps[0].step_id.as_str())
    );
    assert!(
        detail.steps[1..]
            .iter()
            .all(|step| step.status == "pending")
    );

    let again = store.init_plan("proj_init", None).expect("idempotent");
    assert_eq!(again.plan.plan_id, detail.plan.plan_id);
    assert_eq!(
        again.steps[0].linked_decision_id,
        detail.steps[0].linked_decision_id
    );
    let pending_after_again = store
        .autopilot
        .list_decisions(Some("proj_init"), Some("pending"))
        .expect("pending decisions");
    assert_eq!(pending_after_again.len(), 1);

    let reset = store
        .init_plan(
            "proj_init",
            Some(&json!({ "reset": true, "title": "Nouveau plan" })),
        )
        .expect("reset");
    assert_ne!(reset.plan.plan_id, detail.plan.plan_id);
    assert_eq!(reset.plan.title, "Nouveau plan");
    assert_eq!(reset.steps.len(), 19);
    assert_eq!(reset.steps[0].status, "waiting_human");
    assert!(reset.steps[0].linked_decision_id.is_some());

    store
        .database
        .connection
        .execute(
            "UPDATE active_plans SET status='completed' WHERE project_id='proj_init'",
            [],
        )
        .expect("mark");
    let force_required = store
        .init_plan("proj_init", Some(&json!({ "reset": true })))
        .expect_err("completed plan reset requires forceReset");
    assert_eq!(force_required.code, "force_reset_required");
    let forced = store
        .init_plan(
            "proj_init",
            Some(&json!({ "reset": true, "forceReset": true })),
        )
        .expect("reset");
    assert_eq!(forced.steps.len(), 19);
}

#[test]
fn next_mission_returns_bounded_packet_under_6000_bytes_with_single_niche_skill_and_style_hints() {
    let (mut store, _root) = isolated();
    store
        .forge
        .save_style(
            None,
            &json!({
                "title": "Style archive noir",
                "editorialIdentity": "Archives et mystères",
                "pacingRules": { "maxStaticSpanSec": 3.0, "targetCutIntervalSec": 2.5 },
                "audioSignature": { "targetLufs": -15.0 },
                "visualGrammar": { "defaultWorldId": "noir-archive" },
                "avoidRules": ["Pas de clone", "Pas de zoom gratuit"]
            }),
        )
        .expect("style saved");
    let big = "x".repeat(2500);
    for (slug, phase) in [
        ("idea_angle_selection", "ideation"),
        ("hook_draft", "script"),
        ("audio_lufs_mix", "audio"),
    ] {
        store
            .forge
            .upsert_skill(
                None,
                &json!({
                    "slug": slug,
                    "phase": phase,
                    "title": format!("Skill {slug}"),
                    "objective": "Objectif",
                    "rules": ["Règle"],
                    "parameters": { "blobA": big, "blobB": big },
                    "autoChecks": [check("non_empty_artifact", "exists", json!(true))]
                }),
            )
            .expect("skill saved");
    }
    auto_plan(&mut store, "proj_mission");
    let packet = store.next_mission(Some("proj_mission")).expect("mission");
    let skill = packet.niche_skill.as_ref().expect("skill");
    assert_eq!(skill.slug, "idea_angle_selection");
    assert_eq!(
        packet.style_hints.default_world_id.as_deref(),
        Some("noir-archive")
    );
    assert!(
        packet
            .complete_command_hint
            .starts_with("track-content-desktop active-planner complete")
    );
    assert!(packet.budget_bytes <= 6_000);
    let serialized = serde_json::to_vec(&packet).expect("serialisable");
    assert!(
        serialized.len() <= 6_000,
        "serialized length {}",
        serialized.len()
    );
    assert_eq!(packet.budget_bytes, serialized.len());
    assert_eq!(packet.progress.total_steps, 19);
}

#[test]
fn compiled_voice_step_stays_under_6000_byte_mission_packet_budget() {
    let (mut store, _root) = isolated();
    let template = store
        .forge
        .compile_template(None, None)
        .expect("default template");
    let voice_step = template
        .steps
        .iter()
        .find(|step| step.step_key == "voice_generation_or_import")
        .expect("voice generation step");
    assert!(voice_step.objective.contains("oralAudit"));
    assert!(voice_step.objective.contains("documentary_warm"));

    let detail = store
        .init_plan("proj_voice_budget", None)
        .expect("plan initialised");
    let active_voice_step = detail
        .steps
        .iter()
        .find(|step| step.step_key == "voice_generation_or_import")
        .expect("active voice step");
    store
        .database
        .connection
        .execute(
            "UPDATE active_plans SET current_step_id=?1 WHERE project_id=?2",
            rusqlite::params![active_voice_step.step_id, "proj_voice_budget"],
        )
        .expect("select voice step");
    let packet = store
        .next_mission(Some("proj_voice_budget"))
        .expect("voice mission");
    assert_eq!(
        packet.step.as_ref().map(|step| step.step_key.as_str()),
        Some("voice_generation_or_import")
    );
    assert!(
        packet
            .global_skill_hints
            .iter()
            .any(|hint| hint.id == "human_voice_direction")
    );
    let bytes = serde_json::to_vec(&packet).expect("serialise mission").len();
    assert!(bytes <= 6_000, "compiled voice MissionPacket is {bytes} bytes");
    assert_eq!(packet.budget_bytes, bytes);
}

#[test]
fn complete_step_passes_non_empty_artifact_file_exists_and_min_word_count_and_advances_step() {
    let (mut store, root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_words",
        vec![
            step(
                "write_hook",
                "script",
                None,
                vec![
                    check("non_empty_artifact", "exists", json!(true)),
                    check("file_exists", "exists", json!(true)),
                    check("min_word_count", "gte", json!(20)),
                    check("min_word_count", "gte", json!(100)),
                ],
            ),
            step("write_body", "script", None, Vec::new()),
            step("wrap_up", "delivery", None, Vec::new()),
        ],
    );
    let file = root.join("hook.md");
    std::fs::write(&file, "mot ".repeat(120)).expect("file");
    let report = store
        .complete_step(
            "proj_words",
            "write_hook",
            Some(&receipt(
                "Accroche rédigée et vérifiée.",
                vec![file.to_str().unwrap()],
                json!({}),
                json!({}),
            )),
        )
        .expect("complete");
    assert!(report.passed, "diagnostic: {}", report.diagnostic);
    assert_eq!(report.step.status, "done");
    assert_eq!(
        report.next_step.as_ref().map(|step| step.step_key.as_str()),
        Some("write_body")
    );
    assert_eq!(report.plan.completed_steps, 1);
    let receipts = store
        .list_receipts("proj_words", None, 10)
        .expect("receipts");
    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].outcome, "passed");
    let mission = store.next_mission(Some("proj_words")).expect("mission");
    let previous = mission.previous_step_summary.expect("summary");
    assert_eq!(previous.step_key, "write_hook");
    assert_eq!(previous.artifact_paths.len(), 1);
}

#[test]
fn verifier_checks_real_composition_for_max_static_span_has_world_and_zero_clip_overlap() {
    let (mut store, _root) = isolated();
    register_project(&store, "proj_compo");
    plan_with_steps(
        &mut store,
        "proj_compo",
        vec![step(
            "rough_cut",
            "assembly",
            None,
            vec![
                check("max_static_span_sec", "lte", json!(3.0)),
                check("has_world_applied", "eq", json!("noir_investigation")),
                check("zero_clip_overlap", "exists", json!(true)),
            ],
        )],
    );
    let broken = image_composition(
        &mut store,
        "proj_compo",
        &[(0, 3_000_000), (2_000_000, 3_000_000)],
        None,
        None,
    );
    let report = store
        .complete_step(
            "proj_compo",
            "rough_cut",
            Some(&receipt("Montage brut.", vec![], json!({}), json!({}))),
        )
        .expect("complete");
    assert!(!report.passed);
    assert!(!report.escalated);
    assert!(
        report.diagnostic.contains("clip_1"),
        "{}",
        report.diagnostic
    );
    assert!(
        report.diagnostic.contains("clip_2"),
        "{}",
        report.diagnostic
    );
    assert!(
        report.diagnostic.contains("noir_investigation"),
        "{}",
        report.diagnostic
    );

    image_composition(
        &mut store,
        "proj_compo",
        &[(0, 2_500_000), (2_500_000, 2_500_000)],
        Some("noir_investigation"),
        Some(&broken),
    );
    let report = store
        .complete_step(
            "proj_compo",
            "rough_cut",
            Some(&receipt("Montage corrigé.", vec![], json!({}), json!({}))),
        )
        .expect("complete");
    assert!(report.passed, "diagnostic: {}", report.diagnostic);
}

#[test]
fn verifier_checks_target_lufs_range_min_clip_count_and_custom_receipt_flag() {
    let (mut store, _root) = isolated();
    register_project(&store, "proj_mix");
    plan_with_steps(
        &mut store,
        "proj_mix",
        vec![step(
            "mix_audio",
            "audio",
            None,
            vec![
                check("target_lufs_range", "range", json!([-15.5, -13.5])),
                check("min_clip_count", "gte", json!(2)),
                check(
                    "custom_receipt_flag",
                    "eq",
                    json!({ "key": "briefLocked", "expected": true }),
                ),
            ],
        )],
    );
    image_composition(
        &mut store,
        "proj_mix",
        &[(0, 2_500_000), (2_500_000, 2_500_000)],
        None,
        None,
    );
    let failed = store
        .complete_step(
            "proj_mix",
            "mix_audio",
            Some(&receipt(
                "Mix mesuré.",
                vec![],
                json!({ "measuredLufs": -18.0 }),
                json!({}),
            )),
        )
        .expect("complete");
    assert!(!failed.passed);
    let lufs = failed
        .check_results
        .iter()
        .find(|result| result.kind == "target_lufs_range")
        .expect("lufs result");
    assert!(!lufs.passed);

    let passed = store
        .complete_step(
            "proj_mix",
            "mix_audio",
            Some(&receipt(
                "Mix conforme.",
                vec![],
                json!({ "measuredLufs": -14.2 }),
                json!({ "briefLocked": true }),
            )),
        )
        .expect("complete");
    assert!(passed.passed, "diagnostic: {}", passed.diagnostic);
}

#[test]
fn complete_step_auto_escalates_to_human_decision_after_three_failed_attempts() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_escalate",
        vec![step(
            "write_hook",
            "script",
            None,
            vec![check("non_empty_artifact", "exists", json!(true))],
        )],
    );
    let mut last = None;
    for _ in 0..3 {
        last = Some(
            store
                .complete_step(
                    "proj_escalate",
                    "write_hook",
                    Some(&receipt("", vec![], json!({}), json!({}))),
                )
                .expect("complete"),
        );
    }
    let report = last.expect("third report");
    assert!(!report.passed);
    assert!(report.escalated);
    let decision_id = report.decision_id.clone().expect("decision id");
    assert_eq!(report.step.attempt_count, 3);
    assert_eq!(report.step.status, "waiting_human");
    assert_eq!(report.plan.status, "waiting_human");
    let decisions = store
        .autopilot
        .list_decisions(Some("proj_escalate"), Some("all"))
        .expect("decisions");
    let card = decisions
        .iter()
        .find(|decision| decision.decision_id == decision_id)
        .expect("card");
    assert!(card.blocking);
    assert_eq!(card.status, "pending");
}

#[test]
fn resolving_human_decision_auto_resyncs_step_back_to_active_and_resets_attempts() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_resync",
        vec![step(
            "write_hook",
            "script",
            Some("review_segment"),
            vec![
                check("non_empty_artifact", "exists", json!(true)),
                check("human_decision_resolved", "eq", json!(true)),
            ],
        )],
    );
    // HG-1 auto-ouvre la carte initiale : on la valide d'abord pour passer à la phase d'exécution.
    let initial_packet = store.next_mission(Some("proj_resync")).expect("initial mission");
    let initial_decision_id = initial_packet
        .pending_human_decisions
        .first()
        .expect("initial auto-opened decision")
        .decision_id
        .clone();
    store
        .autopilot
        .resolve_decision(
            &initial_decision_id,
            &json!({ "responseText": "Porte initiale validée" }),
        )
        .expect("initial resolved");

    let mut decision_id = None;
    for _ in 0..3 {
        let report = store
            .complete_step(
                "proj_resync",
                "write_hook",
                Some(&receipt("", vec![], json!({}), json!({}))),
            )
            .expect("complete");
        if report.escalated {
            decision_id = report.decision_id;
        }
    }
    let decision_id = decision_id.expect("escalated");
    store
        .autopilot
        .resolve_decision(
            &decision_id,
            &json!({ "responseText": "Validé par l'humain" }),
        )
        .expect("resolved");
    let packet = store.next_mission(Some("proj_resync")).expect("mission");
    let step_view = packet.step.expect("step");
    assert_eq!(step_view.status, "active");
    assert_eq!(step_view.attempt_count, 0);
    let report = store
        .complete_step(
            "proj_resync",
            "write_hook",
            Some(&receipt(
                "Accroche validée par l'humain.",
                vec![],
                json!({}),
                json!({}),
            )),
        )
        .expect("complete");
    assert!(report.passed, "diagnostic: {}", report.diagnostic);
}

#[test]
fn block_step_with_request_decision_creates_autopilot_card_and_pauses_without_decision() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_block",
        vec![
            step("write_hook", "script", None, Vec::new()),
            step("write_body", "script", None, Vec::new()),
        ],
    );
    let with_decision = store
        .block_step(
            "proj_block",
            "write_hook",
            Some(&json!({
                "reason": "Besoin d'un arbitrage éditorial.",
                "requestDecision": true,
                "decision": {
                    "kind": "choice",
                    "title": "Quel angle ?",
                    "prompt": "Choisissez un angle.",
                    "options": [
                        { "id": "angle_a", "label": "Angle A" },
                        { "id": "angle_b", "label": "Angle B" }
                    ]
                }
            })),
        )
        .expect("block");
    assert!(with_decision.escalated);
    assert!(with_decision.decision_id.is_some());
    assert_eq!(with_decision.step.status, "waiting_human");
    assert_eq!(with_decision.plan.status, "waiting_human");

    plan_with_steps(
        &mut store,
        "proj_block_paused",
        vec![
            step("write_hook", "script", None, Vec::new()),
            step("write_body", "script", None, Vec::new()),
        ],
    );
    let paused = store
        .block_step(
            "proj_block_paused",
            "write_hook",
            Some(&json!({ "reason": "Média manquant.", "requestDecision": false })),
        )
        .expect("block");
    assert!(!paused.escalated);
    assert!(paused.decision_id.is_none());
    assert_eq!(paused.step.status, "blocked");
    assert_eq!(paused.plan.status, "paused");
}

#[test]
fn insert_step_reorders_subsequent_steps_and_enforces_40_step_cap() {
    let (mut store, _root) = isolated();
    auto_plan(&mut store, "proj_insert");
    let detail = store
        .insert_step(
            "proj_insert",
            Some(&json!({
                "afterStepKey": "idea_angle_selection",
                "stepKey": "fix_angle",
                "phase": "ideation",
                "title": "Corriger l'angle",
                "objective": "Réparer l'angle refusé.",
                "autoChecks": [check("non_empty_artifact", "exists", json!(true))]
            })),
        )
        .expect("insert");
    assert_eq!(detail.steps.len(), 20);
    let orders: Vec<u32> = detail.steps.iter().map(|step| step.order_index).collect();
    assert_eq!(orders, (1..=20).collect::<Vec<u32>>());
    assert_eq!(detail.steps[1].step_key, "fix_angle");
    assert_eq!(detail.plan.total_steps, 20);

    let duplicate = store
        .insert_step(
            "proj_insert",
            Some(&json!({
                "stepKey": "fix_angle",
                "phase": "ideation",
                "title": "Doublon"
            })),
        )
        .expect_err("duplicate key rejected");
    assert_eq!(duplicate.code, "duplicate_step_key");

    let mut index = 0;
    while store
        .plan_for_project("proj_insert")
        .expect("plan")
        .expect("plan exists")
        .total_steps
        < 40
    {
        index += 1;
        store
            .insert_step(
                "proj_insert",
                Some(&json!({
                    "stepKey": format!("extra_{index}"),
                    "phase": "script",
                    "title": format!("Extra {index}")
                })),
            )
            .expect("insert");
    }
    let capped = store
        .insert_step(
            "proj_insert",
            Some(&json!({ "stepKey": "extra_over", "phase": "script", "title": "Trop" })),
        )
        .expect_err("cap enforced");
    assert_eq!(capped.code, "plan_step_limit_reached");
}

#[test]
fn skip_step_advances_optional_step_but_blocks_unresolved_human_gate() {
    let (mut store, _root) = isolated();
    auto_plan(&mut store, "proj_skip");
    let gated = store
        .skip_step("proj_skip", "idea_angle_selection", Some("hors sujet"))
        .expect_err("gate blocks skip");
    assert_eq!(gated.code, "human_gate_required");
    let detail = store
        .skip_step("proj_skip", "project_brief_lock", Some("déjà couvert"))
        .expect("skip");
    let skipped = detail
        .steps
        .iter()
        .find(|step| step.step_key == "project_brief_lock")
        .expect("skipped step");
    assert_eq!(skipped.status, "skipped");
    assert_eq!(detail.plan.completed_steps, 1);
    assert_eq!(
        detail.plan.current_step_id.as_deref(),
        Some(detail.steps[0].step_id.as_str())
    );
}

#[test]
fn active_planner_enforces_channel_isolation_and_account_pin_lock() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_scope",
        vec![step("write_hook", "script", None, Vec::new())],
    );
    let other = store
        .hub
        .create_channel(&json!({ "name": "Niche B" }), true)
        .expect("channel");
    let mismatch = store.show_plan("proj_scope").expect_err("scope mismatch");
    assert_eq!(mismatch.code, "project_scope_mismatch");
    let plans = store.list_plans(None, None).expect("plans");
    assert!(plans.is_empty());

    store
        .database
        .connection
        .execute(
            "INSERT OR REPLACE INTO app_settings(setting_key,value_json,updated_at_ms)
             VALUES('workspace.session_locked','\"true\"',1)",
            [],
        )
        .expect("lock");
    let locked = store
        .init_plan("proj_scope", None)
        .expect_err("locked account");
    assert_eq!(locked.code, "account_locked");
    for error in [
        store
            .complete_step("proj_scope", "write_hook", Some(&json!({})))
            .expect_err("complete is locked"),
        store
            .block_step(
                "proj_scope",
                "write_hook",
                Some(&json!({ "reason": "Verrouillé" })),
            )
            .expect_err("block is locked"),
        store
            .insert_step(
                "proj_scope",
                Some(&json!({
                    "stepKey": "locked_insert",
                    "phase": "script",
                    "title": "Insertion"
                })),
            )
            .expect_err("insert is locked"),
        store
            .skip_step("proj_scope", "write_hook", Some("Verrouillé"))
            .expect_err("skip is locked"),
        store
            .sync_decisions_for_project("proj_scope")
            .expect_err("decision synchronization is locked"),
    ] {
        assert_eq!(error.code, "account_locked");
    }
    store
        .database
        .connection
        .execute(
            "INSERT OR REPLACE INTO app_settings(setting_key,value_json,updated_at_ms)
             VALUES('workspace.session_locked','\"false\"',2)",
            [],
        )
        .expect("unlock");
    store
        .hub
        .activate_channel(&other.channel_id)
        .expect("restore");
}

#[test]
fn status_returns_none_active_plan_when_project_has_no_plan_yet() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_scope",
        vec![step("write_hook", "script", None, Vec::new())],
    );
    let summary = store.status(Some("proj_inexistant")).expect("status");
    assert!(summary.active_plan.is_none());
    assert_eq!(summary.plan_count, 1);

    store
        .hub
        .create_channel(&json!({ "name": "Niche B" }), true)
        .expect("channel");
    let mismatch = store
        .status(Some("proj_scope"))
        .expect_err("scope mismatch");
    assert_eq!(mismatch.code, "project_scope_mismatch");
    let other = store.status(Some("proj_inexistant")).expect("status");
    assert!(other.active_plan.is_none());
}

#[test]
fn show_plan_and_next_mission_remain_readable_when_account_locked_and_report_sync_changed() {
    let (mut store, _root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_sync",
        vec![step(
            "write_hook",
            "script",
            None,
            vec![check("non_empty_artifact", "exists", json!(true))],
        )],
    );
    let (_, synced) = store.show_plan_with_sync("proj_sync").expect("show");
    assert!(!synced);

    let mut decision_id = None;
    for _ in 0..3 {
        let report = store
            .complete_step(
                "proj_sync",
                "write_hook",
                Some(&receipt("", vec![], json!({}), json!({}))),
            )
            .expect("complete");
        if report.escalated {
            decision_id = report.decision_id;
        }
    }
    let decision_id = decision_id.expect("escalated");
    store
        .autopilot
        .resolve_decision(&decision_id, &json!({ "responseText": "Validé" }))
        .expect("resolved");
    let (detail, synced) = store.show_plan_with_sync("proj_sync").expect("show");
    assert!(synced);
    assert_eq!(detail.plan.status, "active");

    store
        .database
        .connection
        .execute(
            "INSERT OR REPLACE INTO app_settings(setting_key,value_json,updated_at_ms)
             VALUES('workspace.session_locked','\"true\"',3)",
            [],
        )
        .expect("lock");
    let (detail, synced) = store.show_plan_with_sync("proj_sync").expect("locked show");
    assert!(!synced);
    assert_eq!(detail.steps.len(), 3);
    let (packet, synced) = store
        .next_mission_with_sync(Some("proj_sync"))
        .expect("locked next");
    assert!(!synced);
    assert_eq!(packet.project_id, "proj_sync");
}

#[test]
fn small_agent_loop_completes_custom_multi_step_plan_and_validates_all_four_v1_schemas() {
    let (mut store, _root) = isolated();
    store
        .forge
        .compile_template(
            None,
            Some(&json!({
                "mode": "custom",
                "title": "Gabarit petit agent",
                "steps": [
                    step("draft_hook", "script", None, vec![check("non_empty_artifact", "exists", json!(true))]),
                    step("approve_hook", "script", Some("choice"), vec![
                        check("non_empty_artifact", "exists", json!(true)),
                        check("human_decision_resolved", "eq", json!(true))
                    ]),
                    step("draft_body", "script", None, vec![check("min_word_count", "gte", json!(5))]),
                    step("ship", "delivery", None, Vec::new())
                ]
            })),
        )
        .expect("template");
    store
        .init_plan("proj_loop", Some(&json!({ "maxAttemptsPerStep": 1 })))
        .expect("plan");

    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 30, "boucle d'agent non terminée");
        let packet = store.next_mission(Some("proj_loop")).expect("mission");
        if packet.plan_status == "waiting_human" {
            let decision = packet
                .pending_human_decisions
                .first()
                .expect("decision")
                .decision_id
                .clone();
            store
                .autopilot
                .resolve_decision(
                    &decision,
                    &json!({ "responseText": "Validé", "outcome": "approved" }),
                )
                .expect("resolved");
            continue;
        }
        if packet.plan_status == "completed" {
            break;
        }
        let step_view = packet.step.expect("step");
        let summary = format!(
            "Étape {} produite et consolidée proprement pour la niche.",
            step_view.step_key
        );
        store
            .complete_step(
                "proj_loop",
                &step_view.step_key,
                Some(&json!({ "agentId": "small-agent-v1", "summary": summary })),
            )
            .expect("complete");
    }
    let detail = store.show_plan("proj_loop").expect("show");
    assert_eq!(detail.plan.status, "completed");
    assert_eq!(detail.plan.completed_steps, 4);

    for (name, valid, invalid) in [
        (
            "active-planner-init-request.v1.schema.json",
            json!({ "title": "Angle", "reset": true, "maxAttemptsPerStep": 2 }),
            json!({ "reset": "oui" }),
        ),
        (
            "active-planner-complete-request.v1.schema.json",
            json!({
                "agentId": "small-agent-v1",
                "summary": "Montage brut assemblé.",
                "artifacts": ["docs/scripts/hook.md"],
                "metrics": { "measuredLufs": -14.2 },
                "flags": { "briefLocked": true }
            }),
            json!({ "artifacts": ["ok"], "unexpected": 1 }),
        ),
        (
            "active-planner-block-request.v1.schema.json",
            json!({ "reason": "Média manquant.", "requestDecision": true }),
            json!({ "reason": "" }),
        ),
        (
            "active-planner-insert-step-request.v1.schema.json",
            json!({
                "stepKey": "fix_hook",
                "phase": "script",
                "title": "Corriger",
                "autoChecks": [check("min_word_count", "gte", json!(100))]
            }),
            json!({ "stepKey": "fix_hook", "phase": "inconnue", "title": "Corriger" }),
        ),
    ] {
        let path = crate::workspace_root().join("schemas").join(name);
        let schema: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
        let validator = jsonschema::validator_for(&schema).expect("schema");
        assert!(
            validator.is_valid(&valid),
            "{name} doit accepter le payload valide"
        );
        assert!(
            !validator.is_valid(&invalid),
            "{name} doit refuser le payload invalide"
        );
    }
}

#[test]
fn sync_stage_from_planner_updates_autopilot_run_on_advance_and_block() {
    let (mut store, root) = isolated();
    plan_with_steps(
        &mut store,
        "proj-sync",
        vec![
            step("step_ideation", "ideation", None, Vec::new()),
            step("step_audit", "benchmark_audit", None, Vec::new()),
        ],
    );

    let report = store
        .complete_step(
            "proj-sync",
            "step_ideation",
            Some(&receipt("Idéation terminée", vec![], json!({}), json!({}))),
        )
        .expect("complete ideation step");
    assert!(report.passed);

    let run_after_advance = store
        .autopilot
        .status(Some("proj-sync"))
        .expect("status after advance")
        .active_run
        .expect("run exists after advance");
    assert_eq!(run_after_advance.current_stage, "benchmark_audit");
    assert_eq!(run_after_advance.status, "running");

    store
        .block_step(
            "proj-sync",
            "step_audit",
            Some(&json!({
                "reason": "Validation humaine requise sur l'audit",
                "requestDecision": true
            })),
        )
        .expect("block audit step");

    let run_after_block = store
        .autopilot
        .status(Some("proj-sync"))
        .expect("status after block")
        .active_run
        .expect("run exists after block");
    assert_eq!(run_after_block.current_stage, "benchmark_audit");
    assert_eq!(run_after_block.status, "waiting_human");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn max_static_span_merges_identical_asset_split_and_ignores_hidden_tracks() {
    use crate::editing_studio::Composition;

    let mut comp = Composition::blank("proj_split", "Split Test");
    comp.tracks = serde_json::from_value(json!([
        { "track_id": "t_vis", "name": "Visuals", "kind": "video", "visible": true, "muted": false, "locked": false },
        { "track_id": "t_script", "name": "Script", "kind": "text", "visible": false, "muted": false, "locked": false }
    ])).expect("tracks");
    comp.assets = serde_json::from_value(json!([
        { "asset_id": "same_img", "kind": "image", "name": "Same", "path": "captures/same.png", "sha256": "a".repeat(64), "duration_us": 10_000_000, "width": 1920, "height": 1080, "fps_num": 0, "fps_den": 1, "has_audio": false, "volume": 1.0 }
    ])).expect("assets");
    comp.image_clips = serde_json::from_value(json!([
        { "clip_id": "img_1", "track_id": "t_vis", "asset_id": "same_img", "start_us": 0, "duration_us": 3_000_000 },
        { "clip_id": "img_2", "track_id": "t_vis", "asset_id": "same_img", "start_us": 3_000_000, "duration_us": 3_000_000 }
    ])).expect("image_clips");
    comp.text_clips = serde_json::from_value(json!([
        { "clip_id": "txt_hidden", "track_id": "t_script", "text": "Hidden", "start_us": 2_000_000, "duration_us": 2_000_000, "font_size_px": 48.0, "color_hex": "#FFFFFF", "x_percent": 50.0, "y_percent": 50.0, "alignment": "center", "bold": false }
    ])).expect("text_clips");

    assert_eq!(super::verifier::composition::max_static_span_sec(&comp), Some(6.0));

    comp.keyframes = serde_json::from_value(json!([
        { "keyframe_id": "kf1", "clip_id": "img_2", "property": "scale_x", "frame": 0, "value": 1.0 },
        { "keyframe_id": "kf2", "clip_id": "img_2", "property": "scale_x", "frame": 90, "value": 1.15 }
    ])).expect("keyframes");
    let span_after = super::verifier::composition::max_static_span_sec(&comp).unwrap();
    assert!(span_after <= 3.0, "expected <= 3.0, got {span_after}");
}

#[test]
fn new_quality_checks_verify_distinct_assets_motion_audio_and_contact_sheet() {
    use crate::editing_studio::Composition;

    let (mut store, root) = isolated();
    let img_path = root.join("scene1.png");
    std::fs::write(&img_path, b"png").expect("write dummy png");

    let mut comp = Composition::blank("proj_qc", "QC Test");
    register_project(&store, "proj_qc");
    comp.tracks = serde_json::from_value(json!([
        { "track_id": "t_vis", "name": "Visuals", "kind": "video", "visible": true, "muted": false, "locked": false },
        { "track_id": "t_aud1", "name": "Voice", "kind": "audio", "visible": true, "muted": false, "locked": false },
        { "track_id": "t_aud2", "name": "Music", "kind": "audio", "visible": true, "muted": false, "locked": false }
    ])).expect("tracks");
    comp.assets = serde_json::from_value(json!([
        { "asset_id": "a1", "kind": "image", "name": "S1", "path": img_path.to_string_lossy(), "sha256": "a".repeat(64), "duration_us": 5_000_000, "width": 1920, "height": 1080, "fps_num": 0, "fps_den": 1, "has_audio": false, "volume": 1.0 },
        { "asset_id": "a_aud", "kind": "audio", "name": "A1", "path": img_path.to_string_lossy(), "sha256": "b".repeat(64), "duration_us": 5_000_000, "width": 0, "height": 0, "fps_num": 0, "fps_den": 1, "has_audio": true, "volume": 1.0 }
    ])).expect("assets");
    comp.image_clips = serde_json::from_value(json!([
        { "clip_id": "c1", "track_id": "t_vis", "asset_id": "a1", "start_us": 0, "duration_us": 5_000_000 }
    ])).expect("image_clips");
    comp.keyframes = serde_json::from_value(json!([
        { "keyframe_id": "kf1", "clip_id": "c1", "property": "scale_x", "frame": 0, "value": 1.0 },
        { "keyframe_id": "kf2", "clip_id": "c1", "property": "scale_x", "frame": 60, "value": 1.1 }
    ])).expect("keyframes");
    comp.audio_clips = serde_json::from_value(json!([
        { "clip_id": "ac1", "track_id": "t_aud1", "asset_id": "a_aud", "kind": "voiceover", "start_us": 0, "duration_us": 5_000_000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0 },
        { "clip_id": "ac2", "track_id": "t_aud2", "asset_id": "a_aud", "kind": "music", "start_us": 0, "duration_us": 5_000_000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0 }
    ])).expect("audio_clips");
    store.studio.save_composition(&comp).expect("save comp");

    assert_eq!(super::verifier::composition::distinct_visual_assets_count(&comp), 1);
    assert_eq!(super::verifier::composition::motion_animations_count(&comp), 1);
    assert_eq!(super::verifier::composition::audio_layers_count(&comp), 2);
    let (clean, _) = super::verifier::composition::audit_composition_visual_frames(&comp, 6);
    assert!(clean);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn skip_step_rejects_mandatory_step_without_human_decision_and_complete_enforces_order() {
    let (mut store, root) = isolated();
    register_project(&store, "proj_order");
    plan_with_steps(
        &mut store,
        "proj_order",
        vec![
            step("step_one", "ideation", None, vec![check("max_static_span_sec", "lte", json!(4.0))]),
            step("step_two", "ideation", None, vec![]),
        ],
    );

    let skip_err = store
        .skip_step("proj_order", "step_one", Some("Raison suffisamment longue pour le test"))
        .expect_err("mandatory step cannot be skipped");
    assert_eq!(skip_err.code, "mandatory_step_cannot_be_skipped");

    let order_err = store
        .complete_step(
            "proj_order",
            "step_two",
            Some(&receipt("Done", vec![], json!({}), json!({}))),
        )
        .expect_err("cannot complete future pending step");
    assert_eq!(order_err.code, "step_out_of_order");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn complete_step_onto_human_gate_auto_creates_linked_decision_and_sets_waiting_human() {
    let (mut store, root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_hg1_complete",
        vec![
            step("pacing_self_audit", "benchmark_audit", None, Vec::new()),
            step("human_segment_review", "benchmark_audit", Some("review_segment"), Vec::new()),
            step("final_export_and_archive", "delivery", Some("unlock_gate"), Vec::new()),
        ],
    );

    let report = store
        .complete_step(
            "proj_hg1_complete",
            "pacing_self_audit",
            Some(&receipt("Audit rythme ok.", vec![], json!({}), json!({}))),
        )
        .expect("complete step");
    assert!(report.passed);
    assert!(report.escalated);
    let decision_id = report.decision_id.clone().expect("auto-opened decision id");
    assert_eq!(report.plan.status, "waiting_human");
    let next_step = report.next_step.as_ref().expect("next step");
    assert_eq!(next_step.step_key, "human_segment_review");
    assert_eq!(next_step.status, "waiting_human");
    assert_eq!(next_step.linked_decision_id.as_deref(), Some(decision_id.as_str()));

    let pending = store
        .autopilot
        .list_decisions(Some("proj_hg1_complete"), Some("pending"))
        .expect("pending decisions");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].decision_id, decision_id);
    assert_eq!(pending[0].target_studio_view, "montage_video");
    assert_eq!(pending[0].target_timecode_sec, Some(0.0));
    assert!(pending[0].blocking);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn block_step_on_auto_created_gate_updates_existing_card_without_duplicate() {
    let (mut store, root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_hg1_enrich",
        vec![
            step("thumbnail_variants_creation", "delivery", Some("choice"), Vec::new()),
            step("final_export_and_archive", "delivery", None, Vec::new()),
        ],
    );

    let initial = store.show_plan("proj_hg1_enrich").expect("show");
    let initial_id = initial.steps[0]
        .linked_decision_id
        .clone()
        .expect("auto-created decision");
    let initial_cards = store
        .autopilot
        .list_decisions(Some("proj_hg1_enrich"), Some("pending"))
        .expect("pending before");
    assert_eq!(initial_cards.len(), 1);
    // Zéro option factice à l'ouverture automatique avant enrichissement agent.
    assert_eq!(initial_cards[0].kind, "review_segment");
    assert!(initial_cards[0].options.is_empty());
    assert_eq!(initial_cards[0].target_studio_view, "frame_review");

    // L'agent enrichit la carte existante avec les 3 vraies variantes de miniatures.
    let enriched = store
        .block_step(
            "proj_hg1_enrich",
            "thumbnail_variants_creation",
            Some(&json!({
                "reason": "Choisis la miniature finale parmi les 3 variantes générées.",
                "agentId": "thumb-agent",
                "requestDecision": true,
                "decision": {
                    "kind": "choice",
                    "title": "Choix de miniature EP01",
                    "prompt": "Sélectionne la variante retenue.",
                    "options": [
                        { "id": "thumb_a", "label": "LE VRAI PRIX" },
                        { "id": "thumb_b", "label": "16 $ PIÈGE ?" },
                        { "id": "thumb_c", "label": "10 000 UNITÉS" }
                    ]
                }
            })),
        )
        .expect("enrich via block_step");
    assert_eq!(enriched.decision_id.as_deref(), Some(initial_id.as_str()));

    let after_cards = store
        .autopilot
        .list_decisions(Some("proj_hg1_enrich"), Some("pending"))
        .expect("pending after");
    assert_eq!(after_cards.len(), 1, "aucun doublon ne doit être créé");
    assert_eq!(after_cards[0].decision_id, initial_id);
    assert_eq!(after_cards[0].kind, "choice");
    assert_eq!(after_cards[0].title, "Choix de miniature EP01");
    assert_eq!(after_cards[0].options.len(), 3);
    assert_eq!(after_cards[0].target_studio_view, "frame_review");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn show_plan_with_sync_self_heals_orphan_active_human_gate() {
    let (mut store, root) = isolated();
    plan_with_steps(
        &mut store,
        "proj_hg1_orphan",
        vec![
            step("pacing_self_audit", "benchmark_audit", None, Vec::new()),
            step("human_segment_review", "benchmark_audit", Some("review_segment"), Vec::new()),
            step("final_export_and_archive", "delivery", None, Vec::new()),
        ],
    );
    let initial = store.show_plan("proj_hg1_orphan").expect("initial");
    let gate_step_id = initial.steps[1].step_id.clone();

    // Simule exactement l'état hérité d'EP01 BenchLab étape 16 : porte humaine active sans carte ◆.
    store
        .database
        .connection
        .execute(
            "UPDATE active_plan_steps SET status='done' WHERE step_id=?1",
            [&initial.steps[0].step_id],
        )
        .expect("done step 0");
    store
        .database
        .connection
        .execute(
            "UPDATE active_plan_steps SET status='active', linked_decision_id=NULL WHERE step_id=?1",
            [&gate_step_id],
        )
        .expect("orphan gate step 1");
    store
        .database
        .connection
        .execute(
            "UPDATE active_plans SET status='active', current_step_id=?1 WHERE plan_id=?2",
            rusqlite::params![gate_step_id, initial.plan.plan_id],
        )
        .expect("set plan active on orphan gate");

    let (healed, synced) = store
        .show_plan_with_sync("proj_hg1_orphan")
        .expect("self-heal");
    assert!(synced, "l'auto-réparation doit signaler une écriture");
    assert_eq!(healed.plan.status, "waiting_human");
    let healed_step = healed
        .steps
        .iter()
        .find(|s| s.step_id == gate_step_id)
        .expect("healed step");
    assert_eq!(healed_step.status, "waiting_human");
    let decision_id = healed_step
        .linked_decision_id
        .as_deref()
        .expect("healed linked_decision_id");

    let pending = store
        .autopilot
        .list_decisions(Some("proj_hg1_orphan"), Some("pending"))
        .expect("pending");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].decision_id, decision_id);
    assert_eq!(pending[0].target_studio_view, "montage_video");
    assert_eq!(pending[0].target_timecode_sec, Some(0.0));

    // Un second appel doit être strictement idempotent (synced == false, toujours 1 seule carte).
    let (_, synced_again) = store
        .show_plan_with_sync("proj_hg1_orphan")
        .expect("idempotent second sync");
    assert!(!synced_again);
    assert_eq!(
        store
            .autopilot
            .list_decisions(Some("proj_hg1_orphan"), Some("pending"))
            .expect("pending again")
            .len(),
        1
    );

    let _ = std::fs::remove_dir_all(root);
}
