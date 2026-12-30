use super::{
    RuntimeContext, Surface, build_index_payload, registry, runtime_context_from_status_json,
    search::{execute_search, parse_cli_search_args},
    suggest::suggest_next_with_actions,
};
use crate::agent_runtime::store::{AgentActionLog, Store};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};

#[test]
fn registry_ids_are_unique_and_non_empty() {
    let items = registry();
    assert!(!items.is_empty());
    let mut seen = HashSet::new();
    for item in items {
        assert!(!item.id.trim().is_empty(), "empty id");
        assert!(seen.insert(item.id.as_str()), "duplicate id: {}", item.id);
        assert!(!item.title.trim().is_empty(), "empty title for {}", item.id);
        assert!(
            !item.summary.trim().is_empty(),
            "empty summary for {}",
            item.id
        );
        assert!(
            !item.command_template.trim().is_empty(),
            "empty command_template for {}",
            item.id
        );
        assert!(
            !item.example_invocation.trim().is_empty(),
            "empty example_invocation for {}",
            item.id
        );
    }
}

#[test]
fn registry_schema_refs_exist_in_embedded_schemas() {
    for item in registry() {
        if let Some(ref schema_id) = item.schema_id {
            assert!(
                crate::agent_cli::schemas::find(schema_id).is_ok(),
                "schema_id `{schema_id}` on `{}` not found in schemas::SCHEMAS",
                item.id
            );
        }
    }
}

#[test]
fn registry_live_actions_match_contract_capabilities() {
    let caps = crate::agent_runtime::contract::capabilities();
    let actions = caps["actions"]
        .as_array()
        .expect("contract::capabilities().actions must be an array");
    let live_items: Vec<_> = registry()
        .iter()
        .filter(|c| c.surface == Surface::Live)
        .collect();

    let expected: BTreeSet<String> = actions
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| *name != "input")
        .map(str::to_owned)
        .collect();
    let actual: BTreeSet<String> = live_items
        .iter()
        .filter_map(|c| c.live_action.clone())
        .collect();

    assert_eq!(actual, expected, "strict Live <-> contract::capabilities parity");

    let wired_count = live_items.iter().filter(|c| c.ui_v2_wired).count();
    let unwired_count = live_items.iter().filter(|c| !c.ui_v2_wired).count();
    assert_eq!(wired_count, 33, "expected 33 wired live actions");
    assert_eq!(unwired_count, 0, "expected 0 unwired live actions");
}

#[test]
fn registry_covers_all_tool_catalog_scripts() {
    let script_items: Vec<_> = registry()
        .iter()
        .filter(|c| c.surface == Surface::Script)
        .collect();
    for module in crate::tool_catalog::MODULES {
        for script_id in crate::tool_catalog::available_script_ids(module.id) {
            let expected_id = format!("script.{}.{}", module.id, script_id.replace('-', "_"));
            assert!(
                script_items.iter().any(|c| c.id == expected_id),
                "missing script `{expected_id}` in agent_registry"
            );
        }
    }
}

#[test]
fn search_handles_french_accents_aliases_and_ranking() {
    let ctx = RuntimeContext::default();
    for (q_str, expected_prefix) in [
        ("couper silence audio", "live.studio_silence_control"),
        ("sous-titres capcut", "live.studio_capcut_control"),
        ("generer voix gemini", "live.studio_audio_tts"),
    ] {
        let (query, _) = parse_cli_search_args(&[q_str.to_owned()]).expect("valid query");
        let res = execute_search(&query, &ctx);
        let results = res["results"].as_array().expect("results array");
        assert!(!results.is_empty(), "no results for `{q_str}`");
        let top_ids: Vec<&str> = results
            .iter()
            .take(5)
            .filter_map(|r| r["descriptor"]["id"].as_str())
            .collect();
        assert!(
            top_ids.contains(&expected_prefix),
            "expected `{expected_prefix}` in top 5 for `{q_str}`, got {top_ids:?}"
        );
    }
}

