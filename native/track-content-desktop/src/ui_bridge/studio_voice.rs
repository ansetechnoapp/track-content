//! Pont RPC UI v2 pour Voice Studio 0 € (`studio.audio.voice.*`).

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::editing_studio::voice_studio::{
    pipeline::{self, VoiceGenerateRequest},
    queue::{self, BatchEvent, VoiceBatchGenerateRequest},
};
use serde_json::{Value, json};
pub use tc_agent_cli::ui_bridge::studio_voice::*;

pub fn dispatch(
    method: &str,
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    let res = match method {
        "studio.audio.voice.status" => handle_status(),
        "studio.audio.voice.api_key.save" => handle_api_key_save(params),
        "studio.audio.voice.api_key.delete" => handle_api_key_delete(),
        "studio.audio.voice.catalog" => handle_catalog(params),
        "studio.audio.voice.design" => handle_design(params),
        "studio.audio.voice.profile.set_default" => handle_profile_set_default(params),
        "studio.audio.voice.profile.delete" => handle_profile_delete(params),
        "studio.audio.voice.generate" => handle_generate(pid, params, context, events),
        "studio.audio.voice.session.resume" => handle_session_resume(params, context, events),
        "studio.audio.voice.insert_candidate" => handle_insert_candidate(pid, params, events),
        "studio.audio.voice.plan" => handle_plan(params),
        "studio.audio.voice.generate_batch" => handle_generate_batch(pid, params, context, events),
        "studio.audio.voice.batch.resume" => handle_batch_resume(params, context, events),
        "studio.audio.voice.cancel" => handle_cancel(params, events),
        "studio.audio.voice.sessions.list" => handle_sessions_list(params),
        "studio.audio.voice.sessions.pin" => handle_sessions_pin(params, events),
        "studio.audio.voice.sessions.delete" => handle_sessions_delete(params, events),
        "studio.audio.voice.sessions.review" => handle_sessions_review(params, events),
        "studio.audio.voice.insert_candidates_batch" => {
            handle_insert_candidates_batch(pid, params, events)
        }
        "studio.audio.voice.preview_sample" => handle_preview_sample(params),
        "studio.audio.voice.niche_voices.list" => handle_niche_voices_list(params),
        "studio.audio.voice.niche_voices.save" => handle_niche_voices_save(params, events),
        "studio.audio.voice.niche_voices.set_rank" => handle_niche_voices_set_rank(params, events),
        "studio.audio.voice.niche_voices.delete" => handle_niche_voices_delete(params, events),
        "studio.audio.voice.retention.get" => handle_retention_get(),
        "studio.audio.voice.retention.set" => handle_retention_set(params),
        "studio.audio.voice.retention.cleanup" => handle_retention_cleanup(params, events),
        _ => return None,
    };
    Some(res)
}

fn handle_generate(
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mut req: VoiceGenerateRequest = serde_json::from_value(params.clone())
        .map_err(|e| ("invalid_params", format!("Requête génération invalide : {e}")))?;
    if req.project_id.as_deref().unwrap_or("").is_empty() && !pid.is_empty() {
        req.project_id = Some(pid.to_owned());
    }
    if req.user_authorization.is_none() {
        req.user_authorization = Some("demande-explicite".to_owned());
    }

    let prepared = pipeline::prepare_generation_session(&req).map_err(map_err)?;
    let session_id = prepared.session_id.clone();
    let total_chunks = prepared.total_chunks.max(1);
    let event_hub = context.hub.clone();

    events.push(PushEvent::new(
        "studio.audio.voice.progress",
        json!({
            "sessionId": session_id,
            "current": 0,
            "total": total_chunks,
            "stage": "started"
        }),
    ));

    let thread_session_id = session_id.clone();
    std::thread::spawn(move || {
        let res = pipeline::run_prepared_session(&thread_session_id, |current, total, stage| {
            if let Some(hub) = event_hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "studio.audio.voice.progress",
                    json!({
                        "sessionId": thread_session_id,
                        "current": current,
                        "total": total,
                        "stage": stage
                    }),
                ));
            }
        });
        if let Some(hub) = event_hub.as_ref() {
            match res {
                Ok(result) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": true,
                            "sessionId": result.session_id,
                            "result": result
                        }),
                    ));
                }
                Err(err) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": false,
                            "sessionId": thread_session_id,
                            "error": { "code": err.code, "message": err.message }
                        }),
                    ));
                }
            }
        }
    });

    Ok(json!({
        "accepted": true,
        "sessionId": session_id,
        "totalChunks": total_chunks,
    }))
}

