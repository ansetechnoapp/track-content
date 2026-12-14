//! CLI `workspace lease ...` (parité 1:1 avec les 9 RPC `workspace.lease.*`).

use super::print_json;
use crate::workspace_leases::store::WorkspaceLeaseStore;
use crate::workspace_leases::{
    LeaseAcquireRequest, LeaseControlRequest, LeaseError, LeaseMode,
    LeaseScopeKind, ResourceLease,
};
use serde_json::{Value, json};

pub(super) fn dispatch(args: &[String]) -> Result<(), String> {
    match args {
        [action, rest @ ..] if action == "list" => list(rest),
        [action, path, rest @ ..] if action == "acquire" => acquire(path, rest),
        [action, lease_id, rest @ ..] if action == "heartbeat" => heartbeat(lease_id, rest),
        [action, lease_id, rest @ ..] if action == "release" => release(lease_id, rest),
        [action, lease_id] if action == "request-cancel" => request_cancel(lease_id),
        [action, lease_id, rest @ ..] if action == "force-unlock" => force_unlock(lease_id, rest),
        [action, project_id, scope, rest @ ..] if action == "check" => {
            check(project_id, scope, rest)
        }
        [action, rest @ ..] if action == "checkpoints" => checkpoints(rest),
        [action, checkpoint_id, rest @ ..] if action == "rollback" => {
            rollback(checkpoint_id, rest)
        }
        _ => Err(
            "Commande `workspace lease` invalide. Utilise `workspace lease list|acquire|heartbeat|release|request-cancel|force-unlock|check|checkpoints|rollback`."
                .to_owned(),
        ),
    }
}

fn store() -> Result<WorkspaceLeaseStore, String> {
    WorkspaceLeaseStore::open().map_err(|error| error.message)
}

fn fail(error: LeaseError) -> String {
    serde_json::to_string(&error.to_json()).unwrap_or(error.message)
}

fn emit(lease: &ResourceLease, action: &str) {
    crate::ui_bridge::cli_notify::notify_event(
        "workspace.leases.changed",
        json!({
            "projectId": lease.project_id,
            "leaseId": lease.lease_id,
            "action": action,
        }),
    );
}

fn print_lease(lease: &ResourceLease) -> Result<(), String> {
    print_json(&serde_json::to_value(lease).map_err(|error| error.to_string())?)
}

fn list(args: &[String]) -> Result<(), String> {
    let project_id = option_value(args, "--project-id")?;
    let leases = store()?
        .list_active(&crate::workspace_leases::active_account_id(), project_id.as_deref())
        .map_err(fail)?;
    print_json(&json!({ "leases": leases }))
}

fn acquire(path: &str, args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err(format!("Argument inattendu : {}", args[0]));
    }
    let payload = read_request(path)?;
    let Some(obj) = payload.as_object() else {
        return Err("La requête d'acquisition de bail doit être un objet JSON.".to_owned());
    };
    for required in ["projectId", "scopeKind", "ownerId"] {
        if obj.get(required).and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
            return Err(format!("Champ requis manquant ou vide : {required}"));
        }
    }
    if let Some(ttl) = obj.get("ttlMs").and_then(Value::as_i64)
        && !(5_000..=120_000).contains(&ttl)
    {
        return Err("ttlMs doit être compris entre 5000 et 120000.".to_owned());
    }
    let request: LeaseAcquireRequest = serde_json::from_value(payload).map_err(|error| {
        format!("La requête d'acquisition de bail est invalide : {error}")
    })?;
    let lease = store()?.acquire(&request).map_err(fail)?;
    emit(&lease, "acquire");
    print_lease(&lease)
}

fn heartbeat(lease_id: &str, args: &[String]) -> Result<(), String> {
    let mut request = LeaseControlRequest {
        lease_id: lease_id.to_owned(),
        ..LeaseControlRequest::default()
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--ttl-ms" => {
                let value = next_value(args, index, "--ttl-ms")?;
                request.ttl_ms = Some(
                    value
                        .parse::<i64>()
                        .map_err(|_| format!("Valeur --ttl-ms invalide : {value}"))?,
                );
                index += 2;
            }
            "--summary" => {
                request.task_summary = Some(next_value(args, index, "--summary")?.to_owned());
                index += 2;
            }
            "--progress" => {
                let value = next_value(args, index, "--progress")?;
                let (current, total) = parse_progress(value)?;
                request.progress_current = Some(current);
                request.progress_total = Some(total);
                index += 2;
            }
            "--owner-id" => {
                request.owner_id = Some(next_value(args, index, "--owner-id")?.to_owned());
                index += 2;
            }
            option => return Err(format!("Option ou argument inattendu : {option}")),
        }
    }
    let lease = store()?.heartbeat(&request).map_err(fail)?;
    emit(&lease, "heartbeat");
    print_lease(&lease)
}

fn release(lease_id: &str, args: &[String]) -> Result<(), String> {
    let owner_id = option_value(args, "--owner-id")?;
    let released = store()?
        .release(lease_id, owner_id.as_deref())
        .map_err(fail)?;
    if let Some(lease) = &released {
        emit(lease, "release");
    }
    print_json(&json!({ "leaseId": lease_id, "released": released }))
}

fn request_cancel(lease_id: &str) -> Result<(), String> {
    let lease = store()?.request_cancel(lease_id).map_err(fail)?;
    emit(&lease, "request_cancel");
    print_lease(&lease)
}