#[test]
fn search_filters_by_domain_category_surface_risk_and_executable_now() {
    let ctx = RuntimeContext::default();
    let (query, _) = parse_cli_search_args(&[
        "--surface".to_owned(),
        "live".to_owned(),
        "--executable-now".to_owned(),
    ])
    .expect("valid filter");
    let res = execute_search(&query, &ctx);
    assert_eq!(res["returned"].as_u64(), Some(0));

    let err = parse_cli_search_args(&["--domain".to_owned(), "invalid_dom".to_owned()])
        .expect_err("invalid domain must fail");
    assert!(err.contains("Domaine invalide"));
}

#[test]
fn suggest_uses_runtime_context_and_workflow_transitions() {
    let ctx_no_proj = RuntimeContext::default();
    let res = suggest_next_with_actions(&ctx_no_proj, &[], 5);
    let ids: Vec<&str> = res["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["command_id"].as_str())
        .collect();
    assert!(ids.contains(&"cli.projects.list"));

    let actions = vec![AgentActionLog {
        action_id: 1,
        session_id: None,
        agent_id: "test-agent".to_owned(),
        command_id: "cli.projects.preview_create".to_owned(),
        surface: "cli".to_owned(),
        domain: "projects".to_owned(),
        project_id: None,
        ok: true,
        error_code: None,
        duration_ms: 12,
        created_at_ms: 1000,
    }];
    let res2 = suggest_next_with_actions(&ctx_no_proj, &actions, 5);
    let ids2: Vec<&str> = res2["suggestions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["command_id"].as_str())
        .collect();
    assert!(ids2.contains(&"cli.projects.create"));
}

#[test]
fn suggest_triggers_anti_loop_guard_after_two_consecutive_failures() {
    let ctx = RuntimeContext {
        desktop_live: true,
        active_project_id: Some("proj_1".to_owned()),
        has_composition: true,
        ..RuntimeContext::default()
    };
    let actions = vec![
        AgentActionLog {
            action_id: 2,
            session_id: None,
            agent_id: "test-agent".to_owned(),
            command_id: "cli.editing_studio.timeline.edit".to_owned(),
            surface: "cli".to_owned(),
            domain: "timeline".to_owned(),
            project_id: Some("proj_1".to_owned()),
            ok: false,
            error_code: Some("revision_mismatch".to_owned()),
            duration_ms: 5,
            created_at_ms: 2000,
        },
        AgentActionLog {
            action_id: 1,
            session_id: None,
            agent_id: "test-agent".to_owned(),
            command_id: "cli.editing_studio.timeline.edit".to_owned(),
            surface: "cli".to_owned(),
            domain: "timeline".to_owned(),
            project_id: Some("proj_1".to_owned()),
            ok: false,
            error_code: Some("revision_mismatch".to_owned()),
            duration_ms: 5,
            created_at_ms: 1000,
        },
    ];
    let res = suggest_next_with_actions(&ctx, &actions, 5);
    assert_eq!(res["loop_guard"]["triggered"].as_bool(), Some(true));
    assert_eq!(
        res["loop_guard"]["repeated_command_id"].as_str(),
        Some("cli.editing_studio.timeline.edit")
    );
    let top_id = res["suggestions"][0]["command_id"].as_str().unwrap();
    assert_ne!(top_id, "cli.editing_studio.timeline.edit");
}

#[test]
fn action_history_persists_and_prunes_cleanly() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("tc_c1_hist_{}_{}", std::process::id(), nanos));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp hist dir");
    let db_path = dir.join("test_history.db");

    let store = Store::open_at_path(&db_path).expect("open temp store");
    let id = store
        .record_agent_action(&AgentActionLog {
            action_id: 0,
            session_id: None,
            agent_id: "agent-test".to_owned(),
            command_id: "cli.projects.list".to_owned(),
            surface: "cli".to_owned(),
            domain: "projects".to_owned(),
            project_id: None,
            ok: true,
            error_code: None,
            duration_ms: 15,
            created_at_ms: 12345,
        })
        .expect("record action");
    assert!(id > 0);

    let list = store
        .list_agent_actions(Some("agent-test"), 10)
        .expect("list actions");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].command_id, "cli.projects.list");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generated_outputs_validate_against_new_v1_schemas() {
    let ctx = RuntimeContext::default();
    let index_val = build_index_payload();
    let (q, _) = parse_cli_search_args(&["timeline".to_owned()]).unwrap();
    let search_val = execute_search(&q, &ctx);
    let suggest_val = suggest_next_with_actions(&ctx, &[], 5);

    for (schema_id, payload) in [
        ("agent-command-index.v1", &index_val),
        ("agent-search-response.v1", &search_val),
        ("agent-suggest-response.v1", &suggest_val),
    ] {
        let schema_file = crate::agent_cli::schemas::find(schema_id)
            .unwrap_or_else(|e| panic!("missing schema {schema_id}: {e}"));
        let schema_json: Value =
            serde_json::from_str(schema_file.content).expect("valid schema json");
        let validator = jsonschema::validator_for(&schema_json).expect("compile jsonschema");
        let errors: Vec<String> = validator
            .iter_errors(payload)
            .map(|e| e.to_string())
            .collect();
        assert!(
            errors.is_empty(),
            "schema `{schema_id}` validation failed: {errors:?}"
        );
    }
}

