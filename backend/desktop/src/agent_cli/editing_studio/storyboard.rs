//! Sous-commandes CLI `editing-studio storyboard *` pour les agents IA.
//!
//! Sécurité stricte : aucune commande CLI ne peut enregistrer une validation humaine.
//! Les agents peuvent inspecter, enrichir les plans, rendre des planches-contacts PNG,
//! marquer un plan `hesitant` / `agent_audited`, traiter les remarques humaines et
//! vérifier si l'interrupteur `pauseAfterStoryboard` exige une attente.

use serde_json::{Value, json};
use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use crate::agent_cli::print_json;
use crate::editing_studio::storyboard::check::{detect_montage_drift, evaluate_storyboard};
use crate::editing_studio::storyboard::sheet::{
    build_animatic_plan, render_storyboard_sheets, storyboard_cache_dir,
};
use crate::editing_studio::storyboard::store::StoryboardStore;
use crate::editing_studio::storyboard::StoryboardPlanMetaInput;
use crate::editing_studio::{ScriptVisualDocument, StudioStore};
use crate::ui_bridge::studio_storyboard::{
    build_board_state, read_pause_after_storyboard, write_pause_after_storyboard,
};

pub const COMMANDS: &[&str] = &[
    "editing-studio storyboard state <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard upsert-plans <request.json>",
    "editing-studio storyboard check <project-id> [--composition-id <id>] [--act <act-id>] [--for-transfer]",
    "editing-studio storyboard present <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard events <project-id> [--composition-id <id>] [--after <seq>] [--wait-ms <ms>]",
    "editing-studio storyboard claim-next <project-id> [--composition-id <id>] [--agent-id <id>]",
    "editing-studio storyboard submit <project-id> <comment-id> --explanation <text> [--agent-id <id>]",
    "editing-studio storyboard require-approved <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio storyboard audit-mark <project-id> [--composition-id <id>] [--act <act-id>] [--note <text>]",
    "editing-studio storyboard render-sheet <project-id> [--composition-id <id>] [--act <act-id>] [--per-page <n>] [--width <px>]",
    "editing-studio storyboard animatic <project-id> [--composition-id <id>]",
    "editing-studio storyboard drift <project-id> [--composition-id <id>]",
    "editing-studio storyboard policy <project-id> [--pause <true|false>]",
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
        [cmd, project_id, rest @ ..] if cmd == "animatic" => cmd_animatic(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "drift" => cmd_drift(project_id, rest),
        [cmd, project_id, rest @ ..] if cmd == "policy" => cmd_policy(project_id, rest),
        _ => Err(format!(
            "Usage: editing-studio storyboard <subcommand>. Commandes:\n{}",
            COMMANDS.join("\n")
        )),
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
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
    let comp_id = payload["compositionId"]
        .as_str()
        .or_else(|| payload["composition_id"].as_str())
        .unwrap_or("main");
    let plans: Vec<StoryboardPlanMetaInput> = serde_json::from_value(payload["plans"].clone())
        .map_err(|e| format!("Champ `plans` invalide : {e}"))?;

    let mut store = StoryboardStore::open()?;
    let count = store.upsert_plans(project_id, comp_id, &plans)?;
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
    let mut state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    let report = evaluate_storyboard(
        &mut state.plans,
        act_id.as_deref(),
        state.pause_after_storyboard,
        for_transfer,
    );
    print_json(&report)
}

fn cmd_present(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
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
            "attentionCount": state.attention_plan_ids.len(),
        }),
    )?;
    print_json(&json!({
        "ok": true,
        "eventSeq": seq,
        "projectId": project_id,
        "compositionId": state.composition_id,
        "pauseAfterStoryboard": state.pause_after_storyboard,
        "readyForProduction": state.check.ready_for_production,
        "studioView": "script_visuals",
        "section": "storyboard",
    }))
}

fn cmd_events(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id").unwrap_or_else(|| "main".to_owned());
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
                "after": after,
                "lastSeq": last_seq,
                "events": events,
            }));
        }
        thread::sleep(Duration::from_millis(250));
    }
}