fn force_unlock(lease_id: &str, args: &[String]) -> Result<(), String> {
    let mut confirm = false;
    for argument in args {
        match argument.as_str() {
            "--confirm" => confirm = true,
            option => return Err(format!("Option ou argument inattendu : {option}")),
        }
    }
    let lease = store()?.force_unlock(lease_id, confirm).map_err(fail)?;
    emit(&lease, "force_unlock");
    print_lease(&lease)
}

pub(crate) fn parse_check_options(args: &[String]) -> Result<(String, Option<String>), String> {
    let mut resource_id: Option<String> = None;
    let mut owner_id: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--resource-id" => {
                if resource_id.is_some() {
                    return Err("Option --resource-id en double".to_owned());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "Valeur manquante pour --resource-id".to_owned())?;
                resource_id = Some(value.clone());
                index += 2;
            }
            "--owner-id" => {
                if owner_id.is_some() {
                    return Err("Option --owner-id en double".to_owned());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "Valeur manquante pour --owner-id".to_owned())?;
                owner_id = Some(value.clone());
                index += 2;
            }
            option => return Err(format!("Option ou argument inattendu : {option}")),
        }
    }
    Ok((resource_id.unwrap_or_else(|| "*".to_owned()), owner_id))
}

pub(crate) fn parse_checkpoints_options(args: &[String]) -> Result<(Option<String>, usize), String> {
    let mut project_id: Option<String> = None;
    let mut limit: Option<usize> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--project-id" => {
                if project_id.is_some() {
                    return Err("Option --project-id en double".to_owned());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "Valeur manquante pour --project-id".to_owned())?;
                project_id = Some(value.clone());
                index += 2;
            }
            "--limit" => {
                if limit.is_some() {
                    return Err("Option --limit en double".to_owned());
                }
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "Valeur manquante pour --limit".to_owned())?;
                let parsed = value
                    .parse::<usize>()
                    .map_err(|_| format!("Valeur --limit invalide : {value}"))?;
                limit = Some(parsed.clamp(1, 50));
                index += 2;
            }
            option => return Err(format!("Option ou argument inattendu : {option}")),
        }
    }
    Ok((project_id, limit.unwrap_or(20)))
}

fn check(project_id: &str, scope: &str, args: &[String]) -> Result<(), String> {
    let scope_kind = LeaseScopeKind::parse(scope)
        .ok_or_else(|| format!("Portée de bail inconnue : {scope}"))?;
    let (resource_id, owner_id) = parse_check_options(args)?;
    let result = store()?
        .check_access(
            &crate::workspace_leases::active_account_id(),
            project_id,
            scope_kind,
            &resource_id,
            LeaseMode::Exclusive,
            owner_id.as_deref(),
        )
        .map_err(fail)?;
    print_json(&serde_json::to_value(result).map_err(|error| error.to_string())?)
}

fn checkpoints(args: &[String]) -> Result<(), String> {
    let (project_id, limit) = parse_checkpoints_options(args)?;
    let checkpoints = crate::workspace_leases::snapshots::list_checkpoints(
        None,
        &crate::workspace_leases::active_account_id(),
        project_id.as_deref(),
        limit,
    )
    .map_err(fail)?;
    print_json(&json!({ "checkpoints": checkpoints }))
}

fn rollback(checkpoint_id: &str, args: &[String]) -> Result<(), String> {
    let mut confirm = false;
    for argument in args {
        match argument.as_str() {
            "--confirm" => confirm = true,
            option => return Err(format!("Option ou argument inattendu : {option}")),
        }
    }
    let result = crate::workspace_leases::snapshots::rollback_checkpoint(
        None,
        &crate::workspace_leases::active_account_id(),
        checkpoint_id,
        confirm,
    )
    .map_err(fail)?;
    let project_id = result["projectId"].as_str().unwrap_or_default().to_owned();
    let composition_id = result["compositionId"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    crate::ui_bridge::cli_notify::notify_composition_changed(
        &project_id,
        &composition_id,
        result["newRevision"].as_u64().unwrap_or_default(),
        false,
    );
    crate::ui_bridge::cli_notify::notify_event(
        "workspace.leases.changed",
        json!({ "projectId": project_id, "action": "rollback" }),
    );
    print_json(&result)
}

fn read_request(path: &str) -> Result<Value, String> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| format!("Impossible de lire la requête {path} : {error}"))?;
    serde_json::from_str(&contents)
        .map_err(|error| format!("La requête JSON {path} est invalide : {error}"))
}

fn next_value<'a>(args: &'a [String], index: usize, name: &str) -> Result<&'a str, String> {
    args.get(index + 1)
        .map(String::as_str)
        .filter(|value| !value.starts_with("--"))
        .ok_or_else(|| format!("Une valeur est requise après {name}."))
}

fn option_value(args: &[String], name: &str) -> Result<Option<String>, String> {
    let mut value = None;
    let mut index = 0;
    while index < args.len() {
        if args[index] == name {
            if value.is_some() {
                return Err(format!("L'option {name} ne peut apparaître qu'une fois."));
            }
            value = Some(next_value(args, index, name)?.to_owned());
            index += 2;
        } else {
            return Err(format!("Option ou argument inattendu : {}", args[index]));
        }
    }
    Ok(value)
}

fn parse_progress(value: &str) -> Result<(u32, u32), String> {
    let (current, total) = value
        .split_once('/')
        .ok_or_else(|| format!("Format --progress attendu : <fait>/<total> (reçu {value})."))?;
    let current = current
        .parse::<u32>()
        .map_err(|_| format!("Progression invalide : {value}"))?;
    let total = total
        .parse::<u32>()
        .map_err(|_| format!("Progression invalide : {value}"))?;
    Ok((current, total))
}