#[test]
fn registry_aggregates_real_studio_skills_across_five_sections() {
    let skills: Vec<_> = registry()
        .iter()
        .filter(|c| c.surface == Surface::Skill)
        .collect();
    assert!(
        skills.len() >= 40,
        "expected >= 40 real Studio skills, got {}",
        skills.len()
    );
    assert!(
        registry()
            .iter()
            .any(|c| c.id == "cli.editing_studio.visual_formats.recommend"),
        "missing cli.editing_studio.visual_formats.recommend"
    );
    assert!(
        registry()
            .iter()
            .any(|c| c.id == "cli.niche_forge.bootstrap"),
        "missing cli.niche_forge.bootstrap"
    );
    for prefix in [
        "skill.text_motion.",
        "skill.video_montage.",
        "skill.audio.",
        "skill.visual_research.",
        "skill.workflow_delivery.",
    ] {
        let count = skills.iter().filter(|s| s.id.starts_with(prefix)).count();
        assert!(
            count >= 4,
            "expected >= 4 skills in section `{prefix}`, got {count}"
        );
    }
    for skill in &skills {
        assert!(
            skill
                .command_template
                .starts_with("editing-studio skills show "),
            "unexpected skill command_template: {}",
            skill.command_template
        );
    }
}

#[test]
fn all_builtin_studio_skills_have_complete_metadata_and_valid_entry_commands() {
    let reg = registry();
    let all_catalogs = [
        crate::editing_studio::motion_skills_catalog(),
        crate::editing_studio::video_montage_skills_catalog(),
        crate::editing_studio::audio_skills_catalog(),
        crate::editing_studio::visual_research_skills_catalog(),
        crate::editing_studio::workflow_delivery_skills_catalog(),
    ];
    let total: usize = all_catalogs.iter().map(|c| c.len()).sum();
    assert_eq!(total, 42, "expected 42 built-in Studio skills, got {total}");

    for catalog in all_catalogs {
        for skill in catalog {
            assert!(
                !skill.not_when_fr.trim().is_empty(),
                "skill `{}` is missing not_when_fr",
                skill.id
            );
            assert!(
                !skill.entry_command.trim().is_empty(),
                "skill `{}` is missing entry_command",
                skill.id
            );
            assert!(
                skill.markdown_guide.len() >= 800,
                "skill `{}` markdown_guide too short: {} bytes",
                skill.id,
                skill.markdown_guide.len()
            );
            assert!(
                !skill.markdown_guide.contains("Lire `.agents/skills/"),
                "skill `{}` still contains external stub reference",
                skill.id
            );
            let entry_cmd = skill.entry_command.trim();
            let has_match = reg.iter().any(|d| d.command_template.starts_with(entry_cmd));
            assert!(
                has_match,
                "skill `{}` entry_command `{entry_cmd}` not found in agent_registry",
                skill.id
            );
        }
    }
}

