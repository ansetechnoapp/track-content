use crate::active_planner::store::ActivePlannerStore;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

const USAGE: &str = "Commande active-planner invalide. Routes : status, list, init, show, next, complete, block, insert-step, update-step, reopen-step, promote-step, skip, receipts, project-skills, effective-skill, review-policy, apply-review-batch.";

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
}

impl Arguments {
    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn expect(&self, count: usize) -> Result<(), String> {
        if self.positional.len() == count {
            Ok(())
        } else {
            Err(format!(
                "Nombre d'arguments incorrect : {} reçu(s), {count} attendu(s).",
                self.positional.len()
            ))
        }
    }
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = ActivePlannerStore::open().map_err(display_error)?;
    match args {
        [action, sub, rest @ ..] if action == "review-policy" && sub == "get" => {
            let parsed = parse(rest, &["--scope", "--project-id", "--channel-id"])?;
            parsed.expect(0)?;
            let scope = parsed.value("--scope").unwrap_or("global");
            let res = store
                .get_review_policy(scope, parsed.value("--project-id"), parsed.value("--channel-id"))
                .map_err(display_error)?;
            print(&res)
        }
        [action, sub, path, rest @ ..] if action == "review-policy" && sub == "set" => {
            let parsed = parse(rest, &["--scope", "--project-id", "--channel-id"])?;
            parsed.expect(0)?;
            let scope = parsed.value("--scope").unwrap_or("global");
            let payload = read_request(path)?;
            let res = store
                .set_review_policy(scope, parsed.value("--project-id"), parsed.value("--channel-id"), &payload)
                .map_err(display_error)?;
            if scope != "global" {
                notify_active_planner(&store)?;
            }
            print(&res)
        }
        [action, project_id, path] if action == "apply-review-batch" => {
            let payload = read_request(path)?;
            let report = store
                .apply_review_batch(project_id, &payload)
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            print(&report)
        }
        [action, rest @ ..] if action == "status" => {
            let parsed = parse(rest, &["--project-id"])?;
            parsed.expect(0)?;
            let summary = store
                .status(parsed.value("--project-id"))
                .map_err(display_error)?;
            print(&summary)
        }
        [action, rest @ ..] if action == "list" => {
            let parsed = parse(rest, &["--channel-id", "--status"])?;
            parsed.expect(0)?;
            let plans = store
                .list_plans(parsed.value("--channel-id"), parsed.value("--status"))
                .map_err(display_error)?;
            print(&json!({ "plans": plans }))
        }
        [action, project_id, rest @ ..] if action == "init" => {
            let request = match rest {
                [] => None,
                [path] => Some(read_request(path)?),
                _ => return Err("Au plus un fichier <request.json> est accepté.".to_owned()),
            };
            let detail = store
                .init_plan(project_id, request.as_ref())
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            notify_autopilot(&store)?;
            print(&detail)
        }
        [action, project_id] if action == "show" => {
            let (detail, synced) = store.show_plan_with_sync(project_id).map_err(display_error)?;
            if synced {
                notify_active_planner(&store)?;
            }
            print(&detail)
        }
        [action, rest @ ..] if action == "next" => {
            let parsed = parse(rest, &["--project-id"])?;
            parsed.expect(0)?;
            let (packet, synced) = store
                .next_mission_with_sync(parsed.value("--project-id"))
                .map_err(display_error)?;
            if synced {
                notify_active_planner(&store)?;
            }
            print(&packet)
        }
        [action, project_id, step, path] if action == "complete" => {
            let request = read_request(path)?;
            let report = store
                .complete_step(project_id, step, Some(&request))
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            if report.escalated {
                notify_autopilot(&store)?;
            }
            if report.plan.status == "completed" {
                notify_channel_plan();
            }
            print(&report)
        }
        [action, project_id, step, path] if action == "block" => {
            let request = read_request(path)?;
            let report = store
                .block_step(project_id, step, Some(&request))
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            notify_autopilot(&store)?;
            print(&report)
        }
        [action, project_id, path] if action == "insert-step" => {
            let request = read_request(path)?;
            let detail = store
                .insert_step(project_id, Some(&request))
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            print(&detail)
        }
        [action, project_id, step, rest @ ..] if action == "skip" => {
            let parsed = parse(rest, &["--reason"])?;
            parsed.expect(0)?;
            let detail = store
                .skip_step(project_id, step, parsed.value("--reason"))
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            if detail.plan.status == "completed" {
                notify_channel_plan();
            }
            print(&detail)
        }
        [section, action, project_id, rest @ ..]
            if section == "project-skills" && action == "list" =>
        {
            let enabled_only = rest.iter().any(|arg| arg == "--enabled-only");
            let filtered: Vec<String> = rest
                .iter()
                .filter(|arg| arg.as_str() != "--enabled-only")
                .cloned()
                .collect();
            let parsed = parse(&filtered, &["--phase"])?;
            parsed.expect(0)?;
            let skills = store
                .list_project_skills(project_id, parsed.value("--phase"), enabled_only)
                .map_err(display_error)?;
            print(&json!({ "projectSkills": skills }))
        }
        [section, action, project_id, path]
            if section == "project-skills" && action == "upsert" =>
        {
            let request = read_request(path)?;
            let skill = store
                .upsert_project_skill(project_id, &request)
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            print(&skill)
        }
        [section, action, project_id, skill_ref]
            if section == "project-skills" && action == "delete" =>
        {
            let deleted = store
                .delete_project_skill(project_id, skill_ref)
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            print(&deleted)
        }
        [section, action, project_id, skill_ref, rest @ ..]
            if section == "project-skills" && action == "promote" =>
        {
            let request = match rest {
                [] => None,
                [path] => Some(read_request(path)?),
                _ => return Err(USAGE.to_owned()),
            };
            let report = store
                .promote_project_skill_to_niche(project_id, skill_ref, request.as_ref())
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            if let Ok(summary) = store.forge_store().summary_json(None) {
                crate::events::cli_notify::notify_event("niche_forge.updated", summary);
            }
            if let Ok(workspace) = crate::workspace_hub::bootstrap_summary_json() {
                crate::events::cli_notify::notify_event("workspace.changed", workspace);
            }
            print(&report)
        }
        [action, project_id, step_ref] if action == "effective-skill" => {
            let effective = store
                .resolve_effective_skill(project_id, step_ref)
                .map_err(display_error)?;
            print(&effective)
        }
        [action, project_id, step_ref, path] if action == "update-step" => {
            let request = read_request(path)?;
            let detail = store
                .update_step(project_id, step_ref, &request)
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            print(&detail)
        }
        [action, project_id, step_ref, path] if action == "reopen-step" => {
            let request = read_request(path)?;
            let detail = store
                .reopen_step(project_id, step_ref, &request)
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            notify_channel_plan();
            print(&detail)
        }
        [action, project_id, step_ref, rest @ ..] if action == "promote-step" => {
            let request = match rest {
                [] => None,
                [path] => Some(read_request(path)?),
                _ => return Err(USAGE.to_owned()),
            };
            let report = store
                .promote_step_to_template(project_id, step_ref, request.as_ref())
                .map_err(display_error)?;
            notify_active_planner(&store)?;
            if let Ok(summary) = store.forge_store().summary_json(None) {
                crate::events::cli_notify::notify_event("niche_forge.updated", summary);
            }
            print(&report)
        }
        [action, project_id, rest @ ..] if action == "receipts" => {
            let parsed = parse(rest, &["--step-id", "--limit"])?;
            parsed.expect(0)?;
            let limit = match parsed.value("--limit") {
                Some(raw) => raw
                    .parse::<usize>()
                    .map_err(|_| "--limit doit être un entier positif.".to_owned())?,
                None => 20,
            };
            let receipts = store
                .list_receipts(project_id, parsed.value("--step-id"), limit)
                .map_err(display_error)?;
            print(&json!({ "receipts": receipts }))
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn parse(args: &[String], value_options: &[&str]) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        positional: Vec::new(),
        values: HashMap::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let value = args[index].as_str();
        if value_options.contains(&value) {
            if parsed.values.contains_key(value) {
                return Err(format!("L'option {value} ne peut apparaître qu'une fois."));
            }
            let next = args
                .get(index + 1)
                .filter(|next| !next.starts_with("--"))
                .ok_or_else(|| format!("Une valeur est requise après {value}."))?;
            parsed.values.insert(value.to_owned(), next.clone());
            index += 2;
        } else if value.starts_with("--") {
            return Err(format!("Option inconnue : {value}"));
        } else {
            parsed.positional.push(value.to_owned());
            index += 1;
        }
    }
    Ok(parsed)
}

fn read_request(path: &str) -> Result<Value, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête active-planner dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(&contents)
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn notify_active_planner(store: &ActivePlannerStore) -> Result<(), String> {
    let summary = store.status(None).map_err(display_error)?;
    let summary = serde_json::to_value(summary)
        .map_err(|error| format!("Résumé du planificateur invalide : {error}"))?;
    crate::events::cli_notify::notify_event("active_planner.updated", summary);
    Ok(())
}

fn notify_channel_plan() {
    if let Ok(store) = crate::channel_plan::store::ChannelPlanStore::open()
        && let Ok(summary) = store.summary_json(None)
    {
        crate::events::cli_notify::notify_event("channel_plan.updated", summary);
    }
}

fn notify_autopilot(store: &ActivePlannerStore) -> Result<(), String> {
    let summary = store
        .autopilot_store()
        .status(None)
        .map_err(|error| error.to_string())?;
    let summary = serde_json::to_value(summary)
        .map_err(|error| format!("Résumé autopilote invalide : {error}"))?;
    crate::events::cli_notify::notify_event("autopilot.updated", summary);
    Ok(())
}

fn display_error(error: crate::active_planner::PlannerError) -> String {
    format!("{} : {}", error.code, error.message)
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse active-planner : {error}"))?;
    super::print_json(&value)
}
