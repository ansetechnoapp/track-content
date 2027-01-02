//! Vérificateurs déterministes Storyboard pour les 2 nouveaux `AUTO_CHECK_KINDS` :
//! - `storyboard_intention_ready` (Porte A — étape `09 · visual_shot_list`)
//! - `storyboard_illustrated_audited` (Porte B — étape `11 · visual_coverage_check`)

use serde_json::json;
use std::collections::HashSet;

use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, PlanCheckResult};
use super::{CompleteStepRequest, result};
use crate::editing_studio::storyboard::check::{
    StoryboardCheckOptions, StoryboardGateMode, evaluate_storyboard_with_options,
};
use crate::editing_studio::storyboard::store::StoryboardStore;
use crate::editing_studio::storyboard::{
    compute_plans_aggregate_hash, compute_voice_duration_us, count_open_blocking_comments,
    derive_plans_from_document,
};
use crate::editing_studio::{Composition, ScriptVisualDocument};
use crate::niche_forge::AutoCheckSpec;

pub(crate) fn evaluate_storyboard_gate_with_inputs(
    project_id: &str,
    composition_id: &str,
    pause_mode: &str,
    doc: &ScriptVisualDocument,
    comp: Option<&Composition>,
    sb: &StoryboardStore,
    check: &AutoCheckSpec,
) -> PlanCheckResult {
    let meta = sb
        .list_plan_meta(project_id, composition_id)
        .unwrap_or_default();
    let verdicts = sb
        .list_verdicts(project_id, composition_id)
        .unwrap_or_default();
    let comments = sb
        .list_comments(project_id, composition_id)
        .unwrap_or_default();
    let opened = sb
        .list_opened_plan_ids(project_id, composition_id)
        .unwrap_or_else(|_| HashSet::new());

    let mut plans = derive_plans_from_document(doc, comp, &meta, &verdicts, &comments, &opened);

    // Exemption Quiz explicite (D7) : uniquement si quiz_clips non vide ET 0 plan storyboard.
    if plans.is_empty() && comp.is_some_and(|c| !c.quiz_clips.is_empty()) {
        return result(
            check,
            true,
            json!({ "quizExempt": true, "planCount": 0 }),
            "Exemption format Quiz natif (quiz_clips présent sans storyboard).".to_owned(),
        );
    }

    let open_blocking_comment_count = count_open_blocking_comments(&comments);
    let voice_dur = compute_voice_duration_us(comp, doc);

    let gate_mode = if check.kind == "storyboard_intention_ready" {
        StoryboardGateMode::IntentionGateA
    } else {
        StoryboardGateMode::IllustratedGateB
    };
    let has_fresh_sheet = if gate_mode == StoryboardGateMode::IllustratedGateB {
        let expected_hash = compute_plans_aggregate_hash(&plans, None);
        Some(
            sb.latest_fresh_sheet_render(project_id, composition_id, "all", &expected_hash)
                .ok()
                .flatten()
                .is_some(),
        )
    } else {
        None
    };

    let report = evaluate_storyboard_with_options(
        &mut plans,
        &StoryboardCheckOptions {
            act_filter: None,
            pause_mode,
            for_transfer_or_export: gate_mode == StoryboardGateMode::IllustratedGateB,
            gate_mode,
            voice_duration_us: voice_dur,
            has_fresh_sheet,
            open_blocking_comment_count,
        },
    );

    let passed = report.passed;
    let error_codes: Vec<&str> = report.errors.iter().map(|e| e.code.as_str()).collect();
    let message = if passed {
        if gate_mode == StoryboardGateMode::IntentionGateA {
            format!(
                "Porte A Storyboard valide : {} plan(s) structurés avec intentions et matières.",
                plans.len()
            )
        } else {
            format!(
                "Porte B Storyboard valide : {} plan(s) illustrés, planche PNG et audit-mark frais.",
                plans.len()
            )
        }
    } else {
        let details: Vec<String> = report
            .errors
            .iter()
            .take(4)
            .map(|e| format!("{}: {}", e.code, e.message))
            .collect();
        details.join(" | ")
    };

    result(
        check,
        passed,
        json!({
            "planCount": plans.len(),
            "errorCodes": error_codes,
            "workingCardCount": report.working_card_count,
            "missingLicenseCount": report.missing_license_count,
            "hasFreshSheet": has_fresh_sheet,
            "pauseRequired": report.pause_required,
        }),
        message,
    )
}

