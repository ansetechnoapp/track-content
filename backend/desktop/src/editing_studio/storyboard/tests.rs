use super::check::{
    StoryboardCheckOptions, StoryboardGateMode, detect_montage_drift, evaluate_storyboard,
    evaluate_storyboard_with_options,
};
use super::sheet::{
    SHEET_LABEL_HEIGHT_PX, build_animatic_plan, ensure_plan_composite_preview,
    render_storyboard_sheets,
};
use super::store::{NewStoryboardComment, StoryboardStore};
use super::transfer_guard::enforce_storyboard_transfer_guards_with_store;
use super::{
    StoryboardAnchor, StoryboardKeyframeSpec, StoryboardPlanMetaInput, StoryboardVideoOverlaySpec,
    StoryboardWordRange, compute_plans_aggregate_hash, derive_plans_from_document, summarize_acts,
};
use crate::editing_studio::{
    Composition, CompositionAsset, CompositionAssetKind, ImageClip, ScriptVisualDocument,
    ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    VisualBeatRole, VisualDecision, VisualTargetMedium, VisualTimingBasis,
};
use std::collections::HashSet;
use uuid::Uuid;

fn temp_store() -> (StoryboardStore, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("tc-storyboard-test-{}", Uuid::new_v4()));
    let store = StoryboardStore::open_at(&root).expect("isolated storyboard store opens");
    (store, root)
}

