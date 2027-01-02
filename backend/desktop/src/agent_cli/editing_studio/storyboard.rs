//! Sous-commandes CLI `editing-studio storyboard *` pour les agents IA.
//!
//! Sécurité stricte : aucune commande CLI ne peut enregistrer une validation humaine
//! ni désactiver la pause après storyboard sans `--user-authorization`.
//! Les agents doivent générer des planches-contacts PNG fraîches (`render-sheet`)
//! avant de pouvoir poser un verdict `agent_audited` (`audit-mark`).

use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use crate::active_planner::store::ActivePlannerStore;
use crate::agent_cli::print_json;
use crate::editing_studio::storyboard::check::{
    StoryboardCheckOptions, StoryboardGateMode, detect_montage_drift,
    evaluate_storyboard_with_options,
};
use crate::editing_studio::storyboard::sheet::{
    build_animatic_plan, default_storyboard_zip_filename, export_storyboard_images_zip,
    render_storyboard_sheets, storyboard_cache_dir,
};
use crate::editing_studio::storyboard::store::StoryboardStore;
use crate::editing_studio::storyboard::{
    StoryboardPlanMetaInput, StoryboardPlanView, compute_plans_aggregate_hash,
    compute_voice_duration_us, count_open_blocking_comments, normalize_storyboard_pause_mode,
    storyboard_pause_mode_from_bool,
};
use crate::editing_studio::{ScriptVisualDocument, StudioStore, voice_image};
use crate::ui_bridge::studio_storyboard::{
    build_board_state, build_board_state_without_previews, create_storyboard_review_decision,
    load_context, pick_effective_composition, read_storyboard_pause_mode,
    write_storyboard_pause_mode,
};

