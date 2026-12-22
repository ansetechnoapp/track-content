use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::autopilot::{AutopilotError, store::AutopilotStore};
use crate::editing_studio::voice_studio::governance_sync;
use serde::Serialize;
use serde_json::{Value, json};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(
    method: &str,
    params: &Value,
    _context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("autopilot.") {
        return None;
    }
    let mut store = match AutopilotStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err(rpc_error(error))),
    };
    let result = match method {
        "autopilot.status" => optional_string(params, &["projectId", "project_id"])
            .and_then(|project| store.status(project.as_deref()).map_err(rpc_error))
            .and_then(to_json),
        "autopilot.runs.list" => optional_string(params, &["channelId", "channel_id"])
            .and_then(|channel| {
                optional_string(params, &["status"]).and_then(|status| {
                    store
                        .list_runs(channel.as_deref(), status.as_deref())
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .map(|runs| json!({ "runs": runs }))
                })
            }),
        "autopilot.run.start" => required_string(params, &["projectId", "project_id"])
            .and_then(|project| {
                store
                    .start_or_resume_run(&project, &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|run| {
                        emit_updated(&store, events)?;
                        Ok(run)
                    })
            }),
        "autopilot.run.advance" => required_string(params, &["projectId", "project_id"])
            .and_then(|project| {
                store
                    .advance_stage(&project, &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|run| {
                        emit_updated(&store, events)?;
                        Ok(run)
                    })
            }),
        "autopilot.run.set_status" => required_string(params, &["projectId", "project_id"])
            .and_then(|project| {
                required_string(params, &["status"]).and_then(|status| {
                    optional_string(params, &["note"]).and_then(|note| {
                        store
                            .set_run_status(&project, &status, note.as_deref())
                            .map_err(rpc_error)
                            .and_then(to_json)
                            .and_then(|run| {
                                emit_updated(&store, events)?;
                                Ok(run)
                            })
                    })
                })
            }),
        "autopilot.decisions.list" => {
            optional_string(params, &["projectId", "project_id"]).and_then(|project| {
                optional_string(params, &["status"]).and_then(|status| {
                    store
                        .list_decisions(project.as_deref(), status.as_deref())
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .map(|decisions| json!({ "decisions": decisions }))
                })
            })
        }
        "autopilot.decisions.request" => required_string(params, &["projectId", "project_id"])
            .and_then(|project| {
                store
                    .request_decision(&project, &request_payload(params))
                    .map_err(rpc_error)
                    .and_then(to_json)
                    .and_then(|decision| {
                        emit_updated(&store, events)?;
                        Ok(decision)
                    })
            }),
        "autopilot.decisions.resolve" => {
            required_string(params, &["decisionId", "decision_id"]).and_then(|decision_id| {
                let mut resolution_struct = store
                    .resolve_decision(&decision_id, &request_payload(params))
                    .map_err(rpc_error)?;
                for session in governance_sync::sync_decision_to_voice(&resolution_struct) {
                    events.push(PushEvent::new(
                        governance_sync::SESSIONS_CHANGED_EVENT,
                        governance_sync::session_event_payload(&session),
                    ));
                }
                if let Some(candidate) = resolution_struct.project_skill_candidate.as_ref() {
                    let mut planner = crate::active_planner::store::ActivePlannerStore::open()
                        .map_err(|err| (err.code, err.message))?;
                    planner
                        .capture_project_skill_from_decision(candidate)
                        .map_err(|err| (err.code, err.message))?;
                    resolution_struct.project_skill_saved = true;
                    if let Ok(summary) = planner.status(None)
                        && let Ok(val) = serde_json::to_value(summary)
                    {
                        events.push(PushEvent::new("active_planner.updated", val));
                    }
                }
                to_json(resolution_struct)
                    .and_then(|resolution| {
                        let directive_saved = resolution
                            .get("directiveSaved")
                            .and_then(Value::as_bool)
                            .ok_or_else(|| {
                                (
                                    "serialization_error",
                                    "Réponse de résolution sans indicateur directiveSaved.".to_owned(),
                                )
                            })?;
                        emit_updated(&store, events)?;
                        if directive_saved {
                            let summary = crate::workspace_hub::bootstrap_summary_json()
                                .map_err(|error| ("workspace_error", error))?;
                            events.push(PushEvent::new("workspace.changed", summary));
                        }
                        Ok(resolution)
                    })
            })
        }
        "autopilot.decisions.dismiss" => {
            required_string(params, &["decisionId", "decision_id"]).and_then(|decision_id| {
                optional_string(params, &["reason"]).and_then(|reason| {
                    store
                        .dismiss_decision(&decision_id, reason.as_deref())
                        .map_err(rpc_error)
                        .and_then(to_json)
                        .and_then(|decision| {
                            emit_updated(&store, events)?;
                            Ok(decision)
                        })
                })
            })
        }
        "autopilot.next_action" => optional_string(params, &["projectId", "project_id"])
            .and_then(|project| store.next_action(project.as_deref()).map_err(rpc_error))
            .and_then(to_json),
        _ => return Some(Err(("unknown_method", format!("Méthode autopilote inconnue : {method}")))),
    };
    Some(result)
}

fn request_payload(params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        for key in [
            "projectId",
            "project_id",
            "decisionId",
            "decision_id",
            "channelId",
            "channel_id",
            "accountId",
            "account_id",
        ] {
            object.remove(key);
        }
    }
    payload
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| ("invalid_params", format!("Paramètre requis : {}.", names[0])))
}

fn optional_string(params: &Value, names: &[&str]) -> Result<Option<String>, RpcError> {
    for name in names {
        if let Some(value) = params.get(*name) {
            return value
                .as_str()
                .map(|value| Some(value.to_owned()))
                .ok_or_else(|| {
                    (
                        "invalid_params",
                        format!("Le paramètre {name} doit être une chaîne."),
                    )
                });
        }
    }
    Ok(None)
}

fn to_json<T: Serialize>(value: T) -> Result<Value, RpcError> {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse autopilote invalide : {error}"),
        )
    })
}

fn emit_updated(store: &AutopilotStore, events: &mut Vec<PushEvent>) -> Result<(), RpcError> {
    let summary = store.status(None).map_err(rpc_error)?;
    events.push(PushEvent::new("autopilot.updated", to_json(summary)?));
    Ok(())
}

fn rpc_error(error: AutopilotError) -> RpcError {
    (error.code, error.message)
}
