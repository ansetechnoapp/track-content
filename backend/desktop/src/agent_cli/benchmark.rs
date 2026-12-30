use crate::agent_runtime::store::Store as AgentRuntimeStore;
use crate::capability_lab::{LabError, store::CapabilityLabStore};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

struct Arguments {
    positional: Vec<String>,
    values: HashMap<String, String>,
}

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    let mut store = CapabilityLabStore::open().map_err(display_error)?;
    match args {
        [action, rest @ ..] if action == "summary" => {
            let parsed = parse(rest, &["--channel-id"])?;
            require_positionals(&parsed, 0)?;
            print(&store.summary(parsed.values.get("--channel-id").map(String::as_str)).map_err(display_error)?)
        }
        [section, action, rest @ ..] if section == "blueprint" => match action.as_str() {
            "list" => {
                let parsed = parse(rest, &["--channel-id"])?;
                require_positionals(&parsed, 0)?;
                let blueprints = store
                    .list_blueprints(parsed.values.get("--channel-id").map(String::as_str))
                    .map_err(display_error)?;
                print(&json!({ "blueprints": blueprints }))
            }
            "upsert" => {
                let parsed = parse(rest, &[])?;
                require_positionals(&parsed, 1)?;
                let request = read_request(&parsed.positional[0])?;
                let blueprint = store.upsert_blueprint(None, &request).map_err(display_error)?;
                notify_updated(&store)?;
                print(&blueprint)
            }
            "get" => {
                let parsed = parse(rest, &[])?;
                require_positionals(&parsed, 1)?;
                let blueprint = store
                    .get_blueprint(None, &parsed.positional[0])
                    .map_err(display_error)?;
                print(&blueprint)
            }
            _ => Err("Usage : benchmark blueprint list|upsert|get".to_owned()),
        },
        [action, rest @ ..] if action == "list" => {
            let parsed = parse(rest, &["--verdict", "--project-id", "--limit"])?;
            require_positionals(&parsed, 0)?;
            let limit = parsed
                .values
                .get("--limit")
                .map(|value| {
                    value
                        .parse::<usize>()
                        .map_err(|_| "--limit doit être un entier positif.".to_owned())
                })
                .transpose()?
                .unwrap_or(100);
            let benchmarks = store
                .list_benchmarks(
                    None,
                    parsed.values.get("--verdict").map(String::as_str),
                    parsed.values.get("--project-id").map(String::as_str),
                    limit,
                )
                .map_err(display_error)?;
            print(&json!({ "benchmarks": benchmarks }))
        }
        [action, rest @ ..] if action == "create" => {
            let parsed = parse(rest, &[])?;
            require_positionals(&parsed, 1)?;
            let request = read_request(&parsed.positional[0])?;
            let benchmark = store.create_benchmark(None, &request).map_err(display_error)?;
            notify_updated(&store)?;
            print(&benchmark)
        }
        [action, benchmark_id, rest @ ..] if action == "evaluate" => {
            let parsed = parse(rest, &[])?;
            require_positionals(&parsed, 1)?;
            let request = read_request(&parsed.positional[0])?;
            let benchmark = store
                .evaluate_benchmark(None, benchmark_id, &request)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&benchmark)
        }
        [action, benchmark_id] if action == "delete" => {
            store
                .delete_benchmark(None, benchmark_id)
                .map_err(display_error)?;
            notify_updated(&store)?;
            print(&json!({ "deleted": true, "benchmarkId": benchmark_id }))
        }
        [section, action, rest @ ..] if section == "gaps" => match action.as_str() {
            "list" => {
                let parsed = parse(rest, &["--status", "--layer", "--severity"])?;
                require_positionals(&parsed, 0)?;
                let gaps = store
                    .list_gaps(
                        None,
                        parsed.values.get("--status").map(String::as_str),
                        parsed.values.get("--layer").map(String::as_str),
                        parsed.values.get("--severity").map(String::as_str),
                    )
                    .map_err(display_error)?;
                print(&json!({ "gaps": gaps }))
            }
            "create" => {
                let parsed = parse(rest, &[])?;
                require_positionals(&parsed, 1)?;
                let request = read_request(&parsed.positional[0])?;
                let gap = store.create_gap(None, &request).map_err(display_error)?;
                notify_updated(&store)?;
                print(&gap)
            }
            "update" => {
                let parsed = parse(rest, &[])?;
                require_positionals(&parsed, 2)?;
                let request = read_request(&parsed.positional[1])?;
                let gap = store
                    .update_gap(None, &parsed.positional[0], &request)
                    .map_err(display_error)?;
                notify_updated(&store)?;
                print(&gap)
            }
            "export" => {
                let parsed = parse(rest, &["--status", "--layer"])?;
                require_positionals(&parsed, 0)?;
                let backlog = store
                    .export_gaps_backlog(
                        None,
                        parsed.values.get("--status").map(String::as_str),
                        parsed.values.get("--layer").map(String::as_str),
                        None,
                    )
                    .map_err(display_error)?;
                print(&backlog)
            }
            _ => Err("Usage : benchmark gaps list|create|update|export".to_owned()),
        },
        [section, action, rest @ ..] if section == "tech-watch" => match action.as_str() {
            "list" => {
                let parsed = parse(rest, &["--status"])?;
                require_positionals(&parsed, 0)?;
                let items = store
                    .list_tech_watch(parsed.values.get("--status").map(String::as_str))
                    .map_err(display_error)?;
                print(&json!({ "items": items }))
            }
            "check" => {
                let parsed = parse(rest, &["--repo"])?;
                require_positionals(&parsed, 0)?;
                let report = store
                    .check_tech_watch(parsed.values.get("--repo").map(String::as_str))
                    .map_err(display_error)?;
                if report.new_count > 0 {
                    notify_updated(&store)?;
                }
                print(&report)
            }
            "status" => {
                let parsed = parse(rest, &[])?;
                require_positionals(&parsed, 2)?;
                let request = read_request(&parsed.positional[1])?;
                let status = request
                    .get("status")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Champ requis : status.".to_owned())?;
                let item = store
                    .update_tech_watch_status(&parsed.positional[0], status)
                    .map_err(display_error)?;
                notify_updated(&store)?;
                print(&item)
            }
            "promote" => {
                let parsed = parse(rest, &["--channel-id"])?;
                require_positionals(&parsed, 1)?;
                let (item, gap) = store
                    .promote_tech_watch_to_gap(
                        parsed.values.get("--channel-id").map(String::as_str),
                        &parsed.positional[0],
                    )
                    .map_err(display_error)?;
                notify_updated(&store)?;
                print(&json!({ "item": item, "gap": gap }))
            }
            _ => Err("Usage : benchmark tech-watch list|check|status|promote".to_owned()),
        },
        [section, action, rest @ ..] if section == "skill-proposals" => match action.as_str() {
            "list" => {
                let parsed = parse(rest, &["--status", "--channel-id"])?;
                require_positionals(&parsed, 0)?;
                let proposals = store
                    .list_skill_proposals(
                        parsed.values.get("--channel-id").map(String::as_str),
                        parsed.values.get("--status").map(String::as_str),
                    )
                    .map_err(display_error)?;
                print(&json!({ "proposals": proposals }))
            }
            "create" => {
                let parsed = parse(rest, &["--channel-id"])?;
                require_positionals(&parsed, 1)?;
                let request = read_request(&parsed.positional[0])?;
                let proposal = store
                    .create_skill_proposal(
                        parsed.values.get("--channel-id").map(String::as_str),
                        &request,
                    )
                    .map_err(display_error)?;
                notify_updated(&store)?;
                print(&proposal)
            }
            "decide" => {
                let parsed = parse(rest, &["--channel-id"])?;
                require_positionals(&parsed, 2)?;
                let request = read_request(&parsed.positional[1])?;
                let status = request
                    .get("status")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Champ requis : status.".to_owned())?;
                let note = request
                    .get("reviewerNote")
                    .or_else(|| request.get("reviewer_note"))
                    .and_then(Value::as_str);
                let proposal = store
                    .decide_skill_proposal(
                        parsed.values.get("--channel-id").map(String::as_str),
                        &parsed.positional[0],
                        status,
                        note,
                    )
                    .map_err(display_error)?;
                notify_updated(&store)?;
                print(&proposal)
            }
            "apply" => {
                let parsed = parse(rest, &["--channel-id", "--note"])?;
                require_positionals(&parsed, 1)?;
                let report = store
                    .apply_skill_proposal(
                        parsed.values.get("--channel-id").map(String::as_str),
                        &parsed.positional[0],
                        parsed.values.get("--note").map(String::as_str),
                    )
                    .map_err(display_error)?;
                notify_updated(&store)?;
                if report.proposal.target_level == "niche"
                    && let Ok(forge) = crate::niche_forge::store::NicheForgeStore::open()
                    && let Ok(summary) = forge.summary_json(Some(&report.proposal.channel_id))
                {
                    crate::events::cli_notify::notify_event("niche_forge.updated", summary);
                }
                print(&report)
            }
            _ => Err("Usage : benchmark skill-proposals list|create|decide|apply".to_owned()),
        },
        [action, rest @ ..] if action == "skill-telemetry" => {
            let parsed = parse(rest, &["--limit"])?;
            require_positionals(&parsed, 0)?;
            let limit = parsed
                .values
                .get("--limit")
                .map(|value| {
                    value
                        .parse::<usize>()
                        .map_err(|_| "--limit doit être un entier positif.".to_owned())
                })
                .transpose()?
                .unwrap_or(100);
            let runtime_store = AgentRuntimeStore::open()?;
            let summary = runtime_store.skill_telemetry_summary(limit)?;
            print(&summary)
        }
        _ => Err(
            "Commande benchmark invalide. Consultez `benchmark summary`, `benchmark list`, `benchmark gaps`, `benchmark tech-watch`, `benchmark skill-proposals` ou `benchmark skill-telemetry`."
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
        return Err("La requête benchmark dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(&contents)
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn notify_updated(store: &CapabilityLabStore) -> Result<(), String> {
    let summary = store.summary(None).map_err(display_error)?;
    let summary = serde_json::to_value(summary)
        .map_err(|error| format!("Résumé Capability Lab invalide : {error}"))?;
    crate::events::cli_notify::notify_event("capability_lab.updated", summary);
    Ok(())
}

fn display_error(error: LabError) -> String {
    error.to_string()
}

fn print(value: &impl Serialize) -> Result<(), String> {
    let value = serde_json::to_value(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse benchmark : {error}"))?;
    super::print_json(&value)
}