pub(super) fn resolve_effective_composition_id(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<String, String> {
    let store = StudioStore::open()?;
    let compositions = store.list_compositions(project_id)?;
    let (_, effective_comp_id) = pick_effective_composition(compositions, composition_id);
    Ok(effective_comp_id)
}

pub const COMMANDS: &[&str] = &[
    "editing-studio storyboard state <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard upsert-plans <request.json>",
    "editing-studio storyboard check <project-id> [--composition-id <id>] [--act <act-id>] [--for-transfer] [--gate-a|--gate-b]",
    "editing-studio storyboard present <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard events <project-id> [--composition-id <id>] [--after <seq>] [--wait-ms <ms>]",
    "editing-studio storyboard claim-next <project-id> [--composition-id <id>] [--agent-id <id>]",
    "editing-studio storyboard submit <project-id> <comment-id> --explanation <text> [--agent-id <id>]",
    "editing-studio storyboard require-approved <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]",
    "editing-studio storyboard render-sheet <project-id> [--composition-id <id>] [--act <act-id>] [--per-page <n>] [--width <px>]",
    "editing-studio storyboard export-zip <project-id> [--composition-id <id>] [--act <act-id>] [--out <path.zip>] [--width <px>]",
    "editing-studio storyboard animatic <project-id> [--composition-id <id>]",
    "editing-studio storyboard drift <project-id> [--composition-id <id>]",
    "editing-studio storyboard policy <project-id> [--pause <true|false>|--mode <off|hook_only|full_board>] [--user-authorization <raison>]",
];

pub fn handle(args: &[String]) -> Result<(), String> {
    match args {
        [cmd, project_id, rest @ ..] if cmd == "state" => cmd_state(project_id, rest),
        [cmd, req_path] if cmd == "upsert-plans" => cmd_upsert_plans(req_path),
        [cmd, project_id, rest @ ..] if cmd == "check" => cmd_check(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "present" => cmd_present(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "events" => cmd_events(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "claim-next" => cmd_claim_next(project_id, rest),
        [cmd, project_id, comment_id, rest @ ..] if cmd == "submit" => {
            cmd_submit(project_id, comment_id, rest)
        }
        [cmd, project_id, rest @ ..] if cmd == "require-approved" => {
            cmd_require_approved(project_id, rest)
        }
        [cmd, project_id, rest @ ..] if cmd == "audit-mark" => cmd_audit_mark(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "render-sheet" => cmd_render_sheet(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "export-zip" => cmd_export_zip(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "animatic" => cmd_animatic(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "drift" => cmd_drift(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "policy" => cmd_policy(project_id, rest),
        _ => Err(format!(
            "Usage: editing-studio storyboard <subcommand>. Commandes:\n{}",
            COMMANDS.join("\n")
        )),
    }
}

/// Retourne un avertissement non bloquant `STORYBOARD_BYPASS_DETECTED` côté CLI
/// si un agent modifie la timeline (`timeline edit` / `motion craft`) alors que le projet
/// a un plan actif dont l'étape `11 · visual_coverage_check` n'est pas encore `done`.
pub fn storyboard_bypass_warning(project_id: &str) -> Option<Value> {
    let mut store = ActivePlannerStore::open().ok()?;
    let detail = store.show_plan(project_id).ok()?;
    let step11 = detail
        .steps
        .iter()
        .find(|s| s.step_key == "visual_coverage_check")?;
    if matches!(step11.status.as_str(), "done" | "skipped") {
        return None;
    }
    Some(json!({
        "code": "STORYBOARD_BYPASS_DETECTED",
        "severity": "warning",
        "stepKey": "visual_coverage_check",
        "stepStatus": step11.status,
        "message": "Modification timeline/motion effectuée avant validation de la Porte B Storyboard (étape 11 · visual_coverage_check). Exécute `editing-studio storyboard render-sheet`, `audit-mark` et `drift` avant clôture."
    }))
}

pub(super) fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn cmd_state(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    print_json(&state)
}

fn cmd_upsert_plans(req_path: &str) -> Result<(), String> {
    let raw = fs::read_to_string(req_path)
        .map_err(|e| format!("Lecture impossible ({req_path}) : {e}"))?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let payload: Value =
        serde_json::from_str(trimmed).map_err(|e| format!("JSON storyboard invalide : {e}"))?;
    let project_id = payload["projectId"]
        .as_str()
        .or_else(|| payload["project_id"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("projectId requis dans request.json.")?;
    let explicit_comp_id = payload["compositionId"]
        .as_str()
        .or_else(|| payload["composition_id"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let comp_id = resolve_effective_composition_id(project_id, explicit_comp_id)?;
    let plans: Vec<StoryboardPlanMetaInput> = serde_json::from_value(payload["plans"].clone())
        .map_err(|e| format!("Champ `plans` invalide : {e}"))?;

    let mut store = StoryboardStore::open()?;
    let count = store.upsert_plans(project_id, &comp_id, &plans)?;
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "compositionId": comp_id,
        "upsertedCount": count,
    }))
}

fn cmd_check(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let for_transfer = has_flag(args, "--for-transfer");
    let gate_mode = if has_flag(args, "--gate-a") {
        StoryboardGateMode::IntentionGateA
    } else if has_flag(args, "--gate-b") {
        StoryboardGateMode::IllustratedGateB
    } else {
        StoryboardGateMode::Standard
    };
    let mut state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    let (doc, comp, _) =
        load_context(project_id, Some(&state.composition_id)).map_err(|(_, msg)| msg)?;
    let voice_duration_us = compute_voice_duration_us(comp.as_ref(), &doc);
    let open_blocking_comment_count = count_open_blocking_comments(&state.comments);
    let has_fresh_sheet = if gate_mode == StoryboardGateMode::IllustratedGateB {
        let sb = StoryboardStore::open()?;
        let expected_hash = compute_plans_aggregate_hash(&state.plans, act_id.as_deref());
        let act_scope = act_id.as_deref().unwrap_or("all");
        Some(
            sb.latest_fresh_sheet_render(project_id, &state.composition_id, act_scope, &expected_hash)?
                .is_some(),
        )
    } else {
        None
    };
    let report = evaluate_storyboard_with_options(
        &mut state.plans,
        &StoryboardCheckOptions {
            act_filter: act_id.as_deref(),
            pause_mode: &state.storyboard_pause_mode,
            for_transfer_or_export: for_transfer,
            gate_mode,
            voice_duration_us,
            has_fresh_sheet,
            open_blocking_comment_count,
        },
    );
    print_json(&report)
}

fn cmd_present(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    let decision_id = if state.check.pause_required {
        create_storyboard_review_decision(project_id, &state, act_id.as_deref(), "cli_agent")
    } else {
        None
    };
    let mut sb = StoryboardStore::open()?;
    let seq = sb.emit_event(
        project_id,
        &state.composition_id,
        "storyboard.presented",
        "agent",
        &json!({
            "actId": act_id,
            "planCount": state.plans.len(),
            "pauseAfterStoryboard": state.pause_after_storyboard,
            "storyboardPauseMode": state.storyboard_pause_mode,
            "attentionCount": state.attention_plan_ids.len(),
            "decisionId": decision_id,
        }),
    )?;
    let first_sec = state
        .plans
        .iter()
        .find(|p| state.attention_plan_ids.iter().any(|id| id == &p.plan_id))
        .or_else(|| state.plans.first())
        .map(|p| (p.start_us.max(0) as f64) / 1_000_000.0)
        .unwrap_or(0.0);
    print_json(&json!({
        "ok": true,
        "eventSeq": seq,
        "projectId": project_id,
        "compositionId": state.composition_id,
        "pauseAfterStoryboard": state.pause_after_storyboard,
        "storyboardPauseMode": state.storyboard_pause_mode,
        "readyForProduction": state.check.ready_for_production,
        "decisionId": decision_id,
        "studioView": "script_visuals",
        "section": "storyboard",
        "openAnimatic": true,
        "targetTimecodeSec": first_sec,
    }))
}

fn cmd_events(project_id: &str, args: &[String]) -> Result<(), String> {
    let explicit_comp = flag_value(args, "--composition-id");
    let comp_id = resolve_effective_composition_id(project_id, explicit_comp.as_deref())?;
    let after: i64 = flag_value(args, "--after")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let wait_ms: u64 = flag_value(args, "--wait-ms")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        .min(30_000);

    let sb = StoryboardStore::open()?;
    let deadline = Instant::now() + Duration::from_millis(wait_ms);
    loop {
        let events = sb.list_events_after(project_id, &comp_id, after, 100)?;
        if !events.is_empty() || Instant::now() >= deadline {
            let last_seq = events.last().map(|e| e.seq).unwrap_or(after);
            return print_json(&json!({
                "ok": true,
                "compositionId": comp_id,
                "after": after,
                "lastSeq": last_seq,
                "events": events,
            }));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn cmd_claim_next(project_id: &str, args: &[String]) -> Result<(), String> {
    let explicit_comp = flag_value(args, "--composition-id");
    let comp_id = resolve_effective_composition_id(project_id, explicit_comp.as_deref())?;
    let agent_id = flag_value(args, "--agent-id").unwrap_or_else(|| "cli_agent".to_owned());
    let mut sb = StoryboardStore::open()?;
    let claimed = sb.claim_next_comment(project_id, &comp_id, &agent_id)?;
    print_json(&json!({ "ok": true, "compositionId": comp_id, "comment": claimed }))
}

fn cmd_submit(project_id: &str, comment_id: &str, args: &[String]) -> Result<(), String> {
    let explanation = flag_value(args, "--explanation")
        .ok_or("L'option --explanation <texte> est requise pour soumettre une correction.")?;
    let agent_id = flag_value(args, "--agent-id").unwrap_or_else(|| "cli_agent".to_owned());
    let after_fp = flag_value(args, "--after-fingerprint");
    let mut sb = StoryboardStore::open()?;
    let comment =
        sb.submit_correction(project_id, comment_id, &agent_id, &explanation, after_fp.as_deref())?;
    print_json(&json!({ "ok": true, "comment": comment }))
}

fn cmd_require_approved(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let mut state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    let report = evaluate_storyboard_with_options(
        &mut state.plans,
        &StoryboardCheckOptions {
            act_filter: act_id.as_deref(),
            pause_mode: &state.storyboard_pause_mode,
            for_transfer_or_export: false,
            gate_mode: StoryboardGateMode::Standard,
            voice_duration_us: None,
            has_fresh_sheet: None,
            open_blocking_comment_count: 0,
        },
    );
    if report.pause_required {
        return Err(format!(
            "PAUSE_AFTER_STORYBOARD: {} plan(s) attendent la validation humaine avant de continuer (mode: {}).",
            report.unapproved_count, state.storyboard_pause_mode
        ));
    }
    print_json(&json!({
        "ok": true,
        "approvedOrAutoContinue": true,
        "pauseAfterStoryboard": state.pause_after_storyboard,
        "storyboardPauseMode": state.storyboard_pause_mode,
        "unapprovedCount": report.unapproved_count,
    }))
}

fn audit_mark_plans(
    store: &mut StoryboardStore,
    project_id: &str,
    composition_id: &str,
    plans: &[StoryboardPlanView],
    act_filter: Option<&str>,
    note: &str,
) -> Result<usize, String> {
    let mut marked = 0usize;
    for plan in plans {
        if act_filter.is_some_and(|a| a != "all" && plan.act_id != a) {
            continue;
        }
        store.record_verdict(
            project_id,
            composition_id,
            &plan.plan_id,
            "agent",
            "agent_audited",
            &plan.fingerprint,
            note,
        )?;
        marked += 1;
    }
    Ok(marked)
}

/// Valide les préconditions strictes d'`audit-mark` (non vide, 0 erreur structurelle,
/// planche-contact PNG fraîche enregistrée pour l'empreinte courante) avant de poser
/// `agent_audited` sur les plans ciblés.
pub(crate) fn validate_and_audit_mark_plans(
    store: &mut StoryboardStore,
    project_id: &str,
    composition_id: &str,
    plans: &mut [StoryboardPlanView],
    act_filter: Option<&str>,
    pause_mode: &str,
    note: &str,
) -> Result<(usize, String, String), String> {
    let scoped_count = plans
        .iter()
        .filter(|p| act_filter.is_none_or(|a| a == "all" || p.act_id == a))
        .count();
    if scoped_count == 0 {
        return Err("STORYBOARD_EMPTY: aucun plan à auditer pour cette portée.".to_owned());
    }
    let open_comments = store.list_comments(project_id, composition_id)?;
    let open_blocking_comment_count = count_open_blocking_comments(&open_comments);
    if open_blocking_comment_count > 0 {
        return Err(format!(
            "OPEN_COMMENTS_BLOCKING: {open_blocking_comment_count} remarque(s) humaine(s) de correction ou refonte restent ouvertes. Traite-les avant `audit-mark`."
        ));
    }
    let check = evaluate_storyboard_with_options(
        plans,
        &StoryboardCheckOptions {
            act_filter,
            pause_mode,
            for_transfer_or_export: false,
            gate_mode: StoryboardGateMode::Standard,
            voice_duration_us: None,
            has_fresh_sheet: None,
            open_blocking_comment_count,
        },
    );
    if !check.errors.is_empty() {
        let codes: Vec<&str> = check.errors.iter().map(|e| e.code.as_str()).collect();
        return Err(format!(
            "STORYBOARD_AUDIT_BLOCKED: corrige d'abord les erreurs structurelles ({}) avant `audit-mark`.",
            codes.join(", ")
        ));
    }
    let expected_hash = compute_plans_aggregate_hash(plans, act_filter);
    let act_scope = act_filter.unwrap_or("all");
    let Some(sheet_render) =
        store.latest_fresh_sheet_render(project_id, composition_id, act_scope, &expected_hash)?
    else {
        return Err(format!(
            "SHEET_MISSING_OR_STALE: génère d'abord une planche-contact PNG fraîche via `editing-studio storyboard render-sheet {project_id}` avant `audit-mark`."
        ));
    };
    let marked = audit_mark_plans(store, project_id, composition_id, plans, act_filter, note)?;
    Ok((marked, expected_hash, sheet_render.render_id))
}

/// Une note « OK » ne vaut rien si les phrases ne disent pas ce qu'elles montrent.
fn refuse_audit_without_contracts(project_id: &str, composition_id: &str) -> Result<(), String> {
    let document = StudioStore::open()?
        .load_script_visual_document_for_composition(project_id, Some(composition_id))?
        .unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(project_id, Some(composition_id))
        });
    let findings = voice_image::contract::check_contracts(&document);
    if findings.is_empty() {
        return Ok(());
    }
    Err(format!(
        "VOICE_IMAGE_CONTRACT_REQUIRED: {}",
        voice_image::summarize(&findings)
    ))
}

fn cmd_audit_mark(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let note = flag_value(args, "--note").unwrap_or_default();
    let mut state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    refuse_audit_without_contracts(project_id, &state.composition_id)?;
    let mut sb = StoryboardStore::open()?;
    let (marked, expected_hash, sheet_render_id) = validate_and_audit_mark_plans(
        &mut sb,
        project_id,
        &state.composition_id,
        &mut state.plans,
        act_id.as_deref(),
        &state.storyboard_pause_mode,
        &note,
    )?;
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "compositionId": state.composition_id,
        "actorKind": "agent",
        "verdict": "agent_audited",
        "markedCount": marked,
        "planFingerprintsHash": expected_hash,
        "sheetRenderId": sheet_render_id,
    }))
}

fn cmd_render_sheet(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let per_page: usize = flag_value(args, "--per-page")
        .and_then(|v| v.parse().ok())
        .unwrap_or(12);
    let width: u32 = flag_value(args, "--width")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1920);
    let state =
        build_board_state_without_previews(project_id, comp_id.as_deref(), act_id.as_deref())
            .map_err(|(_, msg)| msg)?;
    let filtered: Vec<_> = state
        .plans
        .into_iter()
        .filter(|p| act_id.as_deref().is_none_or(|a| a == "all" || p.act_id == a))
        .collect();
    let cache_dir = storyboard_cache_dir(project_id);
    let report = render_storyboard_sheets(
        &cache_dir,
        project_id,
        &state.composition_id,
        &state.aspect_ratio,
        &filtered,
        per_page,
        width,
    )?;
    let mut sb = StoryboardStore::open()?;
    let act_scope = act_id.as_deref().unwrap_or("all");
    let rec = sb.record_sheet_render(
        project_id,
        &state.composition_id,
        act_scope,
        &report.plan_fingerprints_hash,
        &report,
    )?;
    let mut out = serde_json::to_value(&report).map_err(|e| e.to_string())?;
    if let Some(obj) = out.as_object_mut() {
        obj.insert("renderId".to_owned(), json!(rec.render_id));
        obj.insert("actScope".to_owned(), json!(rec.act_scope));
    }
    print_json(&out)
}

fn cmd_export_zip(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let width: u32 = match flag_value(args, "--width") {
        Some(raw) => raw.parse::<u32>().map_err(|_| {
            format!("Valeur --width invalide : {raw} (entier positif attendu entre 320 et 1920).")
        })?,
        None => 960,
    };
    let state =
        build_board_state_without_previews(project_id, comp_id.as_deref(), act_id.as_deref())
            .map_err(|(_, msg)| msg)?;
    let filtered: Vec<_> = state
        .plans
        .into_iter()
        .filter(|p| act_id.as_deref().is_none_or(|a| a == "all" || p.act_id == a))
        .collect();
    if filtered.is_empty() {
        return Err(
            "STORYBOARD_EMPTY: aucun plan disponible dans le storyboard à exporter.".to_owned(),
        );
    }
    let cache_dir = storyboard_cache_dir(project_id);
    let raw_output = match flag_value(args, "--out") {
        Some(raw) => PathBuf::from(raw),
        None => cache_dir.join(default_storyboard_zip_filename(
            project_id,
            &state.composition_id,
            act_id.as_deref(),
        )),
    };
    let output_path = if raw_output
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    {
        raw_output
    } else {
        let mut os = raw_output.into_os_string();
        os.push(".zip");
        PathBuf::from(os)
    };
    let report = export_storyboard_images_zip(
        &cache_dir,
        &output_path,
        project_id,
        &state.composition_id,
        &state.aspect_ratio,
        &filtered,
        width,
    )?;
    print_json(&report)
}

fn cmd_animatic(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let state = build_board_state(project_id, comp_id.as_deref(), None).map_err(|(_, msg)| msg)?;
    let store = StudioStore::open()?;
    let comp = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|c| c.composition_id == state.composition_id);
    let doc = store
        .load_script_visual_document_for_composition(project_id, Some(&state.composition_id))?
        .unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(project_id, Some(&state.composition_id))
        });
    let cache_dir = storyboard_cache_dir(project_id);
    let plan = build_animatic_plan(
        &cache_dir,
        project_id,
        &state.composition_id,
        &doc,
        comp.as_ref(),
        &state.plans,
    )?;
    print_json(&plan)
}

fn cmd_drift(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let state = build_board_state(project_id, comp_id.as_deref(), None).map_err(|(_, msg)| msg)?;
    let store = StudioStore::open()?;
    let comp = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|c| c.composition_id == state.composition_id);
    let items = detect_montage_drift(&state.plans, comp.as_ref());
    print_json(&json!({ "ok": true, "count": items.len(), "items": items }))
}

pub(crate) fn parse_policy_change_authorization(
    current_mode: &str,
    requested_mode: &str,
    user_auth: Option<&str>,
) -> Result<(), String> {
    let auth_present = user_auth.is_some_and(|v| !v.trim().is_empty());
    if (requested_mode != current_mode || requested_mode == "off") && !auth_present {
        return Err(
            "USER_AUTHORIZATION_REQUIRED: seul l'utilisateur humain peut modifier ou désactiver la pause après storyboard. Passe `--user-authorization \"<raison explicite>\"` ou bascule l'interrupteur dans l'interface."
                .to_owned(),
        );
    }
    Ok(())
}

fn cmd_policy(project_id: &str, args: &[String]) -> Result<(), String> {
    let requested_mode = if let Some(raw_mode) = flag_value(args, "--mode") {
        Some(
            normalize_storyboard_pause_mode(&raw_mode)
                .ok_or_else(|| {
                    format!(
                        "Valeur --mode invalide : {raw_mode} (attendu off|hook_only|full_board)."
                    )
                })?
                .to_owned(),
        )
    } else if let Some(raw_pause) = flag_value(args, "--pause") {
        let enabled = match raw_pause.as_str() {
            "true" | "1" | "yes" | "oui" => true,
            "false" | "0" | "no" | "non" => false,
            other => {
                return Err(format!(
                    "Valeur --pause invalide : {other} (attendu true|false)."
                ));
            }
        };
        Some(storyboard_pause_mode_from_bool(enabled).to_owned())
    } else {
        None
    };

    let current = read_storyboard_pause_mode(project_id);
    if let Some(target_mode) = requested_mode {
        let user_auth = flag_value(args, "--user-authorization");
        parse_policy_change_authorization(&current, &target_mode, user_auth.as_deref())?;
        let saved = write_storyboard_pause_mode(project_id, &target_mode)?;
        return print_json(&json!({
            "ok": true,
            "projectId": project_id,
            "pauseAfterStoryboard": saved != "off",
            "storyboardPauseMode": saved,
        }));
    }
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "pauseAfterStoryboard": current != "off",
        "storyboardPauseMode": current,
    }))
}