fn handle_session_resume(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let session_id = params
        .get("sessionId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ sessionId requis.".to_owned()))?
        .to_owned();
    let prepared = pipeline::prepare_resume_session(&session_id).map_err(map_err)?;
    let total_chunks = prepared.total_chunks.max(1);
    let event_hub = context.hub.clone();

    events.push(PushEvent::new(
        "studio.audio.voice.progress",
        json!({
            "sessionId": session_id,
            "current": prepared.completed_chunks,
            "total": total_chunks,
            "stage": "resuming"
        }),
    ));

    let thread_session_id = session_id.clone();
    std::thread::spawn(move || {
        let res = pipeline::run_prepared_session(&thread_session_id, |current, total, stage| {
            if let Some(hub) = event_hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "studio.audio.voice.progress",
                    json!({
                        "sessionId": thread_session_id,
                        "current": current,
                        "total": total,
                        "stage": stage
                    }),
                ));
            }
        });
        if let Some(hub) = event_hub.as_ref() {
            match res {
                Ok(result) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": true,
                            "sessionId": result.session_id,
                            "result": result
                        }),
                    ));
                }
                Err(err) => {
                    hub.broadcast(&PushEvent::new(
                        "studio.audio.voice.completed",
                        json!({
                            "ok": false,
                            "sessionId": thread_session_id,
                            "error": { "code": err.code, "message": err.message }
                        }),
                    ));
                }
            }
        }
    });

    Ok(json!({
        "accepted": true,
        "sessionId": session_id,
        "totalChunks": total_chunks,
        "completedChunks": prepared.completed_chunks,
    }))
}

pub fn spawn_batch_run(batch_id: String, context: &BridgeContext) {
    let event_hub = context.hub.clone();
    let progress_hub = event_hub.clone();
    let thread_batch_id = batch_id;
    std::thread::spawn(move || {
        let res = queue::run_prepared_batch(&thread_batch_id, move |event: BatchEvent| {
            if let Some(hub) = progress_hub.as_ref() {
                hub.broadcast(&PushEvent::new(
                    "studio.audio.voice.progress",
                    json!({
                        "batchId": event.batch_id,
                        "sessionId": event.session_id,
                        "current": event.completed,
                        "total": event.total,
                        "stage": event.status,
                    }),
                ));
            }
        });
        if let Some(hub) = event_hub.as_ref() {
            let payload = match res {
                Ok(()) => json!({ "ok": true, "batchId": thread_batch_id }),
                Err(err) => json!({
                    "ok": false,
                    "batchId": thread_batch_id,
                    "error": { "code": err.code, "message": err.message }
                }),
            };
            hub.broadcast(&PushEvent::new(
                "studio.audio.voice.batch.completed",
                payload,
            ));
        }
    });
}

fn handle_generate_batch(
    pid: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let mut req: VoiceBatchGenerateRequest = serde_json::from_value(params.clone())
        .map_err(|e| ("invalid_params", format!("Requête lot invalide : {e}")))?;
    if req.project_id.as_deref().unwrap_or("").is_empty() && !pid.is_empty() {
        req.project_id = Some(pid.to_owned());
    }
    if req.user_authorization.is_none() {
        req.user_authorization = Some("demande-explicite".to_owned());
    }
    let prepared = queue::prepare_batch_generation(&req).map_err(map_err)?;
    let batch_id = prepared.batch.batch_id.clone();
    if !prepared.queued_session_ids.is_empty() {
        events.push(PushEvent::new(
            "studio.audio.voice.batch.progress",
            json!({ "batchId": batch_id, "status": prepared.batch.status, "total": prepared.batch.total_items }),
        ));
        spawn_batch_run(batch_id.clone(), context);
    } else {
        events.push(PushEvent::new(
            "studio.audio.voice.sessions.changed",
            json!({ "batchId": batch_id, "reused": true }),
        ));
    }
    let reused: Vec<String> = prepared
        .reused_sessions
        .iter()
        .map(|session| session.session_id.clone())
        .collect();
    Ok(json!({
        "accepted": true,
        "batchId": batch_id,
        "plan": prepared.plan,
        "queuedSessionIds": prepared.queued_session_ids,
        "reusedSessionIds": reused,
        "totalItems": prepared.batch.total_items,
    }))
}

fn handle_batch_resume(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let batch_id = params
        .get("batchId")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Champ batchId requis.".to_owned()))?;
    let prepared = queue::prepare_resume_batch(batch_id).map_err(map_err)?;
    let resumed_batch_id = prepared.batch.batch_id.clone();
    events.push(PushEvent::new(
        "studio.audio.voice.batch.progress",
        json!({ "batchId": resumed_batch_id, "status": "resuming", "queued": prepared.queued_session_ids.len() }),
    ));
    spawn_batch_run(resumed_batch_id.clone(), context);
    Ok(json!({
        "accepted": true,
        "batchId": resumed_batch_id,
        "queuedSessionIds": prepared.queued_session_ids,
    }))
}