pub(super) fn evaluate_storyboard_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    request: &CompleteStepRequest,
    composition: Option<&Composition>,
    check: &AutoCheckSpec,
) -> Option<PlanCheckResult> {
    if !matches!(
        check.kind.as_str(),
        "storyboard_intention_ready" | "storyboard_illustrated_audited"
    ) {
        return None;
    }

    let comp_id = composition
        .map(|c| c.composition_id.clone())
        .or_else(|| request.composition_id.clone())
        .unwrap_or_else(|| "main".to_owned());

    let doc = store
        .studio
        .load_script_visual_document_for_composition(&plan.project_id, Some(&comp_id))
        .ok()
        .flatten()
        .unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(&plan.project_id, Some(&comp_id))
        });

    let sb_result = store
        .database
        .connection
        .path()
        .and_then(|db_path| {
            rusqlite::Connection::open(db_path)
                .ok()
                .map(|connection| crate::storage::Database { connection })
        })
        .map(StoryboardStore::from_database)
        .unwrap_or_else(StoryboardStore::open);
    let Ok(sb) = sb_result else {
        return Some(result(
            check,
            false,
            json!({ "error": "storyboard_store_open_failed" }),
            "Impossible d'ouvrir StoryboardStore pour vérifier le storyboard.".to_owned(),
        ));
    };

    Some(evaluate_storyboard_gate_with_inputs(
        &plan.project_id,
        &comp_id,
        &plan.review_policy.storyboard_pause_mode,
        &doc,
        composition,
        &sb,
        check,
    ))
}

#[cfg(test)]
mod e2e_proof_tests {
    use super::evaluate_storyboard_gate_with_inputs;
    use crate::active_planner::store::ActivePlannerStore;
    use crate::editing_studio::storyboard::check::detect_montage_drift;
    use crate::editing_studio::storyboard::sheet::render_storyboard_sheets;
    use crate::editing_studio::storyboard::store::StoryboardStore;
    use crate::editing_studio::storyboard::transfer_guard::enforce_storyboard_transfer_guards_with_store;
    use crate::editing_studio::storyboard::{
        StoryboardPlanMetaInput, derive_plans_from_document,
    };
    use crate::editing_studio::{
        Composition, CompositionAsset, CompositionAssetKind, ImageClip, ScriptVisualDocument,
        ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
        VisualBeatRole, VisualDecision, VisualTargetMedium, VisualTimingBasis,
    };
    use crate::niche_forge::AutoCheckSpec;
    use serde_json::json;
    use std::collections::HashSet;
    use uuid::Uuid;

    fn chk(kind: &str) -> AutoCheckSpec {
        AutoCheckSpec {
            kind: kind.to_owned(),
            operator: "eq".to_owned(),
            value: json!(true),
            label: kind.to_owned(),
        }
    }