#[cfg(test)]
mod tests {
    use super::{
        audit_mark_plans, parse_policy_change_authorization, validate_and_audit_mark_plans,
    };
    use crate::editing_studio::storyboard::derive_plans_from_document;
    use crate::editing_studio::storyboard::sheet::render_storyboard_sheets;
    use crate::editing_studio::storyboard::store::StoryboardStore;
    use crate::editing_studio::{
        ScriptVisualDocument, ScriptVisualPassage, VisualBeatRole, VisualDecision,
        VisualTargetMedium, VisualTimingBasis,
    };
    use std::collections::HashSet;
    use uuid::Uuid;

    fn doc_two_acts() -> ScriptVisualDocument {
        let mut doc = ScriptVisualDocument::new_for_composition("proj-am", Some("comp-1"));
        for (i, act_id) in ["act-1", "act-2"].into_iter().enumerate() {
            doc.passages.push(ScriptVisualPassage {
                passage_id: format!("p-{}", i + 1),
                start_char: i * 10,
                end_char: (i + 1) * 10,
                text: format!("Beat {}", i + 1),
                meaning: format!("Foyer {}", i + 1),
                intent: format!("Intention {}", i + 1),
                act_id: act_id.to_owned(),
                act_label: act_id.to_owned(),
                visual_role: VisualBeatRole::SchemaMotion,
                target_medium: VisualTargetMedium::MotionGraphic,
                recommended_skill: String::new(),
                visual_brief: String::new(),
                script_sha256: String::new(),
                word_cues: Vec::new(),
                start_us: Some((i as i64) * 3_000_000),
                end_us: Some(((i + 1) as i64) * 3_000_000),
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
    fn audit_mark_records_agent_audited_only_and_never_human_approved() {
        let root = std::env::temp_dir().join(format!("tc-sb-audit-mark-{}", Uuid::new_v4()));
        let mut store = StoryboardStore::open_at(&root).unwrap();
        let doc = doc_two_acts();
        let plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
        let marked = audit_mark_plans(&mut store, "proj-am", "comp-1", &plans, Some("act-1"), "OK")
            .unwrap();
        assert_eq!(marked, 1);

        let verdicts = store.list_verdicts("proj-am", "comp-1").unwrap();
        assert_eq!(verdicts.len(), 1);
        assert_eq!(verdicts[0].actor_kind, "agent");
        assert_eq!(verdicts[0].verdict, "agent_audited");

        let refreshed = derive_plans_from_document(&doc, None, &[], &verdicts, &[], &HashSet::new());
        assert_eq!(refreshed[0].approval_status, "agent_audited");
        assert!(!refreshed[0].human_approved);
        assert_eq!(refreshed[1].approval_status, "unreviewed");
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn validate_and_audit_mark_requires_fresh_sheet_and_invalidates_after_plan_edit() {
        let root = std::env::temp_dir().join(format!("tc-sb-audit-sheet-{}", Uuid::new_v4()));
        let mut store = StoryboardStore::open_at(&root).unwrap();
        let doc = doc_two_acts();
        let mut plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());

        // Sans planche PNG -> refusé SHEET_MISSING_OR_STALE
        let err = validate_and_audit_mark_plans(
            &mut store,
            "proj-am",
            "comp-1",
            &mut plans,
            None,
            "off",
            "Muet:OK",
        )
        .unwrap_err();
        assert!(err.starts_with("SHEET_MISSING_OR_STALE:"));

        // Après render-sheet -> réussi
        let sheet = render_storyboard_sheets(
            &root.join("sheets"),
            "proj-am",
            "comp-1",
            "16:9",
            &plans,
            12,
            960,
        )
        .unwrap();
        store
            .record_sheet_render(
                "proj-am",
                "comp-1",
                "all",
                &sheet.plan_fingerprints_hash,
                &sheet,
            )
            .unwrap();
        let (marked, _, render_id) = validate_and_audit_mark_plans(
            &mut store,
            "proj-am",
            "comp-1",
            &mut plans,
            None,
            "off",
            "Muet:OK",
        )
        .unwrap();
        assert_eq!(marked, 2);
        assert!(!render_id.is_empty());

        // Si un plan change d'empreinte -> audit-mark échoue de nouveau
        plans[0].fingerprint = "modified-fp".to_owned();
        let err2 = validate_and_audit_mark_plans(
            &mut store,
            "proj-am",
            "comp-1",
            &mut plans,
            None,
            "off",
            "Muet:OK",
        )
        .unwrap_err();
        assert!(err2.starts_with("SHEET_MISSING_OR_STALE:"));

        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn validate_and_audit_mark_blocks_on_open_blocking_comments() {
        use crate::editing_studio::storyboard::store::NewStoryboardComment;

        let root = std::env::temp_dir().join(format!("tc-sb-audit-comments-{}", Uuid::new_v4()));
        let mut store = StoryboardStore::open_at(&root).unwrap();
        let doc = doc_two_acts();
        let mut plans = derive_plans_from_document(&doc, None, &[], &[], &[], &HashSet::new());
        let sheet = render_storyboard_sheets(
            &root.join("sheets"),
            "proj-am",
            "comp-1",
            "16:9",
            &plans,
            12,
            960,
        )
        .unwrap();
        store
            .record_sheet_render(
                "proj-am",
                "comp-1",
                "all",
                &sheet.plan_fingerprints_hash,
                &sheet,
            )
            .unwrap();
        store
            .add_comment(&NewStoryboardComment {
                project_id: "proj-am".to_owned(),
                composition_id: "comp-1".to_owned(),
                scope_kind: "plan".to_owned(),
                target_ids: vec![plans[0].plan_id.clone()],
                act_id: Some("act-1".to_owned()),
                plan_id: Some(plans[0].plan_id.clone()),
                kind: "correct".to_owned(),
                body: "Corriger l'accroche".to_owned(),
                anchor: None,
                word_range: None,
                before_fingerprint: None,
            })
            .unwrap();

        let err = validate_and_audit_mark_plans(
            &mut store,
            "proj-am",
            "comp-1",
            &mut plans,
            None,
            "off",
            "Muet:OK",
        )
        .unwrap_err();
        assert!(err.starts_with("OPEN_COMMENTS_BLOCKING:"), "{err}");
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn policy_change_requires_explicit_user_authorization() {
        let err = parse_policy_change_authorization("full_board", "off", None).unwrap_err();
        assert!(err.starts_with("USER_AUTHORIZATION_REQUIRED:"));
        let err_empty = parse_policy_change_authorization("full_board", "off", Some(" ")).unwrap_err();
        assert!(err_empty.starts_with("USER_AUTHORIZATION_REQUIRED:"));
        assert!(
            parse_policy_change_authorization("full_board", "off", Some("Validé par l'utilisateur"))
                .is_ok()
        );
    }
}
