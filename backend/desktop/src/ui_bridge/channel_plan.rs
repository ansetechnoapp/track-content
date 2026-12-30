//! Routes RPC `channel_plan.*` : 14 méthodes en parité 1:1 avec le CLI.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::channel_plan::store::ChannelPlanStore;
use crate::channel_plan::{PlanError, extract_channel_id};
use serde::Serialize;
use serde_json::{Value, json};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("channel_plan.") {
        return None;
    }
    let mut store = match ChannelPlanStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err(rpc_error(error))),
    };
    Some(handle(method, params, &mut store, context, events))
}

fn handle(
    method: &str,
    params: &Value,
    store: &mut ChannelPlanStore,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let raw_body = request_payload(method, params);
    let normalized_body = if raw_body.is_null() { json!({}) } else { raw_body };
    let (body_channel, body) = extract_channel_id(&normalized_body)
        .map_err(rpc_error)?;
    let channel = optional_string(params, &["channelId", "channel_id"])?.or(body_channel);
    match method {
        "channel_plan.summary" => {
            let summary = store.summary(channel.as_deref()).map_err(rpc_error)?;
            to_json(summary)
        }
        "channel_plan.board" => {
            let pillar = optional_string(params, &["pillarId", "pillar_id"])?;
            let status = optional_string(params, &["status"])?;
            let board = store
                .board(channel.as_deref(), pillar.as_deref(), status.as_deref())
                .map_err(rpc_error)?;
            to_json(board)
        }
        "channel_plan.pillars.list" => {
            let include_archived = params
                .get("includeArchived")
                .or_else(|| params.get("include_archived"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let pillars = store
                .list_pillars(channel.as_deref(), include_archived)
                .map_err(rpc_error)?;
            Ok(json!({ "pillars": pillars }))
        }
        "channel_plan.pillars.upsert" => {
            let pillar = store
                .upsert_pillar(channel.as_deref(), &body)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            to_json(pillar)
        }
        "channel_plan.pillars.delete" => {
            let reference = required_string(
                params,
                &["pillarId", "pillar_id", "slug", "pillar", "id"],
            )?;
            let deleted = store
                .delete_pillar(channel.as_deref(), &reference)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            Ok(deleted)
        }
        "channel_plan.items.list" => {
            let pillar = optional_string(params, &["pillarId", "pillar_id"])?;
            let status = optional_string(params, &["status"])?;
            let items = store
                .list_items(channel.as_deref(), pillar.as_deref(), status.as_deref())
                .map_err(rpc_error)?;
            Ok(json!({ "items": items }))
        }
        "channel_plan.items.get" => {
            let item = required_string(params, &["itemId", "item_id", "id"])?;
            let record = store.get_item(channel.as_deref(), &item).map_err(rpc_error)?;
            to_json(record)
        }
        "channel_plan.items.upsert" => {
            let item = store
                .upsert_item(channel.as_deref(), &body)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            to_json(item)
        }
        "channel_plan.items.set_status" => {
            let item = required_string(params, &["itemId", "item_id", "id"])?;
            let status = required_string(params, &["status"])?;
            let note = optional_string(params, &["note"])?;
            let record = store
                .set_item_status(channel.as_deref(), &item, &status, note.as_deref())
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            to_json(record)
        }
        "channel_plan.items.reorder" => {
            let items = store
                .reorder_items(channel.as_deref(), &body)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            Ok(json!({ "items": items }))
        }
        "channel_plan.items.delete" => {
            let item = required_string(params, &["itemId", "item_id", "id"])?;
            let deleted = store
                .delete_item(channel.as_deref(), &item)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            Ok(deleted)
        }
        "channel_plan.items.from_video" => {
            let video = required_string(params, &["videoId", "video_id"])?;
            let pillar = optional_string(params, &["pillarId", "pillar_id"])?;
            let item = store
                .create_item_from_video(channel.as_deref(), &video, pillar.as_deref())
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            to_json(item)
        }
        "channel_plan.items.remake_brief" => {
            let item = store
                .create_remake_brief(channel.as_deref(), &body)
                .map_err(rpc_error)?;
            emit_channel_plan(store, events)?;
            to_json(item)
        }
        "channel_plan.launch" => {
            let item = required_string(params, &["itemId", "item_id", "id"])?;
            let report = store
                .launch_item(channel.as_deref(), &item, Some(&body))
                .map_err(rpc_error)?;
            {
                let mut session = context
                    .session
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                session.active_project_id = report.project_id.clone();
                session.active_folder_id = report.folder_id.clone().unwrap_or_default();
                session.active_project_title = report.item.title.clone();
            }
            context.notify_host_wakeup();
            emit_channel_plan(store, events)?;
            if let Ok(summary) = store.planner_store().status(Some(&report.project_id)) {
                events.push(PushEvent::new(
                    "active_planner.updated",
                    serde_json::to_value(summary).map_err(|error| {
                        (
                            "serialization_error",
                            format!("Résumé du planificateur invalide : {error}"),
                        )
                    })?,
                ));
            }
            if let Ok(autopilot) = store.planner_store().autopilot_store().status(None) {
                events.push(PushEvent::new(
                    "autopilot.updated",
                    serde_json::to_value(autopilot).map_err(|error| {
                        (
                            "serialization_error",
                            format!("Résumé autopilote invalide : {error}"),
                        )
                    })?,
                ));
            }
            if let Ok(workspace) = crate::workspace_hub::bootstrap_summary_json() {
                events.push(PushEvent::new("workspace.changed", workspace));
            }
            let changed = json!({
                "activeProject": {
                    "projectId": report.project_id,
                    "folderId": report.folder_id.clone().unwrap_or_default(),
                    "title": report.item.title,
                    "draftId": "",
                },
                "driveProjectState": null,
            });
            events.push(PushEvent::new("project.changed", changed));
            if report.created_new_project
                && let Ok(bootstrap) = super::handlers::build_bootstrap_payload(context)
            {
                events.push(PushEvent::new("projects.updated", bootstrap));
            }
            to_json(report)
        }
        _ => Err((
            "unknown_method",
            format!("Méthode du plan de chaîne inconnue : {method}"),
        )),
    }
}

/// Charge utile RPC à plat : retire uniquement l'enveloppe explicitement listée.
fn request_payload(method: &str, params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        let envelope: &[&str] = match method {
            "channel_plan.pillars.upsert"
            | "channel_plan.items.upsert"
            | "channel_plan.items.remake_brief" => &[
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
            ],
            "channel_plan.items.reorder" => &[
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
            ],
            "channel_plan.launch" => &[
                "itemId",
                "item_id",
                "id",
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
            ],
            _ => &[
                "channelId",
                "channel_id",
                "accountId",
                "account_id",
                "limit",
                "status",
            ],
        };
        for key in envelope {
            object.remove(*key);
        }
    }
    payload
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            (
                "invalid_params",
                format!("Paramètre requis : {}.", names[0]),
            )
        })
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