fn sample_document() -> ScriptVisualDocument {
    let mut doc = ScriptVisualDocument::new_for_composition("proj-sb", Some("comp-1"));
    for i in 0..4 {
        doc.passages.push(ScriptVisualPassage {
            passage_id: format!("p-{}", i + 1),
            start_char: i * 30,
            end_char: (i + 1) * 30,
            text: format!("Phrase narrée numéro {} sur la machine EUV.", i + 1),
            meaning: format!("Point clé {}", i + 1),
            intent: format!("Expliquer étape {}", i + 1),
            act_id: if i < 2 { "act-1" } else { "act-2" }.to_owned(),
            act_label: if i < 2 { "Acte 1" } else { "Acte 2" }.to_owned(),
            visual_role: VisualBeatRole::SchemaMotion,
            target_medium: VisualTargetMedium::MotionGraphic,
            recommended_skill: if i % 2 == 0 {
                "data_chart_reveal"
            } else {
                "workflow_pipeline_flow"
            }
            .to_owned(),
            visual_brief: "Zoom progressif".to_owned(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some((i as i64) * 4_000_000),
            end_us: Some(((i + 1) as i64) * 4_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        });
    }
    doc
}

#[test]
fn agent_cannot_self_approve_and_fingerprint_invalidates_only_modified_plan() {
    let (mut store, root) = temp_store();
    let doc = sample_document();
    let plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
    assert_eq!(plans.len(), 4);

    let err = store
        .record_verdict(
            "proj-sb",
            "comp-1",
            &plans[0].plan_id,
            "agent",
            "approved",
            &plans[0].fingerprint,
            "",
        )
        .unwrap_err();
    assert!(err.contains("ne peut pas approuver"));

    store
        .record_verdict(
            "proj-sb",
            "comp-1",
            &plans[0].plan_id,
            "human",
            "approved",
            &plans[0].fingerprint,
            "",
        )
        .unwrap();
    store
        .record_verdict(
            "proj-sb",
            "comp-1",
            &plans[1].plan_id,
            "human",
            "approved",
            &plans[1].fingerprint,
            "",
        )
        .unwrap();

    let updated_meta = vec![
        StoryboardPlanMetaInput {
            plan_id: plans[0].plan_id.clone(),
            sequence: 1,
            act_id: "act-1".to_owned(),
            act_label: "Acte 1".to_owned(),
            passage_ids: vec!["p-1".to_owned()],
            intent: "Nouvelle intention modifiée".to_owned(),
            target_medium: "video_clip".to_owned(),
            ..Default::default()
        },
        StoryboardPlanMetaInput {
            plan_id: plans[1].plan_id.clone(),
            sequence: 2,
            act_id: "act-1".to_owned(),
            act_label: "Acte 1".to_owned(),
            passage_ids: vec!["p-2".to_owned()],
            intent: plans[1].intent.clone(),
            focus: plans[1].focus.clone(),
            motion_note: plans[1].motion_note.clone(),
            format_id: plans[1].format_id.clone(),
            target_medium: plans[1].target_medium.clone(),
            ..Default::default()
        },
    ];
    store.upsert_plans("proj-sb", "comp-1", &updated_meta).unwrap();
    let verdicts = store.list_verdicts("proj-sb", "comp-1").unwrap();
    let refreshed = derive_plans_from_document(
        &doc,
        None,
        &updated_meta,
        &verdicts,
        &[],
        &HashSet::new(),
    );
    assert!(!refreshed[0].human_approved, "modified plan must lose approval");
    assert!(refreshed[1].human_approved, "untouched plan must keep approval");

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn agent_audited_verdict_is_invalidated_when_plan_fingerprint_changes() {
    let (mut store, root) = temp_store();
    let doc = sample_document();
    let plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
    store
        .record_verdict(
            "proj-sb",
            "comp-1",
            &plans[0].plan_id,
            "agent",
            "agent_audited",
            &plans[0].fingerprint,
            "Muet:OK",
        )
        .unwrap();
    let verdicts = store.list_verdicts("proj-sb", "comp-1").unwrap();
    let audited = derive_plans_from_document(&doc, None, &[], &verdicts, &[], &HashSet::new());
    assert_eq!(audited[0].approval_status, "agent_audited");

    let modified = vec![StoryboardPlanMetaInput {
        plan_id: plans[0].plan_id.clone(),
        sequence: 1,
        act_id: "act-1".to_owned(),
        act_label: "Acte 1".to_owned(),
        passage_ids: vec!["p-1".to_owned()],
        intent: "Intention remaniée après audit".to_owned(),
        target_medium: "motion_graphic".to_owned(),
        ..Default::default()
    }];
    let stale = derive_plans_from_document(&doc, None, &modified, &verdicts, &[], &HashSet::new());
    assert_eq!(
        stale[0].approval_status, "unreviewed",
        "modifying a plan must invalidate stale agent_audited verdict"
    );

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn scoped_comment_lifecycle_supports_claim_submit_rework_accept_reopen_dismiss() {
    let (mut store, root) = temp_store();
    let comment = store
        .add_comment(&NewStoryboardComment {
            project_id: "proj-sb".to_owned(),
            composition_id: "comp-1".to_owned(),
            scope_kind: "region".to_owned(),
            target_ids: vec!["plan-001".to_owned()],
            act_id: Some("act-1".to_owned()),
            plan_id: Some("plan-001".to_owned()),
            kind: "correct".to_owned(),
            body: "Texte trop petit dans ce coin".to_owned(),
            anchor: Some(StoryboardAnchor {
                kind: "region".to_owned(),
                x: Some(0.1),
                y: Some(0.2),
                width: Some(0.4),
                height: Some(0.3),
            }),
            word_range: Some(StoryboardWordRange {
                start_char: Some(0),
                end_char: Some(10),
                start_us: Some(0),
                end_us: Some(1_000_000),
                text: "Phrase".to_owned(),
            }),
            before_fingerprint: Some("fp-before".to_owned()),
        })
        .unwrap();
    assert_eq!(comment.status, "pending");

    let claimed = store
        .claim_next_comment("proj-sb", "comp-1", "agent-1")
        .unwrap()
        .expect("claimed");
    assert_eq!(claimed.status, "in_progress");

    let submitted = store
        .submit_correction(
            "proj-sb",
            &comment.comment_id,
            "agent-1",
            "Police agrandie à 48px",
            Some("fp-after"),
        )
        .unwrap();
    assert_eq!(submitted.status, "to_verify");

    let reworked = store
        .request_rework("proj-sb", &comment.comment_id, "Encore un peu plus contrasté")
        .unwrap();
    assert_eq!(reworked.status, "pending");
    assert_eq!(reworked.revision, 2);

    store
        .submit_correction(
            "proj-sb",
            &comment.comment_id,
            "agent-1",
            "Contraste augmenté",
            Some("fp-after-2"),
        )
        .unwrap();
    let accepted = store.accept_correction("proj-sb", &comment.comment_id).unwrap();
    assert_eq!(accepted.status, "resolved");

    let reopened = store.reopen_comment("proj-sb", &comment.comment_id).unwrap();
    assert_eq!(reopened.status, "pending");

    let dismissed = store.dismiss_comment("proj-sb", &comment.comment_id).unwrap();
    assert_eq!(dismissed.status, "dismissed");

    let events = store.list_events_after("proj-sb", "comp-1", 0, 50).unwrap();
    assert!(events.len() >= 6);
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn more_than_12_keyframes_aroll_overlay_working_card_blocker_and_sheets() {
    let (mut store, root) = temp_store();
    let doc = sample_document();

    let keyframes: Vec<StoryboardKeyframeSpec> = (1..=16)
        .map(|i| StoryboardKeyframeSpec {
            index: i,
            time_offset_ms: u64::from(i) * 250,
            label: format!("Temps visuel {i}"),
            caption: format!("Sous-étape {i}"),
            image_path: String::new(),
            source_kind: "video_frame".to_owned(),
            overlay_note: "Punch-in progressif".to_owned(),
        })
        .collect();

    let meta = vec![
        StoryboardPlanMetaInput {
            plan_id: "plan-aroll".to_owned(),
            sequence: 1,
            act_id: "act-1".to_owned(),
            act_label: "Acte 1".to_owned(),
            passage_ids: vec!["p-1".to_owned(), "p-2".to_owned()],
            title: "Intro A-roll habillée".to_owned(),
            format_id: "aroll_punch_in".to_owned(),
            target_medium: "video_clip".to_owned(),
            intent: "Accroche directe face caméra".to_owned(),
            focus: "Regard + chiffre 13,5 nm".to_owned(),
            on_screen_text: "13,5 NM".to_owned(),
            motion_note: "Punch-in 1.18x + titre derrière le sujet".to_owned(),
            keyframes,
            video_overlay: Some(StoryboardVideoOverlaySpec {
                source_role: "a_roll".to_owned(),
                video_path: String::new(),
                sample_time_sec: 1.0,
                crop_or_zoom: "Punch-in 1.18x".to_owned(),
                overlay_text: "13,5 NM · EUV".to_owned(),
                overlay_graphic: "Badge KPI".to_owned(),
                world_or_grade: "Studio contraste".to_owned(),
                subject_mask_effect: "Texte derrière le sujet".to_owned(),
            }),
            ..Default::default()
        },
        StoryboardPlanMetaInput {
            plan_id: "plan-work".to_owned(),
            sequence: 2,
            act_id: "act-2".to_owned(),
            act_label: "Acte 2".to_owned(),
            passage_ids: vec!["p-3".to_owned()],
            title: "Carte de travail provisoire".to_owned(),
            target_medium: "local_image".to_owned(),
            intent: "Brouillon".to_owned(),
            is_working_card: true,
            ..Default::default()
        },
    ];
    store.upsert_plans("proj-sb", "comp-1", &meta).unwrap();
    let mut plans = derive_plans_from_document(&doc, None, &meta, &[], &[], &HashSet::new());
    assert_eq!(plans[0].keyframes.len(), 16);
    assert!(plans[0].video_overlay.is_some());

    let check_auto = evaluate_storyboard(&mut plans, None, false, false);
    assert!(check_auto.ready_for_production);
    assert_eq!(check_auto.working_card_count, 1);

    let check_transfer = evaluate_storyboard(&mut plans, None, false, true);
    assert!(!check_transfer.passed);
    assert!(check_transfer
        .errors
        .iter()
        .any(|e| e.code == "WORKING_CARD_BLOCKED"));

    let check_pause = evaluate_storyboard(&mut plans, None, true, false);
    assert!(check_pause.pause_required);
    assert!(!check_pause.ready_for_production);

    let sheet_dir = root.join("sheets");
    let sheet_169 =
        render_storyboard_sheets(&sheet_dir, "proj-sb", "comp-1", "16:9", &plans, 4, 960).unwrap();
    let sheet_916 =
        render_storyboard_sheets(&sheet_dir, "proj-sb", "comp-1", "9:16", &plans, 4, 960).unwrap();
    let sheet_11 =
        render_storyboard_sheets(&sheet_dir, "proj-sb", "comp-1", "1:1", &plans, 4, 960).unwrap();
    assert_eq!(sheet_169.pages.len(), 1);
    assert!(std::path::Path::new(&sheet_169.pages[0].output_path).is_file());
    let expected_hash8 = &compute_plans_aggregate_hash(&plans, None)[..8];
    assert!(sheet_169.pages[0].output_path.contains(expected_hash8));
    assert!(sheet_916.pages[0].height > sheet_11.pages[0].height);
    assert!(sheet_11.pages[0].height > sheet_169.pages[0].height);
    assert_eq!(SHEET_LABEL_HEIGHT_PX, 64);

    // Traçabilité SQLite des planches + invalidation si hash différent ou PNG supprimé.
    let rec = store
        .record_sheet_render(
            "proj-sb",
            "comp-1",
            "all",
            &sheet_169.plan_fingerprints_hash,
            &sheet_169,
        )
        .unwrap();
    assert!(!rec.render_id.is_empty());
    assert!(
        store
            .latest_fresh_sheet_render("proj-sb", "comp-1", "all", &sheet_169.plan_fingerprints_hash)
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .latest_fresh_sheet_render("proj-sb", "comp-1", "all", "stale-hash")
            .unwrap()
            .is_none()
    );
    std::fs::remove_file(&sheet_169.pages[0].output_path).unwrap();
    assert!(
        store
            .latest_fresh_sheet_render("proj-sb", "comp-1", "all", &sheet_169.plan_fingerprints_hash)
            .unwrap()
            .is_none(),
        "deleted PNG sheet must invalidate freshness"
    );

    let animatic = build_animatic_plan(&sheet_dir, "proj-sb", "comp-1", &doc, None, &plans).unwrap();
    assert_eq!(animatic.slides.len(), 2);
    assert!(!animatic.slides[0].modification_badges.is_empty());

    let acts = summarize_acts(&plans, false);
    assert_eq!(acts.len(), 2);

    store.record_visit_snapshot("proj-sb", "comp-1", &plans).unwrap();
    assert!(store
        .diff_since_last_visit("proj-sb", "comp-1", &plans, &[])
        .unwrap()
        .is_empty());
    plans[0].fingerprint = "changed-fp".to_owned();
    let diffs = store
        .diff_since_last_visit("proj-sb", "comp-1", &plans, &[])
        .unwrap();
    assert_eq!(diffs.len(), 1);

    // Drift doit fonctionner en Auto continu (agent_audited, même sans human_approved).
    plans[0].human_approved = false;
    plans[0].approval_status = "agent_audited".to_owned();
    let mut comp = Composition::blank("proj-sb", "Test");
    comp.assets.push(CompositionAsset {
        asset_id: "a1".to_owned(),
        name: "other.png".to_owned(),
        path: "C:/other.png".to_owned(),
        kind: CompositionAssetKind::Image,
        duration_us: 0,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        sha256: String::new(),
        waveform_path: None,
        source_path: None,
    });
    comp.image_clips.push(ImageClip {
        clip_id: "ic1".to_owned(),
        track_id: "t1".to_owned(),
        asset_id: "a1".to_owned(),
        start_us: 1_500_000,
        duration_us: 3_000_000,
        design_frame_id: None,
        scene_id: None,
        auto_timing: false,
    });
    let drift = detect_montage_drift(&plans, Some(&comp));
    assert!(!drift.is_empty(), "drift must detect changes on agent_audited plans");
    assert!(drift[0].message.contains("audité au storyboard"));

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn gate_a_gate_b_and_hook_only_pause_enforce_strict_checks() {
    let mut empty: Vec<_> = Vec::new();
    let empty_report = evaluate_storyboard(&mut empty, None, false, false);
    assert!(!empty_report.passed);
    assert!(empty_report.errors.iter().any(|e| e.code == "STORYBOARD_EMPTY"));

    let doc = sample_document();
    let mut plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
    // Porte A doit passer quand intention + medium + couverture voix OK.
    let gate_a_ok = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            gate_mode: StoryboardGateMode::IntentionGateA,
            voice_duration_us: Some(16_000_000),
            ..Default::default()
        },
    );
    assert!(gate_a_ok.passed, "expected Gate A pass: {:?}", gate_a_ok.errors);

    // Porte B doit échouer sans planche fraîche ni audit-mark.
    let gate_b_fail = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            gate_mode: StoryboardGateMode::IllustratedGateB,
            has_fresh_sheet: Some(false),
            open_blocking_comment_count: 1,
            ..Default::default()
        },
    );
    assert!(!gate_b_fail.passed);
    assert!(gate_b_fail.errors.iter().any(|e| e.code == "SHEET_MISSING_OR_STALE"));
    assert!(gate_b_fail.errors.iter().any(|e| e.code == "AGENT_AUDIT_STALE"));
    assert!(gate_b_fail.errors.iter().any(|e| e.code == "OPEN_COMMENTS_BLOCKING"));

    // Mode hook_only : valide uniquement les plans < 30s.
    plans[0].start_us = 0;
    plans[0].end_us = 10_000_000;
    plans[0].human_approved = true;
    plans[1].start_us = 10_000_000;
    plans[1].end_us = 35_000_000;
    plans[1].human_approved = true;
    plans[2].start_us = 35_000_000;
    plans[2].end_us = 45_000_000;
    plans[2].human_approved = false;
    plans[3].start_us = 45_000_000;
    plans[3].end_us = 55_000_000;
    plans[3].human_approved = false;

    let hook_only = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            pause_mode: "hook_only",
            ..Default::default()
        },
    );
    assert!(!hook_only.pause_required, "hook plans approved -> hook_only proceeds");
    let full_board = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            pause_mode: "full_board",
            ..Default::default()
        },
    );
    assert!(full_board.pause_required, "unapproved post-hook plans block full_board");
}

