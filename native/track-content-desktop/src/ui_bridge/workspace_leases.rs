//! RPC UI v2 `workspace.lease.*` (parité 1:1 avec `workspace lease ...`).

use super::protocol::PushEvent;
use crate::workspace_leases::store::WorkspaceLeaseStore;
use crate::workspace_leases::{
    LeaseAcquireRequest, LeaseControlRequest, LeaseError, LeaseMode,
    LeaseScopeKind, ResourceLease,
};
use serde_json::{Value, json};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(method: &str, params: &Value, events: &mut Vec<PushEvent>) -> Option<RpcResult> {
    let result = match method {
        "workspace.lease.list" => handle_list(params),
        "workspace.lease.acquire" => handle_acquire(params, events),
        "workspace.lease.heartbeat" => handle_heartbeat(params, events),
        "workspace.lease.release" => handle_release(params, events),
        "workspace.lease.request_cancel" => handle_request_cancel(params, events),
        "workspace.lease.force_unlock" => handle_force_unlock(params, events),
        "workspace.lease.check" => handle_check(params),
        "workspace.lease.checkpoints" => handle_checkpoints(params),
        "workspace.lease.rollback" => handle_rollback(params, events),
        _ => return None,
    };
    Some(result)
}

fn store() -> Result<WorkspaceLeaseStore, RpcError> {
    WorkspaceLeaseStore::open().map_err(rpc_error)
}

fn rpc_error(error: LeaseError) -> RpcError {
    (error.code, error.message)
}

fn emit(events: &mut Vec<PushEvent>, lease: &ResourceLease, action: &str) {
    events.push(PushEvent::new(
        "workspace.leases.changed",
        json!({
            "projectId": lease.project_id,
            "leaseId": lease.lease_id,
            "action": action,
        }),
    ));
}

fn text_param(params: &Value, names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|name| params.get(*name).and_then(Value::as_str))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn account_param(params: &Value) -> String {
    text_param(params, &["accountId", "account_id"]).unwrap_or_else(crate::workspace_leases::active_account_id)
}

fn control_request(params: &Value) -> Result<LeaseControlRequest, RpcError> {
    let mut request: LeaseControlRequest =
        serde_json::from_value(params.clone()).map_err(|error| {
            (
                "invalid_params",
                format!("Contrôle de bail invalide : {error}"),
            )
        })?;
    if let Some(lease_id) = text_param(params, &["leaseId", "lease_id", "id"]) {
        request.lease_id = lease_id;
    }
    Ok(request)
}

fn handle_list(params: &Value) -> RpcResult {
    let account_id = account_param(params);
    let project_id = text_param(params, &["projectId", "project_id"]);
    let leases = store()?
        .list_active(&account_id, project_id.as_deref())
        .map_err(rpc_error)?;
    Ok(json!({ "leases": leases }))
}

fn handle_acquire(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let payload = params
        .get("request")
        .or_else(|| params.get("payload"))
        .cloned()
        .unwrap_or_else(|| params.clone());
    let mut request: LeaseAcquireRequest = serde_json::from_value(payload).map_err(|error| {
        (
            "invalid_params",
            format!("Requête d'acquisition de bail invalide : {error}"),
        )
    })?;
    if request.owner_id.trim().is_empty() {
        request.owner_id = text_param(params, &["ownerId", "owner_id"]).unwrap_or_default();
    }
    let lease = store()?.acquire(&request).map_err(rpc_error)?;
    emit(events, &lease, "acquire");
    Ok(serde_json::to_value(&lease).unwrap_or(Value::Null))
}

fn handle_heartbeat(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let request = control_request(params)?;
    let lease = store()?.heartbeat(&request).map_err(rpc_error)?;
    emit(events, &lease, "heartbeat");
    Ok(serde_json::to_value(&lease).unwrap_or(Value::Null))
}

fn handle_release(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let request = control_request(params)?;
    let owner_id = request.owner_id.as_deref();
    let released = store()?
        .release(&request.lease_id, owner_id)
        .map_err(rpc_error)?;
    if let Some(lease) = &released {
        emit(events, lease, "release");
    }
    Ok(json!({ "leaseId": request.lease_id, "released": released }))
}

fn handle_request_cancel(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let request = control_request(params)?;
    let lease = store()?
        .request_cancel(&request.lease_id)
        .map_err(rpc_error)?;
    emit(events, &lease, "request_cancel");
    Ok(serde_json::to_value(&lease).unwrap_or(Value::Null))
}

fn handle_force_unlock(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let request = control_request(params)?;
    let confirm = request.confirm.unwrap_or(false);
    let lease = store()?
        .force_unlock(&request.lease_id, confirm)
        .map_err(rpc_error)?;
    emit(events, &lease, "force_unlock");
    Ok(serde_json::to_value(&lease).unwrap_or(Value::Null))
}

fn handle_checkpoints(params: &Value) -> RpcResult {
    let account_id = account_param(params);
    let project_id = text_param(params, &["projectId", "project_id"]);
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 50) as usize;
    let checkpoints = crate::workspace_leases::snapshots::list_checkpoints(
        None,
        &account_id,
        project_id.as_deref(),
        limit,
    )
    .map_err(rpc_error)?;
    Ok(json!({ "checkpoints": checkpoints }))
}

fn handle_rollback(params: &Value, events: &mut Vec<PushEvent>) -> RpcResult {
    let account_id = account_param(params);
    let checkpoint_id = text_param(params, &["checkpointId", "checkpoint_id"]).ok_or((
        "invalid_params",
        "checkpointId est requis.".to_owned(),
    ))?;
    let confirm = params
        .get("confirm")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result = crate::workspace_leases::snapshots::rollback_checkpoint(
        None,
        &account_id,
        &checkpoint_id,
        confirm,
    )
    .map_err(rpc_error)?;
    let project_id = result["projectId"].as_str().unwrap_or_default().to_owned();
    let composition_id = result["compositionId"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    events.push(PushEvent::new(
        "studio.composition.updated",
        json!({
            "projectId": project_id,
            "compositionId": composition_id,
            "revision": result["newRevision"].as_u64().unwrap_or_default(),
        }),
    ));
    events.push(PushEvent::new(
        "workspace.leases.changed",
        json!({ "projectId": project_id, "action": "rollback" }),
    ));
    Ok(result)
}

fn handle_check(params: &Value) -> RpcResult {
    let project_id = text_param(params, &["projectId", "project_id"])
        .ok_or_else(|| ("invalid_params", "projectId est requis.".to_owned()))?;
    let scope_text = text_param(params, &["scope", "scopeKind", "scope_kind"])
        .ok_or_else(|| ("invalid_params", "scope est requis.".to_owned()))?;
    let scope = LeaseScopeKind::parse(&scope_text).ok_or_else(|| {
        (
            "invalid_params",
            format!("Portée de bail inconnue : {scope_text}."),
        )
    })?;
    let resource_id =
        text_param(params, &["resourceId", "resource_id"]).unwrap_or_else(|| "*".to_owned());
    let mode = match text_param(params, &["mode"]).as_deref() {
        Some("shared_read") => LeaseMode::SharedRead,
        _ => LeaseMode::Exclusive,
    };
    let owner_id = text_param(params, &["ownerId", "owner_id"]);
    let account_id = account_param(params);
    let check = store()?
        .check_access(
            &account_id,
            &project_id,
            scope,
            &resource_id,
            mode,
            owner_id.as_deref(),
        )
        .map_err(rpc_error)?;
    Ok(serde_json::to_value(check).unwrap_or(Value::Null))
}
