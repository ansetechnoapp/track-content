use super::store::ActivePlannerStore;
use crate::autopilot::store::AutopilotStore;
use crate::niche_forge::store::NicheForgeStore;
use crate::storage::Database;
use crate::workspace_hub::store::WorkspaceHubStore;
use serde_json::{Value, json};
use std::path::PathBuf;
use uuid::Uuid;

fn isolated() -> (ActivePlannerStore, PathBuf) {
    let root = std::env::temp_dir().join(format!("active-planner-r1-{}", Uuid::new_v4()));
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

fn step_json(key: &str, phase: &str, skill_slug: Option<&str>, checks: Vec<Value>) -> Value {
    json!({
        "stepKey": key,
        "phase": phase,
        "title": format!("Étape {key}"),
        "objective": "Objectif de test",
        "requiresHumanGate": false,
        "skillSlug": skill_slug,
        "allowedCommands": ["active-planner next"],
        "autoChecks": checks,
    })
}

fn setup_channel_style_and_template(
    store: &mut ActivePlannerStore,
    steps: Vec<Value>,
) {
    let mut steps = steps;
    while steps.len() < 3 {
        steps.push(step_json(
            &format!("filler_{}", steps.len() + 1),
            "delivery",
            None,
            Vec::new(),
        ));
    }
    store
        .forge
        .save_style(
            None,
            &json!({
                "title": "Style R1",
                "editorialIdentity": "Promesse éditoriale R1",
                "avoidRules": ["Pas de plan fixe > 4s"]
            }),
        )
        .expect("save style");
    store
        .forge
        .compile_template(
            None,
            Some(&json!({
                "mode": "custom",
                "title": "Gabarit R1",
                "steps": steps,
            })),
        )
        .expect("compile template");
}

#[test]
fn niche_forge_auto_syncs_channel_dna_on_save_style_and_skill_mutations() {
    let (mut store, root) = isolated();
    let style = store
        .forge
        .save_style(
            None,
            &json!({
                "title": "Style Sync",
                "editorialIdentity": "Identité auto-sync",
                "avoidRules": ["Éviter les intros lentes"]
            }),
        )
        .expect("save_style");
    assert_eq!(style.title, "Style Sync");

    let summary = store.hub.bootstrap_summary().expect("hub");
    assert_eq!(summary.channels[0].dna.editorial_promise, "Identité auto-sync");

    let skill = store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "hook-punchy",
                "phase": "script",
                "title": "Hook Punchy",
                "objective": "Accrocher en 5s",
                "rules": ["Aller droit au but"]
            }),
        )
        .expect("upsert_skill");
    let summary = store.hub.bootstrap_summary().expect("hub");
    assert!(summary.channels[0]
        .dna
        .preferred_skills
        .contains(&"hook-punchy".to_owned()));

    store.forge.delete_skill(&skill.skill_id).expect("delete_skill");
    let summary = store.hub.bootstrap_summary().expect("hub");
    assert!(!summary.channels[0]
        .dna
        .preferred_skills
        .contains(&"hook-punchy".to_owned()));

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn niche_skills_migration_and_extends_global_skills_roundtrip() {
    let (store, root) = isolated();
    // Simuler une ancienne table sans extends_global_skills_json
    let _ = store.database.connection.execute_batch(
        "DROP TABLE IF EXISTS niche_skills;
         CREATE TABLE niche_skills (
            skill_id TEXT PRIMARY KEY, account_id TEXT NOT NULL, channel_id TEXT NOT NULL,
            slug TEXT NOT NULL, phase TEXT NOT NULL, title TEXT NOT NULL, objective TEXT NOT NULL,
            rules_json TEXT NOT NULL DEFAULT '[]', parameters_json TEXT NOT NULL DEFAULT '{}',
            allowed_commands_json TEXT NOT NULL DEFAULT '[]', auto_checks_json TEXT NOT NULL DEFAULT '[]',
            source_creator_ids_json TEXT NOT NULL DEFAULT '[]', priority INTEGER NOT NULL DEFAULT 50,
            enabled INTEGER NOT NULL DEFAULT 1, created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL,
            UNIQUE(channel_id, slug)
         );",
    );
    drop(store);

    let mut reopened = NicheForgeStore::from_path(&root).expect("reopen with migration");
    let skill = reopened
        .upsert_skill(
            None,
            &json!({
                "slug": "montage-rythme",
                "phase": "assembly",
                "title": "Montage Rythmé",
                "objective": "Maintenir le rythme",
                "rules": ["Couper sur l'action"],
                "extendsGlobalSkills": ["broll_insert", "audio_normalization_lufs"]
            }),
        )
        .expect("upsert after migration");
    assert_eq!(
        skill.extends_global_skills,
        vec!["broll_insert".to_owned(), "audio_normalization_lufs".to_owned()]
    );

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn project_skills_crud_scoping_and_pin_lock_guard() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-crud");
    setup_channel_style_and_template(&mut store, vec![step_json("s1", "script", None, vec![])]);
    store.init_plan("proj-r1-crud", None).expect("init_plan");

    let created = store
        .upsert_project_skill(
            "proj-r1-crud",
            &json!({
                "slug": "tone-investigative",
                "scopeKind": "phase",
                "scopeValue": "script",
                "title": "Ton d'enquête",
                "rulesAdd": ["Citer la source primaire"],
                "priority": 80
            }),
        )
        .expect("upsert");
    assert_eq!(created.scope_kind, "phase");
    assert_eq!(created.scope_value, "script");

    let listed = store
        .list_project_skills("proj-r1-crud", Some("script"), true)
        .expect("list");
    assert_eq!(listed.len(), 1);

    let deleted = store
        .delete_project_skill("proj-r1-crud", "tone-investigative")
        .expect("delete");
    assert_eq!(deleted["deleted"], json!(true));
    assert!(store
        .list_project_skills("proj-r1-crud", None, false)
        .expect("empty")
        .is_empty());

    // Plafond 24 skills
    for i in 0..24 {
        store
            .upsert_project_skill(
                "proj-r1-crud",
                &json!({
                    "slug": format!("cap-skill-{i}"),
                    "scopeKind": "project",
                    "title": format!("Cap {i}"),
                    "rulesAdd": [format!("Règle {i}")]
                }),
            )
            .expect("within cap");
    }
    let cap_err = store
        .upsert_project_skill(
            "proj-r1-crud",
            &json!({
                "slug": "cap-skill-25",
                "scopeKind": "project",
                "title": "Cap 25",
                "rulesAdd": ["Règle 25"]
            }),
        )
        .expect_err("25th skill rejected");
    assert_eq!(cap_err.code, "project_skill_limit_reached");

    // Isolation inter-chaînes
    store
        .hub
        .create_channel(&json!({ "name": "Chaîne B" }), true)
        .expect("create & switch channel B");
    assert_eq!(
        store.list_project_skills("proj-r1-crud", None, false).unwrap_err().code,
        "project_scope_mismatch"
    );
    assert_eq!(
        store
            .upsert_project_skill(
                "proj-r1-crud",
                &json!({ "slug": "x", "title": "X", "rulesAdd": ["R"] })
            )
            .unwrap_err()
            .code,
        "project_scope_mismatch"
    );
    assert_eq!(
        store.resolve_effective_skill("proj-r1-crud", "s1").unwrap_err().code,
        "project_scope_mismatch"
    );
    assert_eq!(
        store
            .update_step("proj-r1-crud", "s1", &json!({ "title": "X" }))
            .unwrap_err()
            .code,
        "project_scope_mismatch"
    );
    assert_eq!(
        store
            .reopen_step("proj-r1-crud", "s1", &json!({ "reason": "X" }))
            .unwrap_err()
            .code,
        "project_scope_mismatch"
    );
    assert_eq!(
        store
            .promote_step_to_template("proj-r1-crud", "s1", None)
            .unwrap_err()
            .code,
        "project_scope_mismatch"
    );

    // Verrou PIN
    store
        .hub
        .create_account(
            &json!({ "handle": "pinuser", "displayName": "Pin", "pin": "1234" }),
            true,
        )
        .expect("create pin account");
    store.hub.lock_account().expect("lock");
    assert_eq!(
        store
            .upsert_project_skill(
                "proj-r1-crud",
                &json!({ "slug": "x", "title": "X", "rulesAdd": ["R"] })
            )
            .unwrap_err()
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .update_step("proj-r1-crud", "s1", &json!({ "title": "X" }))
            .unwrap_err()
            .code,
        "account_locked"
    );
    assert_eq!(
        store
            .reopen_step("proj-r1-crud", "s1", &json!({ "reason": "X" }))
            .unwrap_err()
            .code,
        "account_locked"
    );

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn skill_resolver_merges_global_niche_and_project_layers_in_specificity_order() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-resolve");
    store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "base-assembly",
                "phase": "assembly",
                "title": "Assemblage Chaîne",
                "objective": "Assembler proprement",
                "rules": ["Règle chaîne 1"],
                "parameters": { "maxSpan": 4.0, "lufs": -14.0 },
                "allowedCommands": ["editing-studio status"],
                "extendsGlobalSkills": ["broll_insert"]
            }),
        )
        .expect("niche skill");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json("assemble_cut", "assembly", Some("base-assembly"), vec![])],
    );
    store.init_plan("proj-r1-resolve", None).expect("init_plan");

    store
        .upsert_project_skill(
            "proj-r1-resolve",
            &json!({
                "slug": "proj-wide",
                "scopeKind": "project",
                "title": "Projet global",
                "rulesAdd": ["Règle projet"],
                "parametersOverride": { "maxSpan": 3.5 }
            }),
        )
        .expect("project overlay");
    store
        .upsert_project_skill(
            "proj-r1-resolve",
            &json!({
                "slug": "step-specific",
                "scopeKind": "step",
                "scopeValue": "assemble_cut",
                "title": "Étape spécifique",
                "rulesAdd": ["Règle étape"],
                "parametersOverride": { "maxSpan": 2.5 },
                "allowedCommandsAdd": ["editing-studio render"]
            }),
        )
        .expect("step overlay");

    let effective = store
        .resolve_effective_skill("proj-r1-resolve", "assemble_cut")
        .expect("resolve");
    assert_eq!(effective.global_hints.len(), 1);
    assert_eq!(effective.global_hints[0].id, "broll_insert");
    assert_eq!(effective.parameters["maxSpan"], json!(2.5));
    assert_eq!(effective.parameters["lufs"], json!(-14.0));
    assert_eq!(effective.rules[0].text, "Règle étape");
    assert!(effective.allowed_commands.contains(&"editing-studio render".to_owned()));

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn skill_resolver_rules_replace_overrides_niche_rules_cleanly() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-replace");
    store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "base-script",
                "phase": "script",
                "title": "Script Chaîne",
                "objective": "Écrire",
                "rules": ["Ancienne règle chaîne"]
            }),
        )
        .expect("niche skill");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json("write_hook", "script", Some("base-script"), vec![])],
    );
    store.init_plan("proj-r1-replace", None).expect("init_plan");

    store
        .upsert_project_skill(
            "proj-r1-replace",
            &json!({
                "slug": "replace-script-rules",
                "scopeKind": "phase",
                "scopeValue": "script",
                "title": "Remplacement script",
                "rulesReplace": ["Nouvelle règle projet"]
            }),
        )
        .expect("replace overlay");

    let effective = store
        .resolve_effective_skill("proj-r1-replace", "write_hook")
        .expect("resolve");
    let texts: Vec<&str> = effective.rules.iter().map(|r| r.text.as_str()).collect();
    assert!(texts.contains(&"Nouvelle règle projet"));
    assert!(!texts.contains(&"Ancienne règle chaîne"));

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn next_mission_embeds_effective_skill_and_stays_under_6000_bytes() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-budget");
    store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "base-budget",
                "phase": "script",
                "title": "Script Budget",
                "objective": "Tester le budget",
                "rules": ["Règle 1", "Règle 2", "Règle 3", "Règle 4"],
                "parameters": { "blob": "x".repeat(4500) },
                "extendsGlobalSkills": [
                    "broll_insert",
                    "audio_normalization_lufs",
                    "hook_title_kinetic",
                    "caption_highlight"
                ]
            }),
        )
        .expect("niche skill");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json("step_budget", "script", Some("base-budget"), vec![])],
    );
    store.init_plan("proj-r1-budget", None).expect("init_plan");
    store
        .upsert_project_skill(
            "proj-r1-budget",
            &json!({
                "slug": "human-rule",
                "scopeKind": "project",
                "title": "Règle humaine",
                "origin": "human_decision",
                "rulesAdd": ["Toujours garder le hook sous 10s"]
            }),
        )
        .expect("overlay");

    let packet = store.next_mission(Some("proj-r1-budget")).expect("next_mission");
    assert!(packet.budget_bytes <= 6000);
    assert!(packet.global_skill_hints.len() < 4);
    assert!(!packet.applied_project_skill_ids.is_empty());
    let skill = packet.niche_skill.expect("niche_skill");
    assert_eq!(skill.rules[0], "Toujours garder le hook sous 10s");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn complete_step_enforces_project_skill_auto_check_override() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-check");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json(
            "write_script",
            "script",
            None,
            vec![check("min_word_count", "gte", json!(10))],
        )],
    );
    store.init_plan("proj-r1-check", None).expect("init_plan");

    store
        .upsert_project_skill(
            "proj-r1-check",
            &json!({
                "slug": "strict-word-count",
                "scopeKind": "step",
                "scopeValue": "write_script",
                "title": "Seuil mots strict",
                "autoChecksOverride": [check("min_word_count", "gte", json!(50))]
            }),
        )
        .expect("override check");

    let report = store
        .complete_step(
            "proj-r1-check",
            "write_script",
            Some(&json!({
                "summary": "Trop court",
                "metrics": { "wordCount": 20 }
            })),
        )
        .expect("complete_step");
    assert!(!report.passed);

    let ok_report = store
        .complete_step(
            "proj-r1-check",
            "write_script",
            Some(&json!({
                "summary": "Longueur OK",
                "metrics": { "wordCount": 60 }
            })),
        )
        .expect("complete_step ok");
    assert!(ok_report.passed);

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn human_decision_resolution_captures_project_skill_for_following_steps() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-decision");
    setup_channel_style_and_template(&mut store, vec![step_json("s1", "script", None, vec![])]);
    store.init_plan("proj-r1-decision", None).expect("init_plan");

    let blocked = store
        .block_step(
            "proj-r1-decision",
            "s1",
            Some(&json!({ "reason": "Quel ton adopter ?", "requestDecision": true })),
        )
        .expect("block_step");
    let decision_id = blocked.decision_id.expect("decision_id");

    let mut autopilot = AutopilotStore::from_isolated(
        Database::open_at(&root).expect("db"),
        WorkspaceHubStore::from_database(Database::open_at(&root).expect("hub db")).expect("hub"),
    )
    .expect("autopilot");

    let invalid_scope = autopilot
        .resolve_decision(
            &decision_id,
            &json!({
                "selectedOptionId": "opt_1",
                "responseText": "Ton direct",
                "providedPath": "",
                "rememberDirective": false,
                "directiveText": "Pas de jargon",
                "saveAsProjectSkill": true,
                "projectSkillScope": "invalid"
            }),
        )
        .expect_err("invalid scope rejected");
    assert_eq!(invalid_scope.code, "invalid_payload");

    let resolution = autopilot
        .resolve_decision(
            &decision_id,
            &json!({
                "selected_option_id": "opt_1",
                "response_text": "Ton direct",
                "provided_path": "",
                "remember_directive": false,
                "directive_text": "Pas de jargon technique dans l'intro",
                "save_as_project_skill": true,
                "project_skill_scope": "phase"
            }),
        )
        .expect("resolve");
    let candidate = resolution
        .project_skill_candidate
        .expect("candidate");
    let captured = store
        .capture_project_skill_from_decision(&candidate)
        .expect("capture");
    assert_eq!(captured.origin, "human_decision");
    assert_eq!(captured.scope_kind, "phase");
    assert_eq!(captured.scope_value, "script");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn promote_project_skill_merges_into_existing_niche_skill_and_auto_syncs_dna() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-promote-merge");
    store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "hook-master",
                "phase": "script",
                "title": "Hook Master",
                "objective": "Accrocher",
                "rules": ["Règle 1"]
            }),
        )
        .expect("base skill");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json("s1", "script", Some("hook-master"), vec![])],
    );
    store
        .init_plan("proj-r1-promote-merge", None)
        .expect("init_plan");

    store
        .upsert_project_skill(
            "proj-r1-promote-merge",
            &json!({
                "slug": "hook-overlay",
                "scopeKind": "phase",
                "scopeValue": "script",
                "baseNicheSkillSlug": "hook-master",
                "title": "Hook Overlay",
                "rulesAdd": ["Règle promue"]
            }),
        )
        .expect("overlay");

    let report = store
        .promote_project_skill_to_niche("proj-r1-promote-merge", "hook-overlay", None)
        .expect("promote");
    assert!(!report.created_new_niche_skill);
    assert!(report.niche_skill.rules.contains(&"Règle promue".to_owned()));
    assert!(report.project_skill.promoted_to_niche_skill_id.is_some());

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn promote_project_skill_creates_new_niche_skill_when_target_absent() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-promote-new");
    setup_channel_style_and_template(&mut store, vec![step_json("s1", "audio", None, vec![])]);
    store
        .init_plan("proj-r1-promote-new", None)
        .expect("init_plan");

    store
        .upsert_project_skill(
            "proj-r1-promote-new",
            &json!({
                "slug": "voice-warmth",
                "scopeKind": "phase",
                "scopeValue": "audio",
                "title": "Chaleur Voix",
                "rulesAdd": ["Compresseur doux 2:1"]
            }),
        )
        .expect("overlay");

    let report = store
        .promote_project_skill_to_niche("proj-r1-promote-new", "voice-warmth", None)
        .expect("promote");
    assert!(report.created_new_niche_skill);
    assert_eq!(report.niche_skill.slug, "voice-warmth");
    assert_eq!(report.niche_skill.phase, "audio");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn update_step_refines_upcoming_step_records_receipt_and_rejects_done_step() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-update-step");
    setup_channel_style_and_template(
        &mut store,
        vec![
            step_json("step_1", "script", None, vec![]),
            step_json("step_2", "audio", None, vec![]),
        ],
    );
    store
        .init_plan("proj-r1-update-step", None)
        .expect("init_plan");

    let updated = store
        .update_step(
            "proj-r1-update-step",
            "step_2",
            &json!({
                "title": "Audio affiné",
                "note": "Précision sur le mix"
            }),
        )
        .expect("update pending step");
    let step2 = updated
        .steps
        .iter()
        .find(|s| s.step_key == "step_2")
        .expect("step_2");
    assert_eq!(step2.title, "Audio affiné");

    let receipts = store
        .list_receipts("proj-r1-update-step", Some(&step2.step_id), 10)
        .expect("receipts");
    assert_eq!(receipts[0].outcome, "refined");

    store
        .complete_step(
            "proj-r1-update-step",
            "step_1",
            Some(&json!({ "summary": "OK" })),
        )
        .expect("complete step_1");

    let err = store
        .update_step(
            "proj-r1-update-step",
            "step_1",
            &json!({ "title": "Trop tard" }),
        )
        .expect_err("done step rejected");
    assert_eq!(err.code, "step_already_final");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn reopen_step_demotes_current_active_preserves_receipts_and_resumes_cleanly() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-reopen");
    setup_channel_style_and_template(
        &mut store,
        vec![
            step_json("s1", "ideation", None, vec![]),
            step_json("s2", "script", None, vec![]),
            step_json("s3", "audio", None, vec![]),
            step_json("s4", "visuals", None, vec![]),
            step_json("s5", "assembly", None, vec![]),
        ],
    );
    store.init_plan("proj-r1-reopen", None).expect("init_plan");

    for key in ["s1", "s2", "s3", "s4"] {
        store
            .complete_step("proj-r1-reopen", key, Some(&json!({ "summary": "OK" })))
            .expect("complete");
    }

    let reopened = store
        .reopen_step(
            "proj-r1-reopen",
            "s2",
            &json!({ "reason": "Hook trop lent entre 00:08 et 00:18" }),
        )
        .expect("reopen s2");
    let s2 = reopened.steps.iter().find(|s| s.step_key == "s2").unwrap();
    let s5 = reopened.steps.iter().find(|s| s.step_key == "s5").unwrap();
    assert_eq!(s2.status, "active");
    assert_eq!(s2.last_error, "Hook trop lent entre 00:08 et 00:18");
    assert_eq!(s5.status, "pending");

    let receipts = store
        .list_receipts("proj-r1-reopen", Some(&s2.step_id), 10)
        .expect("receipts");
    assert!(receipts.iter().any(|r| r.outcome == "reopened"));
    assert!(receipts.iter().any(|r| r.outcome == "passed"));

    store
        .complete_step("proj-r1-reopen", "s2", Some(&json!({ "summary": "Hook corrigé" })))
        .expect("re-complete s2");
    let packet = store.next_mission(Some("proj-r1-reopen")).expect("next");
    assert_eq!(packet.step.unwrap().step_key, "s5");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn reopen_step_on_completed_plan_reactivates_plan_and_completes_again() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-reopen-done");
    setup_channel_style_and_template(
        &mut store,
        vec![
            step_json("s1", "script", None, vec![]),
            step_json("s2", "audio", None, vec![]),
            step_json("s3", "delivery", None, vec![]),
        ],
    );
    store
        .init_plan("proj-r1-reopen-done", None)
        .expect("init_plan");

    for key in ["s1", "s2", "s3"] {
        store
            .complete_step("proj-r1-reopen-done", key, Some(&json!({ "summary": "OK" })))
            .expect("complete");
    }
    assert_eq!(store.show_plan("proj-r1-reopen-done").unwrap().plan.status, "completed");

    let reopened = store
        .reopen_step(
            "proj-r1-reopen-done",
            "s2",
            &json!({ "reason": "Reprise audio" }),
        )
        .expect("reopen s2");
    assert_eq!(reopened.plan.status, "active");

    let report = store
        .complete_step("proj-r1-reopen-done", "s2", Some(&json!({ "summary": "OK" })))
        .expect("re-complete s2");
    assert_eq!(report.plan.status, "completed");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn promote_step_to_template_updates_or_inserts_into_channel_template_for_next_project() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-r1-tpl-1");
    register_project(&store, "proj-r1-tpl-2");
    setup_channel_style_and_template(
        &mut store,
        vec![
            step_json("s1", "script", None, vec![]),
            step_json("s2", "audio", None, vec![]),
            step_json("s3", "delivery", None, vec![]),
        ],
    );
    store.init_plan("proj-r1-tpl-1", None).expect("init 1");

    store
        .insert_step(
            "proj-r1-tpl-1",
            Some(&json!({
                "stepKey": "qc_broll",
                "phase": "visuals",
                "title": "Contrôle B-Roll",
                "objective": "Vérifier les B-rolls"
            })),
        )
        .expect("insert_step");

    let report = store
        .promote_step_to_template(
            "proj-r1-tpl-1",
            "qc_broll",
            Some(&json!({ "afterStepKey": "s2" })),
        )
        .expect("promote_step");
    assert!(report.created_new_template_step);
    assert!(report.template.version >= 2);

    let plan2 = store.init_plan("proj-r1-tpl-2", None).expect("init 2");
    assert!(plan2.steps.iter().any(|s| s.step_key == "qc_broll"));

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn r1_v1_schemas_validate_real_and_reject_invalid_payloads() {
    let cases = [
        (
            include_str!("../../schemas/active-planner-project-skill-request.v1.schema.json"),
            json!({ "slug": "sk1", "title": "Skill 1", "rulesAdd": ["R1"] }),
            json!({ "slug": "BAD SLUG", "title": "Skill 1" }),
        ),
        (
            include_str!("../../schemas/active-planner-promote-skill-request.v1.schema.json"),
            json!({ "phase": "script", "extendsGlobalSkills": ["broll_insert"] }),
            json!({ "unknownField": true }),
        ),
        (
            include_str!("../../schemas/active-planner-update-step-request.v1.schema.json"),
            json!({ "decisionKind": "choice", "note": "Affinage" }),
            json!({ "decisionKind": "editorial_direction" }),
        ),
        (
            include_str!("../../schemas/active-planner-reopen-step-request.v1.schema.json"),
            json!({ "reason": "Hook trop lent" }),
            json!({ "objective": "Sans reason" }),
        ),
        (
            include_str!("../../schemas/active-planner-promote-step-request.v1.schema.json"),
            json!({ "afterStepKey": "s1", "useEffectiveChecks": true }),
            json!({ "unknownField": 1 }),
        ),
        (
            include_str!("../../schemas/autopilot-resolve-request.v1.schema.json"),
            json!({ "save_as_project_skill": true, "project_skill_scope": "phase" }),
            json!({ "project_skill_scope": "global" }),
        ),
        (
            include_str!("../../schemas/niche-forge-skill-request.v1.schema.json"),
            json!({
                "slug": "sk1",
                "phase": "script",
                "title": "T",
                "objective": "O",
                "rules": ["R1"],
                "extendsGlobalSkills": ["broll_insert"]
            }),
            json!({
                "slug": "sk1",
                "phase": "script",
                "title": "T",
                "objective": "O",
                "rules": ["R1"],
                "extendsGlobalSkills": ["a", "b", "c", "d", "e"]
            }),
        ),
    ];

    for (raw, valid, invalid) in cases {
        let schema: Value = serde_json::from_str(raw).expect("schema json");
        let validator = jsonschema::validator_for(&schema).expect("validator");
        assert!(validator.is_valid(&valid), "expected valid: {valid}");
        assert!(!validator.is_valid(&invalid), "expected invalid: {invalid}");
    }
}