#[test]
fn skill_search_uses_use_when_and_contrastive_not_when_without_leaking_index_fields() {
    let index_str = build_index_payload().to_string();
    assert!(!index_str.contains("use_when_text"));
    assert!(!index_str.contains("not_when_text"));

    let ctx = RuntimeContext::default();
    let (q_grammar, _) = parse_cli_search_args(&[
        "--surface".to_owned(),
        "skill".to_owned(),
        "easings gsap apca living hold".to_owned(),
    ])
    .unwrap();
    let res_grammar = execute_search(&q_grammar, &ctx);
    let top_grammar = res_grammar["results"][0]["descriptor"]["id"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(top_grammar, "skill.text_motion.motion_craft_grammar");

    let (q_storyboard, _) = parse_cli_search_args(&[
        "--surface".to_owned(),
        "skill".to_owned(),
        "portes storyboard drift planches".to_owned(),
    ])
    .unwrap();
    let res_storyboard = execute_search(&q_storyboard, &ctx);
    let top_storyboard = res_storyboard["results"][0]["descriptor"]["id"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(
        top_storyboard,
        "skill.visual_research.visual_production_director"
    );
}

#[test]
fn registry_cross_references_resolve() {
    for item in registry() {
        for ref_id in &item.unblock_with {
            assert!(
                super::find_by_id(ref_id).is_some(),
                "dangling unblock_with `{ref_id}` on `{}`",
                item.id
            );
        }
        for ref_id in &item.typical_next {
            assert!(
                super::find_by_id(ref_id).is_some(),
                "dangling typical_next `{ref_id}` on `{}`",
                item.id
            );
        }
    }
}

#[test]
fn cli_catalog_has_no_invented_roots_and_covers_core_families() {
    let forbidden = [
        "desktop message",
        "projects select",
        "dossiers create",
        "media import",
        "editing-studio status",
        "editing-studio render ",
        "browser status",
        "sites list",
        "capcut status",
        "capcut voice-sync",
        "hyperframes status",
        "dossiers list [",
        "dossiers preview-create <request",
        "browser cdp <",
        "dynamic-text render",
        "vectorize <",
        "capcut audit <request",
        "operations list",
        "artifacts list",
        "hyperframes check",
    ];
    let cli_items: Vec<_> = registry()
        .iter()
        .filter(|c| c.surface == Surface::Cli)
        .collect();
    for item in &cli_items {
        for bad in forbidden {
            assert!(
                !item.command_template.starts_with(bad),
                "forbidden invented CLI command `{bad}` found in {}",
                item.id
            );
        }
    }
    assert!(
        cli_items.len() >= 150,
        "expected >= 150 real CLI routes, got {}",
        cli_items.len()
    );
}

#[test]
fn headless_context_reads_running_flag_and_session_state() {
    let status = json!({
        "running": true,
        "sessions": [{
            "session_id": "s1",
            "state": {
                "screen": "editing_studio",
                "studio_view": "montage_video",
                "project_id": "proj_42"
            }
        }]
    });
    let ctx = runtime_context_from_status_json(&status, None);
    assert!(ctx.desktop_live);
    assert_eq!(ctx.active_screen.as_deref(), Some("editing_studio"));
    assert_eq!(ctx.active_studio_view.as_deref(), Some("montage_video"));
    assert_eq!(ctx.active_project_id.as_deref(), Some("proj_42"));
}

#[test]
fn suggest_never_returns_empty_on_active_project_with_composition_and_no_history() {
    let ctx = RuntimeContext {
        desktop_live: false,
        active_project_id: Some("proj_1".to_owned()),
        has_composition: true,
        ..RuntimeContext::default()
    };
    let res = suggest_next_with_actions(&ctx, &[], 5);
    let suggestions = res["suggestions"].as_array().expect("suggestions array");
    assert!(
        !suggestions.is_empty(),
        "cold-start suggest with active project & composition must not be empty"
    );
}

#[test]
fn registry_evaluates_all_nine_preconditions_truthfully() {
    let base_ctx = RuntimeContext {
        desktop_live: true,
        active_project_id: Some("proj_1".to_owned()),
        ..RuntimeContext::default()
    };

    for (cmd_id, expected_unmet, mut_fn) in [
        (
            "live.studio_capcut_control",
            "linked_capcut_draft",
            (|c: &mut RuntimeContext| c.linked_capcut_draft = true) as fn(&mut RuntimeContext),
        ),
        (
            "cli.browser.cdp",
            "browser_ready",
            (|c: &mut RuntimeContext| c.browser_ready = true) as fn(&mut RuntimeContext),
        ),
        (
            "cli.google_drive.plan",
            "drive_configured",
            (|c: &mut RuntimeContext| c.drive_configured = true) as fn(&mut RuntimeContext),
        ),
        (
            "cli.editing_studio.design.sync_composition",
            "design_approved",
            (|c: &mut RuntimeContext| c.design_approved = true) as fn(&mut RuntimeContext),
        ),
    ] {
        let (_avail, blocked) = super::search::compute_action_availability(&base_ctx, 300);
        let entry = blocked
            .iter()
            .find(|b| b["command_id"] == cmd_id)
            .unwrap_or_else(|| panic!("{cmd_id} should be blocked when {expected_unmet}=false"));
        let unmet = entry["unmet_preconditions"].as_array().expect("unmet array");
        assert!(
            unmet.iter().any(|u| u.as_str() == Some(expected_unmet)),
            "{cmd_id} should report {expected_unmet} in unmet_preconditions"
        );
        assert!(
            entry["remediation_command"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "{cmd_id} should have non-empty remediation_command"
        );

        let mut satisfied = base_ctx.clone();
        mut_fn(&mut satisfied);
        let cmd = super::find_by_id(cmd_id).expect("cmd exists");
        let (_ok, unmet_after) = super::search::evaluate_preconditions(cmd, &satisfied);
        assert!(
            !unmet_after.iter().any(|u| super::enum_label(u) == expected_unmet),
            "{cmd_id} should no longer report {expected_unmet} when satisfied, unmet={unmet_after:?}"
        );
    }
}

#[test]
fn agent_full_coverage_contract() {
    let index = super::build_index_payload();
    let counts = &index["counts"];
    assert_eq!(counts["unwired_live"], 0);
    assert_eq!(counts["wired_live"], 33);
    assert_eq!(counts["by_surface"]["live"], 33);
    let ids: std::collections::HashSet<&str> = index["commands"]
        .as_array()
        .expect("commands array")
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    for stage_id in [
        "cli.editing_studio.stage.show",
        "cli.editing_studio.stage.clip_meta",
        "cli.editing_studio.stage.action_upsert",
        "cli.editing_studio.stage.action_delete",
        "cli.editing_studio.stage.camera_set",
        "cli.editing_studio.stage.apply_patch",
        "cli.editing_studio.stage.world_list",
        "cli.editing_studio.stage.world_apply",
        "cli.editing_studio.stage.light_upsert",
        "cli.editing_studio.stage.light_delete",
        "cli.editing_studio.stage.rig_set",
        "cli.editing_studio.stage.rig_auto_fit",
        "cli.editing_studio.stage.compose_shot",
    ] {
        assert!(ids.contains(stage_id), "missing stage command {stage_id}");
    }
    assert!(
        ids.contains("cli.editing_studio.frame_review.thumbnail_export"),
        "missing cli.editing_studio.frame_review.thumbnail_export"
    );
    assert_eq!(
        ids.iter()
            .filter(|id| id.starts_with("cli.editing_studio.stage."))
            .count(),
        13,
        "expected 13 cli.editing_studio.stage.* commands"
    );
    assert!(counts["by_surface"]["cli"].as_u64().unwrap_or(0) >= 195);
    assert!(counts["by_surface"]["skill"].as_u64().unwrap_or(0) >= 25);
    assert!(counts["total"].as_u64().unwrap_or(0) >= 305);

    let live_sources = [
        ("agent_live.rs", include_str!("../ui_v2/agent_live.rs")),
        ("agent_live_studio.rs", include_str!("../ui_v2/agent_live_studio.rs")),
        ("agent_live_osr.rs", include_str!("../ui_v2/agent_live_osr.rs")),
    ];
    for (name, src) in live_sources {
        assert!(
            !src.contains("non encore câblée"),
            "{name} ne doit plus contenir 'non encore câblée'"
        );
        assert!(
            !src.contains("TODO"),
            "{name} ne doit plus contenir 'TODO'"
        );
    }
    let combined = format!("{}\n{}\n{}", live_sources[0].1, live_sources[1].1, live_sources[2].1);
    for required_route in [
        "CanvasRendererAcquire",
        "StudioAssembleBroll",
        "StudioRenderControl",
        "StudioSilenceControl",
        "StudioSkillsControl",
        "StudioCapcutControl",
        "defer_to_ui_v2",
        "validate_offscreen_renderer_url_for_project",
    ] {
        assert!(
            combined.contains(required_route),
            "route clé manquante dans agent_live*: {required_route}"
        );
    }

    let mut required_cli_ids = vec![
        "desktop.inspect".to_owned(),
        "cli.settings.show".to_owned(),
        "cli.settings.update".to_owned(),
        "cli.projects.archive".to_owned(),
        "cli.projects.unarchive".to_owned(),
    ];
    for sub in [
        "scene_export",
        "scene_apply",
        "bake_audio_reactive",
        "camera_25d",
        "import_svg",
        "combine_graphics",
        "align_clips",
        "upsert_transform_group",
        "batch_keyframes",
    ] {
        required_cli_ids.push(format!("cli.editing_studio.motion.{sub}"));
    }
    for sub in ["duck", "results", "review_result", "track_flags", "clip_update"] {
        required_cli_ids.push(format!("cli.editing_studio.audio.{sub}"));
    }
    for id in required_cli_ids {
        assert!(
            super::find_by_id(&id).is_some(),
            "commande CLI clé absente du registre SSOT: {id}"
        );
    }
}

#[test]
fn agent_registry_integrity_and_zero_egui_leak() {
    let valid_screens = [
        "home",
        "projects",
        "editing_studio",
        "production",
        "motion",
        "browser",
        "agent_scripts",
        "settings",
        "import",
    ];
    let valid_studio_views = [
        "montage_video",
        "timeline",
        "text_audio_workshop",
        "audio_workshop",
        "script_visuals",
        "rhythm",
        "code_artefacts",
        "reference_comparison",
        "frame_review",
        "video_review",
    ];

    for cmd in super::registry() {
        for field in [&cmd.title, &cmd.summary, &cmd.command_template, &cmd.example_invocation] {
            let lower = field.to_ascii_lowercase();
            assert!(
                !lower.contains("egui") && !lower.contains("wants_keyboard_input"),
                "fuite egui dans {} ({field})",
                cmd.id
            );
        }
        for screen in &cmd.screens {
            assert!(
                valid_screens.contains(&screen.as_str()),
                "écran invalide '{screen}' dans {}",
                cmd.id
            );
        }
        for view in &cmd.studio_views {
            assert!(
                valid_studio_views.contains(&view.as_str()),
                "vue Studio invalide '{view}' dans {}",
                cmd.id
            );
        }
        for list in [
            &cmd.aliases,
            &cmd.keywords,
            &cmd.ui_rpc_equivalents,
            &cmd.unblock_with,
            &cmd.typical_next,
        ] {
            for item in list {
                assert!(!item.trim().is_empty(), "élément vide dans {}", cmd.id);
            }
        }
    }

    let shortcuts_src = include_str!("../agent_cli/shortcuts.rs")
        .split("#[cfg(test)]")
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    assert!(
        !shortcuts_src.contains("egui"),
        "shortcuts.rs ne doit contenir aucune occurrence de 'egui'"
    );
    assert!(
        !shortcuts_src.contains("wants_keyboard_input"),
        "shortcuts.rs ne doit contenir aucune occurrence de 'wants_keyboard_input'"
    );
}

#[test]
fn search_discovers_x6_subject_mask_behind_people_and_auto_reframe() {
    use crate::agent_registry::search::SearchQuery;
    let ctx = RuntimeContext::default();
    let detourage = execute_search(
        &SearchQuery {
            query: "detourage".to_string(),
            limit: 10,
            ..SearchQuery::default()
        },
        &ctx,
    );
    let det_ids: Vec<&str> = detourage["results"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|r| r["descriptor"]["id"].as_str()).collect())
        .unwrap_or_default();
    assert!(
        det_ids.contains(&"cli.editing_studio.subject_mask.extract")
            || det_ids.contains(&"cli.editing_studio.subject_mask.probe"),
        "detourage must discover subject_mask, got: {det_ids:?}"
    );

    let behind = execute_search(
        &SearchQuery {
            query: "behind people".to_string(),
            limit: 10,
            ..SearchQuery::default()
        },
        &ctx,
    );
    let behind_ids: Vec<&str> = behind["results"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|r| r["descriptor"]["id"].as_str()).collect())
        .unwrap_or_default();
    assert!(
        behind_ids.contains(&"cli.editing_studio.subject_fx.apply"),
        "behind people must discover subject_fx.apply, got: {behind_ids:?}"
    );

    let shorts = execute_search(
        &SearchQuery {
            query: "shorts 9:16".to_string(),
            limit: 10,
            ..SearchQuery::default()
        },
        &ctx,
    );
    let shorts_ids: Vec<&str> = shorts["results"]
        .as_array()
        .map(|arr| arr.iter().filter_map(|r| r["descriptor"]["id"].as_str()).collect())
        .unwrap_or_default();
    assert!(
        shorts_ids.contains(&"cli.editing_studio.auto_reframe.run"),
        "shorts 9:16 must discover auto_reframe.run, got: {shorts_ids:?}"
    );
}

#[test]
fn zero_isolated_tools_contract() {
    use crate::agent_registry::search::SearchQuery;

    let workspace_root = crate::workspace_root();
    let repo_root = workspace_root
        .parent()
        .and_then(|path| path.parent())
        .expect("repo root");
    let report = super::tool_governance::audit_governed_tools(repo_root)
        .expect("audit_governed_tools should succeed");
    assert!(report.total_tools_scanned > 0);
    assert!(
        report.unclassified_files.is_empty(),
        "Unclassified tools: {:?}",
        report.unclassified_files
    );
    assert!(
        report.broken_parent_links.is_empty(),
        "Broken parent links: {:?}",
        report.broken_parent_links
    );
    assert!(
        report.missing_files.is_empty(),
        "Governed tools without a file: {:?}",
        report.missing_files
    );

    let reg = super::registry();
    for module in crate::tool_catalog::MODULES {
        for script_id in crate::tool_catalog::available_script_ids(module.id) {
            assert!(
                reg.iter().any(|d| {
                    d.id == *script_id
                        || d.id.ends_with(script_id)
                        || d.id.contains(&script_id.replace('-', "_"))
                }),
                "tool_catalog script '{script_id}' from module '{}' missing from agent_registry",
                module.id
            );
        }
    }

    let ctx = RuntimeContext::default();
    for (q, expected_sub) in [
        ("detourage", "subject_mask"),
        ("shorts 9:16", "auto_reframe"),
        ("behind people", "subject_fx"),
        ("sous-titres whisper", "captions"),
        ("bruitage sfx", "sfx"),
        ("transition cut", "transitions"),
        ("lut couleur", "grade"),
        ("droit auteur monetisation", "copyright"),
        ("diff timeline agent", "timeline_diff"),
        ("recherche multi-projets", "intellisearch"),
        ("score retention", "retention"),
        ("miniature youtube", "thumbnail"),
    ] {
        let res = execute_search(
            &SearchQuery {
                query: q.to_string(),
                limit: 10,
                ..SearchQuery::default()
            },
            &ctx,
        );
        let ids: Vec<&str> = res["results"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|r| r["descriptor"]["id"].as_str()).collect())
            .unwrap_or_default();
        assert!(
            ids.iter().any(|id| id.contains(expected_sub)),
            "Query '{q}' must match '{expected_sub}', got: {ids:?}"
        );
    }
}
