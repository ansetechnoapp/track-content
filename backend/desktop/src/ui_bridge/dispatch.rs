//! Pont RPC UI v2 du Superviseur d'Usine (`dispatch.*`) :
//! Kill-Switch (`Actif / Drain / Pause`), délai de grâce 5 s, file de jobs et Disk Guard.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::dispatch_supervisor::store::DispatchStore;
use crate::dispatch_supervisor::supervisor::{
    cancel_startup_grace_to_paused, current_grace_remaining_ms, notify_global_wake,
};
use crate::dispatch_supervisor::{DispatchEnqueueRequest, SupervisorMode, disk_guard};
use serde_json::{Value, json};

pub fn dispatch(
    method: &str,
    params: &Value,
    _context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    match method {
        "dispatch.status" => Some(handle_status()),
        "dispatch.mode.set" => Some(handle_set_mode(params, events)),
        "dispatch.grace.cancel" => Some(handle_cancel_grace(events)),
        "dispatch.jobs.list" => Some(handle_list_jobs(params)),
        "dispatch.jobs.enqueue" => Some(handle_enqueue_job(params, events)),
        "dispatch.jobs.cancel" => Some(handle_cancel_job(params, events)),
        "dispatch.jobs.retry" => Some(handle_retry_job(params, events)),
        "dispatch.disk.status" => Some(Ok(
            serde_json::to_value(disk_guard::check_default_disk_guard()).unwrap_or_else(|_| json!({}))
        )),
        _ => None,
    }
}

fn handle_status() -> Result<Value, (&'static str, String)> {
    let store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    let summary = store
        .summary(current_grace_remaining_ms())
        .map_err(|e| ("dispatch_store_error", e))?;
    Ok(json!({ "summary": summary }))
}

fn handle_set_mode(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let raw_mode = params
        .get("mode")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Paramètre mode requis (active | drain | paused).".to_owned()))?;
    let mode = SupervisorMode::parse(raw_mode).map_err(|e| ("invalid_params", e))?;
    let mut store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    store
        .set_mode(mode)
        .map_err(|e| ("dispatch_store_error", e))?;
    notify_global_wake();
    let summary = store
        .summary(current_grace_remaining_ms())
        .map_err(|e| ("dispatch_store_error", e))?;
    events.push(PushEvent::new(
        "dispatch.summary.changed",
        json!({ "summary": summary }),
    ));
    Ok(json!({ "mode": mode.as_str(), "summary": summary }))
}

fn handle_cancel_grace(events: &mut Vec<PushEvent>) -> Result<Value, (&'static str, String)> {
    let summary = cancel_startup_grace_to_paused().map_err(|e| ("dispatch_store_error", e))?;
    events.push(PushEvent::new(
        "dispatch.summary.changed",
        json!({ "summary": summary }),
    ));
    Ok(json!({ "summary": summary }))
}

fn handle_list_jobs(params: &Value) -> Result<Value, (&'static str, String)> {
    let project_id = params.get("projectId").and_then(Value::as_str);
    let status = params.get("status").and_then(Value::as_str);
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| v as usize)
        .unwrap_or(50);
    let store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    let jobs = store
        .list_jobs(project_id, status, limit)
        .map_err(|e| ("dispatch_store_error", e))?;
    Ok(json!({ "jobs": jobs }))
}

fn handle_enqueue_job(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let raw_req = params.get("request").unwrap_or(params);
    let req: DispatchEnqueueRequest = serde_json::from_value(raw_req.clone())
        .map_err(|e| ("invalid_params", format!("Requête dispatch.jobs.enqueue invalide : {e}")))?;
    let mut store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    let job = store
        .enqueue(&req)
        .map_err(|e| ("dispatch_enqueue_error", e))?;
    notify_global_wake();
    let summary = store
        .summary(current_grace_remaining_ms())
        .map_err(|e| ("dispatch_store_error", e))?;
    events.push(PushEvent::new(
        "dispatch.summary.changed",
        json!({ "summary": summary }),
    ));
    Ok(json!({ "job": job, "summary": summary }))
}

fn handle_cancel_job(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let job_id = params
        .get("jobId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or(("invalid_params", "Paramètre jobId requis.".to_owned()))?;
    let reason = params
        .get("reason")
        .and_then(Value::as_str)
        .unwrap_or("Annulé par l'utilisateur.");
    let mut store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    let job = store
        .cancel_job(job_id, reason)
        .map_err(|e| ("dispatch_cancel_error", e))?;
    notify_global_wake();
    let summary = store
        .summary(current_grace_remaining_ms())
        .map_err(|e| ("dispatch_store_error", e))?;
    events.push(PushEvent::new(
        "dispatch.summary.changed",
        json!({ "summary": summary }),
    ));
    Ok(json!({ "job": job, "summary": summary }))
}

fn handle_retry_job(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let job_id = params
        .get("jobId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or(("invalid_params", "Paramètre jobId requis.".to_owned()))?;
    let mut store = DispatchStore::open().map_err(|e| ("dispatch_store_error", e))?;
    let job = store
        .retry_job(job_id)
        .map_err(|e| ("dispatch_retry_error", e))?;
    notify_global_wake();
    let summary = store
        .summary(current_grace_remaining_ms())
        .map_err(|e| ("dispatch_store_error", e))?;
    events.push(PushEvent::new(
        "dispatch.summary.changed",
        json!({ "summary": summary }),
    ));
    Ok(json!({ "job": job, "summary": summary }))
}
