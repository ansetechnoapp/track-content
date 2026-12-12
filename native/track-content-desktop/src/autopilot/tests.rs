use super::{
    AUTOPILOT_STAGES,
    store::{AutopilotStore, DecisionResolution},
};
use crate::{
    storage::Database,
    workspace_hub::store::WorkspaceHubStore,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

fn isolated_store() -> (AutopilotStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("autopilot-{}", Uuid::new_v4()));
    let database = Database::open_at(&root).expect("autopilot database opens");
    let hub_database = Database::open_at(&root).expect("workspace database opens");
    let hub = WorkspaceHubStore::from_database(hub_database).expect("workspace bootstraps");
    let store = AutopilotStore::from_isolated(database, hub).expect("autopilot schema initializes");
    (store, root)
}

fn choice_payload() -> Value {
    json!({
        "kind": "choice",
        "title": "Choisir l'introduction",
        "prompt": "Quelle ouverture préférez-vous ?",
        "options": [
            { "id": "direct", "label": "Entrée directe" },
            { "id": "story", "label": "Anecdote courte", "summary": "Contexte humain" }
        ]
    })
}

fn resolve_choice(store: &mut AutopilotStore, decision_id: &str) -> DecisionResolution {
    store
        .resolve_decision(
            decision_id,
            &json!({ "selectedOptionId": "direct" }),
        )
        .expect("choice resolves")
}