    /// Test de preuve réel (7 invariants de STORYBOARD-AGENT-LOGIC-LOCAL-OPINION.md §7.4).
    #[test]
    fn storyboard_agent_logic_e2e_proof_all_seven_invariants() {
        let root = std::env::temp_dir().join(format!("tc-sb-e2e-proof-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut sb = StoryboardStore::open_at(&root).unwrap();
        let mut planner = ActivePlannerStore::from_path(&root).unwrap();

        let empty_doc = ScriptVisualDocument::new_for_composition("proj-e2e", Some("comp-1"));

        // (1) Étape 09 (Porte A) refusée si storyboard vide
        let gate_a_empty = evaluate_storyboard_gate_with_inputs(
            "proj-e2e",
            "comp-1",
            "off",
            &empty_doc,
            None,
            &sb,
            &chk("storyboard_intention_ready"),
        );
        assert!(!gate_a_empty.passed, "Gate A must reject empty board");

        // (2) Étape 09 validée après upsert-plans avec intentions et matières
        let mut doc = ScriptVisualDocument::new_for_composition("proj-e2e", Some("comp-1"));
        doc.passages.push(ScriptVisualPassage {
            passage_id: "p-1".to_owned(),
            start_char: 0,
            end_char: 24,
            text: "Le secret d'ASML en 13nm".to_owned(),
            meaning: "Hook chiffre clé".to_owned(),
            intent: "Créer un choc visuel sur 13,5 nm".to_owned(),
            act_id: "act-1".to_owned(),
            act_label: "Hook".to_owned(),
            visual_role: VisualBeatRole::SchemaMotion,
            target_medium: VisualTargetMedium::MotionGraphic,
            recommended_skill: "kinetic_stat_hero".to_owned(),
            visual_brief: "Zoom chiffres".to_owned(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(0),
            end_us: Some(4_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        });
        sb.upsert_plans(
            "proj-e2e",
            "comp-1",
            &[StoryboardPlanMetaInput {
                plan_id: "plan-001".to_owned(),
                sequence: 1,
                act_id: "act-1".to_owned(),
                act_label: "Hook".to_owned(),
                passage_ids: vec!["p-1".to_owned()],
                title: "Hook 13,5 nm".to_owned(),
                format_id: "kinetic_stat_hero".to_owned(),
                target_medium: "motion_graphic".to_owned(),
                intent: "Choc visuel 13,5 nm".to_owned(),
                focus: "Chiffre géant".to_owned(),
                is_working_card: true,
                ..Default::default()
            }],
        )
        .unwrap();
        let gate_a_ok = evaluate_storyboard_gate_with_inputs(
            "proj-e2e",
            "comp-1",
            "off",
            &doc,
            None,
            &sb,
            &chk("storyboard_intention_ready"),
        );
        assert!(gate_a_ok.passed, "Gate A must pass after structured upsert-plans: {}", gate_a_ok.message);

        // (3) Étape 11 (Porte B) refusée si working card ou sans render-sheet / audit-mark
        let gate_b_wc = evaluate_storyboard_gate_with_inputs(
            "proj-e2e",
            "comp-1",
            "off",
            &doc,
            None,
            &sb,
            &chk("storyboard_illustrated_audited"),
        );
        assert!(!gate_b_wc.passed, "Gate B must reject working card & missing sheet/audit");

        // (4) Après remplacement working card + render-sheet + audit-mark frais -> Porte B verte
        sb.upsert_plans(
            "proj-e2e",
            "comp-1",
            &[StoryboardPlanMetaInput {
                plan_id: "plan-001".to_owned(),
                sequence: 1,
                act_id: "act-1".to_owned(),
                act_label: "Hook".to_owned(),
                passage_ids: vec!["p-1".to_owned()],
                title: "Hook 13,5 nm".to_owned(),
                format_id: "kinetic_stat_hero".to_owned(),
                target_medium: "motion_graphic".to_owned(),
                intent: "Choc visuel 13,5 nm".to_owned(),
                focus: "Chiffre géant".to_owned(),
                is_working_card: false,
                ..Default::default()
            }],
        )
        .unwrap();
        let meta = sb.list_plan_meta("proj-e2e", "comp-1").unwrap();
        let plans = derive_plans_from_document(&doc, None, &meta, &[], &[], &HashSet::new());
        let sheet = render_storyboard_sheets(
            &root.join("sheets"),
            "proj-e2e",
            "comp-1",
            "16:9",
            &plans,
            12,
            960,
        )
        .unwrap();
        sb.record_sheet_render(
            "proj-e2e",
            "comp-1",
            "all",
            &sheet.plan_fingerprints_hash,
            &sheet,
        )
        .unwrap();
        sb.record_verdict(
            "proj-e2e",
            "comp-1",
            &plans[0].plan_id,
            "agent",
            "agent_audited",
            &plans[0].fingerprint,
            "Muet:OK Rythme:OK Lookbook:OK",
        )
        .unwrap();
        let gate_b_ok = evaluate_storyboard_gate_with_inputs(
            "proj-e2e",
            "comp-1",
            "off",
            &doc,
            None,
            &sb,
            &chk("storyboard_illustrated_audited"),
        );
        assert!(gate_b_ok.passed, "Gate B must pass after fresh sheet + audit-mark: {}", gate_b_ok.message);

        // (5) MissionPacket des étapes 09/11 <= 6 000 o et contient visual_production_director
        let detail = planner.init_plan("proj-e2e", None).unwrap();
        assert_eq!(detail.steps.len(), 19);
        let eff09 = planner
            .resolve_effective_skill("proj-e2e", "visual_shot_list")
            .unwrap();
        assert!(
            eff09
                .global_hints
                .iter()
                .any(|h| h.id == "visual_production_director"),
            "step 09 must inject visual_production_director hint"
        );
        let eff11 = planner
            .resolve_effective_skill("proj-e2e", "visual_coverage_check")
            .unwrap();
        assert!(
            eff11
                .global_hints
                .iter()
                .any(|h| h.id == "visual_production_director"),
            "step 11 must inject visual_production_director hint"
        );
        let packet = planner.next_mission(Some("proj-e2e")).unwrap();
        assert!(serde_json::to_vec(&packet).unwrap().len() <= 6000);

        // (6) Avec pause active (`hook_only` / `full_board`), transfert refusé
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
        let blocked = enforce_storyboard_transfer_guards_with_store(
            &sb,
            "hook_only",
            "proj-e2e",
            "comp-1",
            &doc,
            &placement,
            None,
        )
        .unwrap_err();
        assert!(blocked.starts_with("PAUSE_AFTER_STORYBOARD_BLOCKED:"));

        // (7) En Auto continu, drift détecte un clip manquant/remplacé face à agent_audited
        let verdicts = sb.list_verdicts("proj-e2e", "comp-1").unwrap();
        let audited_plans =
            derive_plans_from_document(&doc, None, &meta, &verdicts, &[], &HashSet::new());
        let mut comp = Composition::blank("proj-e2e", "Montage");
        comp.assets.push(CompositionAsset {
            asset_id: "a-other".to_owned(),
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
            clip_id: "c1".to_owned(),
            track_id: "t1".to_owned(),
            asset_id: "a-other".to_owned(),
            start_us: 1_500_000,
            duration_us: 3_000_000,
            design_frame_id: None,
            scene_id: None,
            auto_timing: false,
        });
        let drift = detect_montage_drift(&audited_plans, Some(&comp));
        assert!(!drift.is_empty(), "drift must detect shift in Auto continu mode");

        drop(sb);
        drop(planner);
        let _ = std::fs::remove_dir_all(root);
    }
}
