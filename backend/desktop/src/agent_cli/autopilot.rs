use crate::autopilot::{AutopilotError, store::AutopilotStore};
use crate::editing_studio::voice_studio::governance_sync;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = AutopilotStore::open().map_err(display_error)?;
    match args {
        [action, rest @ ..] if action == "status" => {
            let parsed = parse(rest, &["--project-id"])?;
            require_positionals(&parsed, 0)?;
            let summary = store
                .status(parsed.values.get("--project-id").map(String::as_str))
                .map_err(display_error)?;
            print(&summary)
        }
        [section, action, rest @ ..] if section == "runs" && action == "list" => {
            let parsed = parse(rest, &["--channel-id", "--status"])?;
            require_positionals(&parsed, 0)?;
            let runs = store
                .list_runs(
                    parsed.values.get("--channel-id").map(String::as_str),
                    parsed.values.get("--status").map(String::as_str),
                )
                .map_err(display_error)?;
            print(&json!({ "runs": runs }))
        }
        [section, action, project_id, path] if section == "run" && action == "start" => {
            let request = read_request(path)?;
            let run = store
                .start_or_resume_run(project_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&run)
        }
        [section, action, project_id, path] if section == "run" && action == "advance" => {
            let request = read_request(path)?;
            let run = store
                .advance_stage(project_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&run)
        }
        [section, action, project_id, status, rest @ ..]
            if section == "run" && action == "set-status" =>
        {
            let parsed = parse(rest, &["--note"])?;
            require_positionals(&parsed, 0)?;
            let run = store
                .set_run_status(
                    project_id,
                    status,
                    parsed.values.get("--note").map(String::as_str),
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&run)
        }
        [section, action, rest @ ..] if section == "decisions" && action == "list" => {
            let parsed = parse(rest, &["--project-id", "--status"])?;
            require_positionals(&parsed, 0)?;
            let decisions = store
                .list_decisions(
                    parsed.values.get("--project-id").map(String::as_str),
                    parsed.values.get("--status").map(String::as_str),
                )
                .map_err(display_error)?;
            print(&json!({ "decisions": decisions }))
        }
        [section, action, project_id, path]
            if section == "decisions" && action == "request" =>
        {
            let request = read_request(path)?;
            let decision = store
                .request_decision(project_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&decision)
        }
        [section, action, decision_id, path]
            if section == "decisions" && action == "resolve" =>
        {
            let request = read_request(path)?;
            let mut resolution = store
                .resolve_decision(decision_id, &request)
                .map_err(display_error)?;
            for session in governance_sync::sync_decision_to_voice(&resolution) {
                crate::events::cli_notify::notify_event(
                    governance_sync::SESSIONS_CHANGED_EVENT,
                    governance_sync::session_event_payload(&session),
                );
            }
            if let Some(candidate) = resolution.project_skill_candidate.as_ref() {
                let mut planner = crate::active_planner::store::ActivePlannerStore::open()
                    .map_err(|err| err.message)?;
                planner
                    .capture_project_skill_from_decision(candidate)
                    .map_err(|err| err.message)?;
                resolution.project_skill_saved = true;
                if let Ok(summary) = planner.status(None)
                    && let Ok(val) = serde_json::to_value(summary)
                {
                    crate::events::cli_notify::notify_event("active_planner.updated", val);
                }
            }
            notify_updated(&store)?;
            print(&resolution)
        }
        [section, action, decision_id, rest @ ..]
            if section == "decisions" && action == "dismiss" =>
        {
            let parsed = parse(rest, &["--reason"])?;
            require_positionals(&parsed, 0)?;
            let decision = store
                .dismiss_decision(
                    decision_id,
                    parsed.values.get("--reason").map(String::as_str),
                )
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&decision)
        }
        [action, rest @ ..] if action == "next-action" => {
            let parsed = parse(rest, &["--project-id"])?;
            require_positionals(&parsed, 0)?;
            let brief = store
                .next_action(parsed.values.get("--project-id").map(String::as_str))
                .map_err(display_error)?;
            print(&brief)
        }
        _ => Err(
            "Commande autopilot invalide. Consultez `autopilot status` ou `autopilot next-action`."
                .to_owned(),
        ),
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
                return Err(format!("L’option {value} ne peut apparaître qu’une fois."));
            }
            let next = args
                .get(index + 1)
                .filter(|value| !value.starts_with("--"))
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

fn require_positionals(args: &Arguments, expected: usize) -> Result<(), String> {
    if args.positional.len() == expected {
        Ok(())
    } else {
        Err(format!(
            "Nombre d’arguments incorrect : {} reçu(s), {expected} attendu(s).",
            args.positional.len()
        ))
    }
}

fn read_request(path: &str) -> Result<Value, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    if metadata.len() > 1024 * 1024 {
        return Err("La requête autopilote dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(&contents)
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn notify_updated(store: &AutopilotStore) -> Result<(), String> {
    let summary = store.status(None).map_err(display_error)?;
    let summary = serde_json::to_value(summary)
        .map_err(|error| format!("Résumé autopilote invalide : {error}"))?;
    crate::events::cli_notify::notify_event("autopilot.updated", summary);
    Ok(())
}

fn display_error(error: AutopilotError) -> String {
    error.to_string()
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse autopilote : {error}"))?;
    super::print_json(&value)
}