#[test]
fn run_starts_and_advances_through_all_seven_stages_to_completed() {
    let (mut store, root) = isolated_store();
    let mut run = store
        .start_or_resume_run("proj_1", &json!({"goalSummary":"Vidéo de lancement"}))
        .expect("run starts");
    assert_eq!(run.current_stage, AUTOPILOT_STAGES[0]);
    for (index, stage) in AUTOPILOT_STAGES.iter().enumerate() {
        assert_eq!(run.current_stage, *stage);
        run = store
            .advance_stage(
                "proj_1",
                &json!({
                    "stage": stage,
                    "agentId": "agent_local",
                    "summary": format!("Étape {}", index + 1),
                    "artifacts": [{"kind":"note"}]
                }),
            )
            .expect("stage advances");
    }
    assert_eq!(run.status, "completed");
    assert_eq!(run.current_stage, "delivery");
    assert_eq!(run.stage_checkpoints.len(), AUTOPILOT_STAGES.len());
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn blocking_decision_pauses_stage_advance_and_resumes_on_resolve() {
    let (mut store, root) = isolated_store();
    let card = store
        .request_decision("proj_block", &choice_payload())
        .expect("decision creates its run");
    assert_eq!(
        store
            .status(Some("proj_block"))
            .expect("status")
            .active_run
            .expect("run exists")
            .status,
        "waiting_human"
    );
    assert_eq!(
        store
            .advance_stage("proj_block", &json!({}))
            .expect_err("blocking decision prevents advancing")
            .code,
        "pending_decisions_blocking"
    );
    resolve_choice(&mut store, &card.decision_id);
    assert_eq!(
        store
            .status(Some("proj_block"))
            .expect("status")
            .active_run
            .expect("run exists")
            .status,
        "running"
    );
    assert_eq!(
        store
            .advance_stage("proj_block", &json!({}))
            .expect("resolve allows advancing")
            .current_stage,
        "script"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn resolve_decision_with_remember_directive_enriches_account_preferences() {
    let (mut store, root) = isolated_store();
    let card = store
        .request_decision("proj_directive", &choice_payload())
        .expect("decision creates");
    let payload = json!({
        "selectedOptionId": "direct",
        "rememberDirective": true,
        "directiveText": "Garder les intros sous 15 secondes"
    });
    let resolution = store
        .resolve_decision(&card.decision_id, &payload)
        .expect("directive resolves");
    assert!(resolution.directive_saved);
    let directive = "Garder les intros sous 15 secondes";
    let duplicate = store
        .request_decision("proj_directive", &choice_payload())
        .expect("second decision creates");
    let duplicate_resolution = store
        .resolve_decision(
            &duplicate.decision_id,
            &json!({
                "selectedOptionId": "direct",
                "rememberDirective": true,
                "directiveText": "garder les intros sous 15 secondes"
            }),
        )
        .expect("duplicate directive resolves without adding another copy");
    assert!(!duplicate_resolution.directive_saved);
    let summary = store.hub.bootstrap_summary().expect("hub summary");
    assert_eq!(
        summary
            .active_account
            .collab_preferences
            .agent_directives
            .iter()
            .filter(|value| value.as_str() == directive)
            .count(),
        1
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn next_action_aggregates_channel_dna_directives_and_decisions() {
    let (mut store, root) = isolated_store();
    store
        .start_or_resume_run("proj_next", &json!({"goalSummary":"Objectif"}))
        .expect("run starts");
    let pending = store
        .request_decision("proj_next", &choice_payload())
        .expect("blocking decision created");
    let brief = store.next_action(Some("proj_next")).expect("next action");
    assert_eq!(brief.autonomy_mode, "autopilot");
    assert!(brief.agent_directives.is_empty());
    assert_eq!(brief.channel_id, "ch_default");
    assert_eq!(brief.channel_dna.target_duration_sec, 600);
    assert_eq!(brief.run.as_ref().expect("run").project_id, "proj_next");
    assert_eq!(brief.pending_decisions[0].decision_id, pending.decision_id);
    assert!(brief.recently_resolved_decisions.is_empty());
    assert_eq!(brief.recommended_mode, "wait_for_human");
    resolve_choice(&mut store, &pending.decision_id);
    let resumed = store.next_action(Some("proj_next")).expect("next action");
    assert_eq!(resumed.recommended_mode, "execute_stage");
    assert_eq!(resumed.recently_resolved_decisions.len(), 1);
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn dismiss_decision_unblocks_waiting_run() {
    let (mut store, root) = isolated_store();
    let card = store
        .request_decision("proj_dismiss", &choice_payload())
        .expect("decision created");
    let dismissed = store
        .dismiss_decision(&card.decision_id, Some("Non pertinent"))
        .expect("decision dismissed");
    assert_eq!(dismissed.status, "dismissed");
    assert_eq!(
        store
            .status(Some("proj_dismiss"))
            .expect("status")
            .active_run
            .expect("run")
            .status,
        "running"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn autopilot_is_strictly_isolated_per_niche_and_account() {
    let (mut store, root) = isolated_store();
    store
        .start_or_resume_run("proj_private", &json!({}))
        .expect("run starts in default niche");
    store
        .hub
        .create_channel(&json!({"name":"Autre niche","slug":"autre-niche"}), true)
        .expect("second niche created and activated");
    assert!(store.list_runs(None, None).expect("other niche runs").is_empty());
    store
        .hub
        .create_account(&json!({"handle":"other","display_name":"Autre compte"}), true)
        .expect("second account created and activated");
    assert!(store.list_runs(None, None).expect("other account runs").is_empty());
    assert_eq!(
        store
            .status(Some("proj_private"))
            .expect_err("foreign project is not readable")
            .code,
        "project_scope_mismatch"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn locked_account_blocks_autopilot_mutations() {
    let (mut store, root) = isolated_store();
    store
        .hub
        .create_account(
            &json!({"handle":"protected","display_name":"Compte protégé","pin":"1234"}),
            true,
        )
        .expect("protected account created");
    let run = store
        .start_or_resume_run("proj_locked", &json!({}))
        .expect("run starts before lock");
    let card = store
        .request_decision("proj_locked", &choice_payload())
        .expect("decision created before lock");
    store.hub.lock_account().expect("account locks");
    assert_eq!(
        store
            .start_or_resume_run("proj_start_locked", &json!({}))
            .expect_err("start blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .advance_stage("proj_locked", &json!({}))
            .expect_err("advance blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .request_decision("proj_locked", &choice_payload())
            .expect_err("request blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .resolve_decision(&card.decision_id, &json!({"selectedOptionId":"direct"}))
            .expect_err("resolve blocked")
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .dismiss_decision(&card.decision_id, None)
            .expect_err("dismiss blocked")
            .code,
        "account_locked"
    );
    assert_eq!(run.status, "running");
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn autopilot_payloads_validate_against_v1_schemas() {
    let run_schema: Value = serde_json::from_str(include_str!(
        "../../schemas/autopilot-run-request.v1.schema.json"
    ))
    .expect("run schema parses");
    let decision_schema: Value = serde_json::from_str(include_str!(
        "../../schemas/autopilot-decision-request.v1.schema.json"
    ))
    .expect("decision schema parses");
    let resolve_schema: Value = serde_json::from_str(include_str!(
        "../../schemas/autopilot-resolve-request.v1.schema.json"
    ))
    .expect("resolve schema parses");
    let run_validator = jsonschema::validator_for(&run_schema).expect("run schema is valid");
    let decision_validator =
        jsonschema::validator_for(&decision_schema).expect("decision schema is valid");
    let resolve_validator =
        jsonschema::validator_for(&resolve_schema).expect("resolve schema is valid");
    assert!(run_validator.is_valid(&json!({"goal_summary":"Objectif"})));
    assert!(!run_validator.is_valid(&json!({"unexpected":true})));
    assert!(decision_validator.is_valid(&json!({
        "kind":"choice",
        "title":"Choix",
        "prompt":"Question",
        "options":[{"id":"a","label":"A"},{"id":"b","label":"B"}]
    })));
    assert!(!decision_validator.is_valid(&json!({
        "kind":"choice",
        "title":"Choix",
        "prompt":"Question",
        "unexpected":true
    })));
    assert!(resolve_validator.is_valid(&json!({"selected_option_id":"a"})));
    assert!(!resolve_validator.is_valid(&json!({"selected_option_id":"a","unknown":1})));

    let (mut store, root) = isolated_store();
    assert_eq!(
        store
            .start_or_resume_run("proj_schema", &json!({"unknown":true}))
            .expect_err("store rejects unknown request fields")
            .code,
        "invalid_payload"
    );
    drop(store);
    let _ = std::fs::remove_dir_all(root);
}