#[test]
fn skill_resolver_and_next_mission_propagate_entry_command_and_not_when_within_budget() {
    let (mut store, root) = isolated();
    register_project(&store, "proj-sk1-hints");
    store
        .forge
        .upsert_skill(
            None,
            &json!({
                "slug": "base-delivery",
                "phase": "delivery",
                "title": "Livraison YPP",
                "objective": "Valider rétention et copyright",
                "rules": ["Vérifier Hook 0-30s"],
                "parameters": {},
                "allowedCommands": ["editing-studio retention audit"],
                "extendsGlobalSkills": ["ypp_retention_anti_slop_audit"]
            }),
        )
        .expect("niche skill");
    setup_channel_style_and_template(
        &mut store,
        vec![step_json("ypp_gate", "delivery", Some("base-delivery"), vec![])],
    );
    store.init_plan("proj-sk1-hints", None).expect("init_plan");

    let effective = store
        .resolve_effective_skill("proj-sk1-hints", "ypp_gate")
        .expect("resolve");
    assert_eq!(effective.global_hints.len(), 1);
    assert_eq!(effective.global_hints[0].id, "ypp_retention_anti_slop_audit");
    assert_eq!(effective.global_hints[0].section, "workflow_delivery");
    assert!(!effective.global_hints[0].not_when.is_empty());
    assert_eq!(
        effective.global_hints[0].entry_command,
        "editing-studio retention audit"
    );

    let packet = store
        .next_mission(Some("proj-sk1-hints"))
        .expect("next_mission");
    assert!(
        packet.budget_bytes <= super::MISSION_BUDGET_BYTES,
        "packet budget {} exceeded {}",
        packet.budget_bytes,
        super::MISSION_BUDGET_BYTES
    );
    assert_eq!(packet.global_skill_hints.len(), 1);
    assert_eq!(
        packet.global_skill_hints[0].entry_command,
        "editing-studio retention audit"
    );
    assert!(!packet.global_skill_hints[0].not_when.is_empty());

    let _ = std::fs::remove_dir_all(root);
}