fn cmd_claim_next(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id").unwrap_or_else(|| "main".to_owned());
    let agent_id = flag_value(args, "--agent-id").unwrap_or_else(|| "cli_agent".to_owned());
    let mut sb = StoryboardStore::open()?;
    let claimed = sb.claim_next_comment(project_id, &comp_id, &agent_id)?;
    print_json(&json!({ "ok": true, "comment": claimed }))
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
    let report = evaluate_storyboard(
        &mut state.plans,
        act_id.as_deref(),
        state.pause_after_storyboard,
        false,
    );
    if report.pause_required {
        return Err(format!(
            "PAUSE_AFTER_STORYBOARD: {} plan(s) attendent la validation humaine avant de continuer.",
            report.unapproved_count
        ));
    }
    print_json(&json!({
        "ok": true,
        "approvedOrAutoContinue": true,
        "pauseAfterStoryboard": state.pause_after_storyboard,
        "unapprovedCount": report.unapproved_count,
    }))
}

fn audit_mark_plans(
    store: &mut StoryboardStore,
    project_id: &str,
    composition_id: &str,
    plans: &[crate::editing_studio::storyboard::StoryboardPlanView],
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

fn cmd_audit_mark(project_id: &str, args: &[String]) -> Result<(), String> {
    let comp_id = flag_value(args, "--composition-id");
    let act_id = flag_value(args, "--act");
    let note = flag_value(args, "--note").unwrap_or_default();
    let state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
        .map_err(|(_, msg)| msg)?;
    let mut sb = StoryboardStore::open()?;
    let marked = audit_mark_plans(
        &mut sb,
        project_id,
        &state.composition_id,
        &state.plans,
        act_id.as_deref(),
        &note,
    )?;
    print_json(&json!({
        "ok": true,
        "projectId": project_id,
        "compositionId": state.composition_id,
        "actorKind": "agent",
        "verdict": "agent_audited",
        "markedCount": marked,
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
    let state = build_board_state(project_id, comp_id.as_deref(), act_id.as_deref())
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
        &filtered,
        per_page,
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

fn cmd_policy(project_id: &str, args: &[String]) -> Result<(), String> {
    if let Some(raw) = flag_value(args, "--pause") {
        let enabled = match raw.as_str() {
            "true" | "1" | "yes" | "oui" => true,
            "false" | "0" | "no" | "non" => false,
            other => return Err(format!("Valeur --pause invalide : {other} (attendu true|false).")),
        };
        let saved = write_pause_after_storyboard(project_id, enabled)?;
        return print_json(&json!({ "ok": true, "projectId": project_id, "pauseAfterStoryboard": saved }));
    }
    let current = read_pause_after_storyboard(project_id);
    print_json(&json!({ "ok": true, "projectId": project_id, "pauseAfterStoryboard": current }))
}

#[cfg(test)]
mod tests {
    use super::audit_mark_plans;
    use crate::editing_studio::storyboard::store::StoryboardStore;
    use crate::editing_studio::storyboard::{derive_plans_from_document};
    use crate::editing_studio::{
        ScriptVisualDocument, ScriptVisualPassage, VisualBeatRole, VisualDecision,
        VisualTargetMedium, VisualTimingBasis,
    };
    use std::collections::HashSet;
    use uuid::Uuid;

    #[test]
    fn audit_mark_records_agent_audited_only_and_never_human_approved() {
        let root = std::env::temp_dir().join(format!("tc-sb-audit-mark-{}", Uuid::new_v4()));
        let mut store = StoryboardStore::open_at(&root).unwrap();
        let mut doc = ScriptVisualDocument::new_for_composition("proj-am", Some("comp-1"));
        for (i, act_id) in ["act-1", "act-2"].into_iter().enumerate() {
            doc.passages.push(ScriptVisualPassage {
                passage_id: format!("p-{}", i + 1),
                start_char: i * 10,
                end_char: (i + 1) * 10,
                text: format!("Beat {}", i + 1),
                meaning: String::new(),
                intent: String::new(),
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
            });
        }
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
}
