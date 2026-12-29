//! Handlers RPC UI v2 pour la File Multi-Projets « Prompts & Génération Assistée » (`assisted.*`),
//! en parité 1:1 avec `agent_cli/assisted.rs` et `catalog_cli_assisted.rs` (Lot C).

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::assisted_generation::contract::{AssistedJobCreateRequest, AssistedJobState};
use crate::assisted_generation::inbox::{
    AssistedInboxPollReport, AssistedInboxStabilityTracker, poll_assisted_inbox_once,
};
use crate::assisted_generation::store::AssistedGenerationStore;
use serde_json::{Value, json};
use std::path::PathBuf;

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

fn opt_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Option<&'a str> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn req_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Result<&'a str, RpcError> {
    opt_str(params, camel, snake)
        .ok_or_else(|| ("invalid_params", format!("Paramètre requis manquant : {camel}.")))
}

fn push_queue_changed(events: &mut Vec<PushEvent>, reason: &str, job_id: Option<&str>) {
    events.push(PushEvent::new(
        "assisted.queue.changed",
        json!({ "reason": reason, "jobId": job_id }),
    ));
}

pub fn inbox_events(report: &AssistedInboxPollReport) -> Vec<PushEvent> {
    if report.delivered_job_ids.is_empty() {
        return Vec::new();
    }
    vec![PushEvent::new(
        "assisted.queue.changed",
        json!({
            "reason": "inbox_delivered",
            "deliveredJobIds": report.delivered_job_ids,
        }),
    )]
}

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("assisted.") {
        return None;
    }
    let mut store = match AssistedGenerationStore::open() {
        Ok(s) => s,
        Err(err) => return Some(Err(("assisted_store_failed", err))),
    };

    let result = match method {
        "assisted.list" => {
            let project_id = opt_str(params, "projectId", "project_id");
            let provider_id = opt_str(params, "providerId", "provider_id");
            let state = opt_str(params, "state", "state").and_then(AssistedJobState::parse);
            let include_done = params
                .get("includeDone")
                .or_else(|| params.get("include_done"))
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let jobs = store
                .list(project_id, state, provider_id, include_done)
                .map_err(|e| ("assisted_list_failed", e));
            jobs.and_then(|jobs| {
                let summary = store
                    .summary()
                    .map_err(|e| ("assisted_summary_failed", e))?;
                Ok(json!({
                    "ok": true,
                    "summary": summary,
                    "jobs": jobs,
                }))
            })
        }
        "assisted.show" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            store
                .get(job_id)
                .map_err(|e| ("assisted_show_failed", e))
                .and_then(|opt| match opt {
                    Some(job) => Ok(json!({ "ok": true, "job": job })),
                    None => Err(("not_found", format!("Job assisté introuvable : {job_id}"))),
                })
        }
        "assisted.enqueue" => {
            let payload = params.get("request").unwrap_or(params);
            let req: AssistedJobCreateRequest = match serde_json::from_value(payload.clone()) {
                Ok(r) => r,
                Err(e) => {
                    return Some(Err((
                        "invalid_params",
                        format!("Requête assisted.enqueue invalide : {e}"),
                    )));
                }
            };
            match store.enqueue(&req) {
                Ok(job) => {
                    push_queue_changed(events, "enqueued", Some(&job.job_id));
                    Ok(json!({ "ok": true, "job": job }))
                }
                Err(e) => Err(("assisted_enqueue_rejected", e)),
            }
        }
        "assisted.arm" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            let page_id = params
                .get("pageId")
                .or_else(|| params.get("page_id"))
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok());
            match store.arm_job(job_id, page_id) {
                Ok(job) => {
                    push_queue_changed(events, "armed", Some(&job.job_id));
                    Ok(json!({ "ok": true, "job": job }))
                }
                Err(e) => Err(("assisted_arm_failed", e)),
            }
        }
        "assisted.disarm" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            match store.disarm_job(job_id) {
                Ok(job) => {
                    push_queue_changed(events, "disarmed", Some(&job.job_id));
                    Ok(json!({ "ok": true, "job": job }))
                }
                Err(e) => Err(("assisted_disarm_failed", e)),
            }
        }
        "assisted.cancel" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            match store.cancel_job(job_id) {
                Ok(job) => {
                    push_queue_changed(events, "cancelled", Some(&job.job_id));
                    Ok(json!({ "ok": true, "job": job }))
                }
                Err(e) => Err(("assisted_cancel_failed", e)),
            }
        }
        "assisted.copy_batch" => {
            let provider_id = opt_str(params, "providerId", "provider_id");
            let project_id = opt_str(params, "projectId", "project_id");
            let max_items = params
                .get("maxItems")
                .or_else(|| params.get("max_items"))
                .and_then(Value::as_u64)
                .unwrap_or(6) as usize;
            store
                .build_copy_batch(provider_id, project_id, max_items)
                .map(|batch| json!({ "ok": true, "batch": batch }))
                .map_err(|e| ("assisted_copy_batch_failed", e))
        }
        "assisted.deliver" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            let file_path = match req_str(params, "filePath", "file_path") {
                Ok(p) => PathBuf::from(p),
                Err(e) => return Some(Err(e)),
            };
            if !context.is_picked_media_path(&file_path)
                && !crate::project_media_paths::is_allowed_media_path(&file_path)
            {
                return Some(Err((
                    "forbidden_path",
                    "Utilise le sélecteur natif ou un fichier déjà dans le dossier média autorisé.".to_owned(),
                )));
            }
            match store.deliver_file(job_id, &file_path, "ui_deliver", None) {
                Ok(delivery) => {
                    push_queue_changed(events, "delivered", Some(&delivery.job.job_id));
                    Ok(json!({ "ok": true, "delivery": delivery }))
                }
                Err(e) => Err(("assisted_deliver_failed", e)),
            }
        }
        "assisted.pick_deliver" => {
            let job_id = match req_str(params, "jobId", "job_id") {
                Ok(id) => id,
                Err(e) => return Some(Err(e)),
            };
            let picked = rfd::FileDialog::new()
                .set_title("Choisir le média généré à livrer dans le projet cible")
                .add_filter(
                    "Médias IA",
                    &["mp4", "mov", "webm", "mkv", "png", "jpg", "jpeg", "webp", "wav", "mp3"],
                )
                .pick_file();
            match picked {
                None => Ok(json!({ "ok": true, "cancelled": true })),
                Some(path) => {
                    context.allow_picked_media_path(&path);
                    match store.deliver_file(job_id, &path, "ui_picker", None) {
                        Ok(delivery) => {
                            push_queue_changed(events, "delivered", Some(&delivery.job.job_id));
                            Ok(json!({ "ok": true, "cancelled": false, "delivery": delivery }))
                        }
                        Err(e) => Err(("assisted_deliver_failed", e)),
                    }
                }
            }
        }
        "assisted.poll_inbox" => {
            let mut tracker = AssistedInboxStabilityTracker::default();
            match poll_assisted_inbox_once(&mut store, &mut tracker, None, None, false) {
                Ok(report) => {
                    events.extend(inbox_events(&report));
                    Ok(json!({ "ok": true, "report": report }))
                }
                Err(e) => Err(("assisted_poll_failed", e)),
            }
        }
        _ => Err(("unknown_method", format!("Méthode assisted inconnue : {method}"))),
    };
    Some(result)
}
