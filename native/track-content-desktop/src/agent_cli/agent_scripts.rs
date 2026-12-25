use super::print_json;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentScriptRequest {
    schema_version: u32,
    script_id: String,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

fn read_agent_script_request(request_path: &str) -> Result<AgentScriptRequest, String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande agent : {error}"))?;
    if bytes.len() as u64 > super::MAX_REQUEST_BYTES {
        return Err("La demande agent dépasse 1 Mio.".to_owned());
    }
    let request: AgentScriptRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de script JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.script_id.trim().is_empty() {
        return Err("script_id est obligatoire.".to_owned());
    }
    Ok(request)
}

pub(super) fn list_agent_scripts(active_only: bool) -> Result<(), String> {
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.list",
        "catalog",
        json!({"active_only": active_only}),
    )?;
    print_json(&result)
}

pub(super) fn search_agent_scripts(query: &str, active_only: bool) -> Result<(), String> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("Le mot-clé de recherche est obligatoire.".to_owned());
    }
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.search",
        "catalog",
        json!({"active_only": active_only}),
    )?;
    let matches: Vec<Value> = result
        .get("scripts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|script| {
            ["id", "name", "family", "description"].iter().any(|key| {
                script
                    .get(*key)
                    .and_then(Value::as_str)
                    .is_some_and(|val| val.to_lowercase().contains(&needle))
            })
        })
        .cloned()
        .collect();
    print_json(&json!({
        "schema_version": 1,
        "query": query,
        "active_only": active_only,
        "count": matches.len(),
        "scripts": matches,
    }))
}

pub(super) fn scheduler_status() -> Result<(), String> {
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "hub.cli.scripts.scheduler_status",
        "scheduler.status",
        json!({}),
    )?;
    print_json(&result)
}

pub(super) fn list_agent_script_runs(project_id: &str) -> Result<(), String> {
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.history",
        "runs",
        json!({"project_id": project_id}),
    )?;
    print_json(&json!({"schema_version": 1, "runs": result}))
}

pub(super) fn plan_agent_script(request_path: &str) -> Result<(), String> {
    let request = read_agent_script_request(request_path)?;
    super::capcut::validate_caption_conversion_target(
        request.script_id.as_str(),
        request.project_id.as_deref(),
        &request.inputs,
    )?;
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.plan",
        "plan",
        json!({
            "script_id": request.script_id,
            "inputs": request.inputs,
        }),
    )?;
    print_json(&result)
}

pub(super) fn run_agent_script(request_path: &str) -> Result<(), String> {
    let request = read_agent_script_request(request_path)?;
    super::capcut::validate_caption_conversion_target(
        request.script_id.as_str(),
        request.project_id.as_deref(),
        &request.inputs,
    )?;
    let project_id = request
        .project_id
        .unwrap_or_else(|| "desktop-global".to_owned());
    let bridge = super::agent_script_bridge()?;
    let plan = bridge.request(
        "cli.scripts.plan",
        "plan",
        json!({
            "script_id": request.script_id,
            "inputs": request.inputs,
        }),
    )?;
    let requires_approval = plan
        .get("requires_human_approval")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| plan.pointer("/script/risk").and_then(Value::as_str) != Some("read"));
    if requires_approval {
        return Err("Ce script demande une validation humaine dans l’interface Desktop avant son exécution.".to_owned());
    }
    let mut run = bridge.request(
        "cli.scripts.run",
        "run",
        json!({
            "script_id": request.script_id,
            "project_id": project_id,
            "inputs": request.inputs,
        }),
    )?;
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .ok_or_else(|| "Le moteur n’a pas renvoyé de runId.".to_owned())?
        .to_owned();
    let mut poll_ms = 25u64;
    loop {
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(status, "queued" | "running") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(poll_ms));
        poll_ms = (poll_ms * 2).min(250);
        run = bridge.request(
            "cli.scripts.status",
            "status",
            json!({"project_id": project_id, "run_id": run_id}),
        )?;
    }
    print_json(&json!({"schema_version": 1, "run": run}))?;
    if run.get("status").and_then(Value::as_str) != Some("completed") {
        return Err("L’exécution du script agent ne s’est pas terminée avec succès.".to_owned());
    }
    Ok(())
}

pub(super) fn show_agent_script_run(project_id: &str, run_id: &str) -> Result<(), String> {
    let bridge = super::agent_script_bridge()?;
    let run = bridge.request(
        "cli.scripts.show",
        "status",
        json!({"project_id": project_id, "run_id": run_id}),
    )?;
    print_json(&json!({"schema_version": 1, "run": run}))
}

pub(super) fn cancel_agent_script_run(project_id: &str, run_id: &str) -> Result<(), String> {
    let bridge = super::agent_script_bridge()?;
    let run = bridge.request(
        "cli.scripts.cancel",
        "cancel",
        json!({"project_id": project_id, "run_id": run_id}),
    )?;
    print_json(&json!({"schema_version": 1, "run": run}))
}