#[test]
fn transfer_guard_blocks_pause_open_comment_and_unaudited_board_but_allows_legacy() {
    let (mut store, root) = temp_store();
    let doc = sample_document();
    let placement = ScriptVisualPlacement {
        placement_id: "pl-1".to_owned(),
        candidate_id: "cand-1".to_owned(),
        review_state: ScriptVisualPlacementReviewState::Approved,
        passage_ids: vec!["p-1".to_owned()],
        start_us: 0,
        end_us: 4_000_000,
        timing_basis: VisualTimingBasis::Imported,
        source_in_us: 0,
        timing_needs_review: false,
    };

    // Legacy : aucun storyboard stocké + pause off -> passe librement.
    enforce_storyboard_transfer_guards_with_store(
        &store,
        "off",
        "proj-sb",
        "comp-1",
        &doc,
        &placement,
        None,
    )
    .expect("legacy project without storyboard passes");

    // Dès que le storyboard existe, Auto continu exige agent_audited frais.
    let plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
    store
        .upsert_plans(
            "proj-sb",
            "comp-1",
            &[StoryboardPlanMetaInput {
                plan_id: plans[0].plan_id.clone(),
                sequence: 1,
                act_id: "act-1".to_owned(),
                act_label: "Acte 1".to_owned(),
                passage_ids: vec!["p-1".to_owned()],
                intent: "Hook".to_owned(),
                target_medium: "motion_graphic".to_owned(),
                ..Default::default()
            }],
        )
        .unwrap();
    let err_audit = enforce_storyboard_transfer_guards_with_store(
        &store,
        "off",
        "proj-sb",
        "comp-1",
        &doc,
        &placement,
        None,
    )
    .unwrap_err();
    assert!(err_audit.starts_with("STORYBOARD_AUDIT_REQUIRED:"));

    // Après audit-mark frais, Auto continu passe mais hook_only bloque sans approbation humaine.
    let meta = store.list_plan_meta("proj-sb", "comp-1").unwrap();
    let current = derive_plans_from_document(&doc, None, &meta, &[], &[], &HashSet::new());
    store
        .record_verdict(
            "proj-sb",
            "comp-1",
            &current[0].plan_id,
            "agent",
            "agent_audited",
            &current[0].fingerprint,
            "OK",
        )
        .unwrap();
    enforce_storyboard_transfer_guards_with_store(
        &store,
        "off",
        "proj-sb",
        "comp-1",
        &doc,
        &placement,
        None,
    )
    .expect("fresh agent_audited passes in Auto continu");

    let err_pause = enforce_storyboard_transfer_guards_with_store(
        &store,
        "hook_only",
        "proj-sb",
        "comp-1",
        &doc,
        &placement,
        None,
    )
    .unwrap_err();
    assert!(err_pause.starts_with("PAUSE_AFTER_STORYBOARD_BLOCKED:"));

    // Remarque humaine ouverte bloque même en Auto continu.
    store
        .add_comment(&NewStoryboardComment {
            project_id: "proj-sb".to_owned(),
            composition_id: "comp-1".to_owned(),
            scope_kind: "plan".to_owned(),
            target_ids: vec![current[0].plan_id.clone()],
            act_id: Some("act-1".to_owned()),
            plan_id: Some(current[0].plan_id.clone()),
            kind: "correct".to_owned(),
            body: "Changer le visuel du Hook".to_owned(),
            anchor: None,
            word_range: None,
            before_fingerprint: None,
        })
        .unwrap();
    let err_comment = enforce_storyboard_transfer_guards_with_store(
        &store,
        "off",
        "proj-sb",
        "comp-1",
        &doc,
        &placement,
        None,
    )
    .unwrap_err();
    assert!(err_comment.starts_with("STORYBOARD_COMMENT_OPEN:"));

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn propagates_candidate_working_card_and_caches_video_composite_preview() {
    use crate::editing_studio::{
        ScriptVisualCandidate, ScriptVisualOrigin, ScriptVisualRecommendationRole,
        VisualCandidateKind,
    };

    let root = std::env::temp_dir().join(format!("tc-storyboard-fix1-{}", Uuid::new_v4()));
    let mut doc = sample_document();
    doc.candidates.push(ScriptVisualCandidate {
        candidate_id: "cand-wc".to_owned(),
        kind: VisualCandidateKind::Video,
        title: "Rush A-roll provisoire".to_owned(),
        description: String::new(),
        rationale: Some("Brouillon".to_owned()),
        origin: ScriptVisualOrigin::Agent,
        recommendation_role: ScriptVisualRecommendationRole::Recommended,
        display_duration_us: None,
        query: String::new(),
        source_url: String::new(),
        provider: String::new(),
        creator: String::new(),
        license: String::new(),
        credit: String::new(),
        declared_use: String::new(),
        media_path: String::new(),
        media_sha256: String::new(),
        media_duration_us: 4_000_000,
        media_width: 1920,
        media_height: 1080,
        media_fps_num: 30,
        media_fps_den: 1,
        passage_ids: vec!["p-1".to_owned()],
        source_skill: String::new(),
        perceptual_hash: String::new(),
        ai_generated: false,
        is_working_card: true,
        linked_clip_id: None,
    });

    let meta = vec![StoryboardPlanMetaInput {
        plan_id: "plan-vid".to_owned(),
        sequence: 1,
        act_id: "act-1".to_owned(),
        act_label: "Acte 1".to_owned(),
        passage_ids: vec!["p-1".to_owned()],
        title: "Plan vidéo".to_owned(),
        target_medium: "video_clip".to_owned(),
        is_working_card: false,
        video_overlay: Some(StoryboardVideoOverlaySpec {
            source_role: "a_roll".to_owned(),
            video_path: String::new(),
            sample_time_sec: 0.5,
            crop_or_zoom: "Punch-in 1.2x".to_owned(),
            overlay_text: "TITRE TEST".to_owned(),
            ..Default::default()
        }),
        ..Default::default()
    }];
    let plans = derive_plans_from_document(&doc, None, &meta, &[], &[], &HashSet::new());
    assert!(
        plans[0].is_working_card,
        "candidate.is_working_card must propagate to StoryboardPlanView"
    );
    let preview = ensure_plan_composite_preview(&root.join("cache"), &plans[0], 480, 270).unwrap();
    assert!(preview.is_file());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn timeline_fallback_preserves_real_durations_links_captions_and_cleans_titles() {
    use crate::editing_studio::{CompositionTrack, TextAlignment, TextClip, VideoClip};

    let doc = ScriptVisualDocument::new_for_composition("proj-ep01", Some("comp-1"));
    let mut comp = Composition::blank("proj-ep01", "EP01 BenchLab");
    comp.tracks.push(CompositionTrack {
        track_id: "t-vid".to_owned(),
        name: "Vidéo".to_owned(),
        visible: true,
        locked: false,
        muted: false,
    });
    comp.tracks.push(CompositionTrack {
        track_id: "t-cap".to_owned(),
        name: "Légendes Auto".to_owned(),
        visible: true,
        locked: false,
        muted: false,
    });
    comp.assets.push(CompositionAsset {
        asset_id: "a-v1".to_owned(),
        kind: CompositionAssetKind::Video,
        name: "intro_server_rack_9f8e3fab.mp4".to_owned(),
        path: "C:/medias/intro_server_rack_9f8e3fab.mp4".to_owned(),
        sha256: String::new(),
        duration_us: 7_500_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    comp.assets.push(CompositionAsset {
        asset_id: "a-i1".to_owned(),
        kind: CompositionAssetKind::Image,
        name: "benchmark_chart_a1b2c3d4.png".to_owned(),
        path: "C:/medias/benchmark_chart_a1b2c3d4.png".to_owned(),
        sha256: String::new(),
        duration_us: 0,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
        waveform_path: None,
        source_path: None,
    });
    comp.video_clips.push(VideoClip {
        clip_id: "v1".to_owned(),
        asset_id: "a-v1".to_owned(),
        track_id: "t-vid".to_owned(),
        start_us: 0,
        source_in_us: 0,
        duration_us: 7_500_000,
    });
    comp.image_clips.push(ImageClip {
        clip_id: "i1".to_owned(),
        asset_id: "a-i1".to_owned(),
        track_id: "t-vid".to_owned(),
        start_us: 7_500_000,
        duration_us: 12_000_000,
        design_frame_id: None,
        scene_id: None,
        auto_timing: false,
    });
    comp.text_clips.push(TextClip {
        clip_id: "cap-1".to_owned(),
        track_id: "t-cap".to_owned(),
        start_us: 500_000,
        duration_us: 4_000_000,
        text: "Voici le test réel du serveur.".to_owned(),
        font_size_px: 42.0,
        color_hex: "#FFFFFF".to_owned(),
        x_percent: 50.0,
        y_percent: 85.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    });

    let plans = derive_plans_from_document(&doc, Some(&comp), &[], &[], &[], &HashSet::new());
    assert_eq!(plans.len(), 2);
    assert_eq!(plans[0].start_us, 0);
    assert_eq!(plans[0].end_us, 7_500_000);
    assert_eq!(plans[0].duration_us, 7_500_000);
    assert_eq!(plans[0].narration_excerpt, "Voici le test réel du serveur.");
    assert_eq!(plans[1].start_us, 7_500_000);
    assert_eq!(plans[1].end_us, 19_500_000);
    assert_eq!(plans[1].duration_us, 12_000_000);
    assert_eq!(plans[1].title, "benchmark chart");
    assert_eq!(plans[1].narration_excerpt, "benchmark chart");
}
