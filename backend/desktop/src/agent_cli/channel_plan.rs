//! Routes CLI `channel-plan` : 14 commandes en parité 1:1 avec les RPC.

use crate::channel_plan::extract_channel_id;
use crate::channel_plan::store::ChannelPlanStore;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

const USAGE: &str = "Commande channel-plan invalide. Routes : summary, board, pillars list|upsert|delete, items list|get|upsert|set-status|reorder|delete|from-video|remake-brief, launch.";

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
    flags: Vec<String>,
}

impl Arguments {
    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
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
    let mut store = ChannelPlanStore::open().map_err(display_error)?;
    match args {
        [action, rest @ ..] if action == "summary" => {
            let parsed = parse(rest, &["--channel-id"], &[])?;
            parsed.expect(0)?;
            print(&store.summary(parsed.value("--channel-id")).map_err(display_error)?)
        }
        [action, rest @ ..] if action == "board" => {
            let parsed = parse(rest, &["--channel-id", "--pillar-id", "--status"], &[])?;
            parsed.expect(0)?;
            let board = store
                .board(
                    parsed.value("--channel-id"),
                    parsed.value("--pillar-id"),
                    parsed.value("--status"),
                )
                .map_err(display_error)?;
            print(&board)
        }
        [group, action, rest @ ..] if group == "pillars" && action == "list" => {
            let parsed = parse(rest, &["--channel-id"], &["--include-archived"])?;
            parsed.expect(0)?;
            let pillars = store
                .list_pillars(parsed.value("--channel-id"), parsed.flag("--include-archived"))
                .map_err(display_error)?;
            print(&json!({ "pillars": pillars }))
        }
        [group, action, path] if group == "pillars" && action == "upsert" => {
            let request = read_request(path)?;
            let (channel_id, body) = extract_channel_id(&request).map_err(display_error)?;
            let pillar = store
                .upsert_pillar(channel_id.as_deref(), &body)
                .map_err(display_error)?;
            notify(&store, channel_id.as_deref())?;
            print(&pillar)
        }
        [group, action, reference] if group == "pillars" && action == "delete" => {
            let deleted = store
                .delete_pillar(None, reference)
                .map_err(display_error)?;
            notify(&store, None)?;
            print(&deleted)
        }
        [group, action, rest @ ..] if group == "items" && action == "list" => {
            let parsed = parse(rest, &["--channel-id", "--pillar-id", "--status"], &[])?;
            parsed.expect(0)?;
            let items = store
                .list_items(
                    parsed.value("--channel-id"),
                    parsed.value("--pillar-id"),
                    parsed.value("--status"),
                )
                .map_err(display_error)?;
            print(&json!({ "items": items }))
        }
        [group, action, item_id] if group == "items" && action == "get" => {
            let item = store.get_item(None, item_id).map_err(display_error)?;
            print(&item)
        }
        [group, action, path] if group == "items" && action == "upsert" => {
            let request = read_request(path)?;
            let (channel_id, body) = extract_channel_id(&request).map_err(display_error)?;
            let item = store
                .upsert_item(channel_id.as_deref(), &body)
                .map_err(display_error)?;
            notify(&store, channel_id.as_deref())?;
            print(&item)
        }
        [group, action, item_id, status, rest @ ..] if group == "items" && action == "set-status" => {
            let parsed = parse(rest, &["--note"], &[])?;
            parsed.expect(0)?;
            let item = store
                .set_item_status(None, item_id, status, parsed.value("--note"))
                .map_err(display_error)?;
            notify(&store, None)?;
            print(&item)
        }
        [group, action, path] if group == "items" && action == "reorder" => {
            let request = read_request(path)?;
            let (channel_id, body) = extract_channel_id(&request).map_err(display_error)?;
            let items = store
                .reorder_items(channel_id.as_deref(), &body)
                .map_err(display_error)?;
            notify(&store, channel_id.as_deref())?;
            print(&json!({ "items": items }))
        }
        [group, action, item_id] if group == "items" && action == "delete" => {
            let deleted = store.delete_item(None, item_id).map_err(display_error)?;
            notify(&store, None)?;
            print(&deleted)
        }
        [group, action, video_id, rest @ ..] if group == "items" && action == "from-video" => {
            let parsed = parse(rest, &["--pillar-id"], &[])?;
            parsed.expect(0)?;
            let item = store
                .create_item_from_video(None, video_id, parsed.value("--pillar-id"))
                .map_err(display_error)?;
            notify(&store, None)?;
            print(&item)
        }
        [group, action, path] if group == "items" && action == "remake-brief" => {
            let request = read_request(path)?;
            let (channel_id, body) = extract_channel_id(&request).map_err(display_error)?;
            let item = store
                .create_remake_brief(channel_id.as_deref(), &body)
                .map_err(display_error)?;
            notify(&store, channel_id.as_deref())?;
            print(&item)
        }
        [action, item_id, rest @ ..] if action == "launch" => {
            let request = match rest {
                [] => None,
                [path] => Some(read_request(path)?),
                _ => return Err("Au plus un fichier <request.json> est accepté.".to_owned()),
            };
            let (channel_id, body) = match request.as_ref() {
                Some(value) => extract_channel_id(value).map_err(display_error)?,
                None => (None, Value::Null),
            };
            let report = store
                .launch_item(channel_id.as_deref(), item_id, Some(&body))
                .map_err(display_error)?;
            notify(&store, channel_id.as_deref())?;
            crate::events::cli_notify::notify_event(
                "active_planner.updated",
                serde_json::to_value(
                    store
                        .planner_store()
                        .status(Some(&report.project_id))
                        .map_err(|error| error.to_string())?,
                )
                .map_err(|error| format!("Résumé du planificateur invalide : {error}"))?,
            );
            crate::events::cli_notify::notify_event(
                "autopilot.updated",
                serde_json::to_value(
                    store
                        .planner_store()
                        .autopilot_store()
                        .status(None)
                        .map_err(|error| error.to_string())?,
                )
                .map_err(|error| format!("Résumé autopilote invalide : {error}"))?,
            );
            if let Ok(workspace) = crate::workspace_hub::bootstrap_summary_json() {
                crate::events::cli_notify::notify_event("workspace.changed", workspace);
            }
            if report.created_new_project {
                crate::events::cli_notify::notify_event(
                    "app.refresh_requested",
                    json!({ "reason": "channel_plan.launch", "projectId": report.project_id }),
                );
            }
            print(&report)
        }
        _ => Err(USAGE.to_owned()),
    }
}

fn notify(store: &ChannelPlanStore, channel: Option<&str>) -> Result<(), String> {
    let summary = store.summary_json(channel).map_err(display_error)?;
    crate::events::cli_notify::notify_event("channel_plan.updated", summary);
    Ok(())
}

fn parse(args: &[String], value_options: &[&str], flag_options: &[&str]) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        positional: Vec::new(),
        values: HashMap::new(),
        flags: Vec::new(),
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
        } else if flag_options.contains(&value) {
            parsed.flags.push(value.to_owned());
            index += 1;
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
        return Err("La requête channel-plan dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn display_error(error: crate::channel_plan::PlanError) -> String {
    format!("{} : {}", error.code, error.message)
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse channel-plan : {error}"))?;
    super::print_json(&value)
}