fn to_json<T: Serialize>(value: T) -> RpcResult {
    serde_json::to_value(value).map_err(|error| {
        (
            "serialization_error",
            format!("Réponse du plan de chaîne invalide : {error}"),
        )
    })
}

fn emit_channel_plan(store: &ChannelPlanStore, events: &mut Vec<PushEvent>) -> Result<(), RpcError> {
    let summary = store.summary_json(None).map_err(rpc_error)?;
    events.push(PushEvent::new("channel_plan.updated", summary));
    Ok(())
}

fn rpc_error(error: PlanError) -> RpcError {
    (error.code, error.message)
}

#[cfg(test)]
mod tests {
    use super::request_payload;
    use serde_json::json;

    #[test]
    fn flat_rpc_payload_keeps_upsert_and_reorder_fields() {
        let pillar = request_payload(
            "channel_plan.pillars.upsert",
            &json!({ "channelId": "c1", "slug": "serie", "title": "Série", "priority": 70 }),
        );
        assert_eq!(pillar.get("slug"), Some(&json!("serie")));
        assert_eq!(pillar.get("title"), Some(&json!("Série")));
        assert_eq!(pillar.get("priority"), Some(&json!(70)));
        assert!(pillar.get("channelId").is_none());

        let item = request_payload(
            "channel_plan.items.upsert",
            &json!({
                "channelId": "c1",
                "itemId": "cpi_1",
                "pillarId": "cpl_1",
                "title": "Sujet",
                "status": "approved"
            }),
        );
        assert_eq!(item.get("itemId"), Some(&json!("cpi_1")));
        assert_eq!(item.get("pillarId"), Some(&json!("cpl_1")));
        assert_eq!(item.get("status"), Some(&json!("approved")));
        assert!(item.get("channelId").is_none());

        let reorder = request_payload(
            "channel_plan.items.reorder",
            &json!({ "channelId": "c1", "itemIds": ["a", "b"] }),
        );
        assert_eq!(reorder.get("itemIds"), Some(&json!(["a", "b"])));
        assert!(reorder.get("channelId").is_none());
    }

    #[test]
    fn flat_rpc_payload_strips_launch_envelope_but_keeps_project_fields() {
        let launch = request_payload(
            "channel_plan.launch",
            &json!({
                "itemId": "cpi_1",
                "channelId": "c1",
                "projectId": "p1",
                "projectTitle": "Nouveau",
                "force": true,
                "agentId": "agent-1",
                "maxAttemptsPerStep": 2
            }),
        );
        assert!(launch.get("itemId").is_none());
        assert!(launch.get("channelId").is_none());
        assert_eq!(launch.get("projectId"), Some(&json!("p1")));
        assert_eq!(launch.get("projectTitle"), Some(&json!("Nouveau")));
        assert_eq!(launch.get("force"), Some(&json!(true)));
        assert_eq!(launch.get("agentId"), Some(&json!("agent-1")));
        assert_eq!(launch.get("maxAttemptsPerStep"), Some(&json!(2)));

        let by_id = request_payload(
            "channel_plan.launch",
            &json!({ "id": "cpi_1", "force": true }),
        );
        assert!(by_id.get("id").is_none());
        assert_eq!(by_id, json!({ "force": true }));

        let null_request = request_payload(
            "channel_plan.launch",
            &json!({ "itemId": "cpi_1", "request": null }),
        );
        let normalized = if null_request.is_null() { json!({}) } else { null_request };
        let (channel, body) = super::extract_channel_id(&normalized).expect("null request tolerated");
        assert_eq!(channel, None);
        assert_eq!(body, json!({}));
    }
}
