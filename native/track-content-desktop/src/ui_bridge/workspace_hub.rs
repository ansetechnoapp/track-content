use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::storage::Database;
use crate::workspace_hub::store::{NicheLinkInput, WorkspaceHubStore};
use serde_json::{Value, json};

type RpcError = (&'static str, String);
type RpcResult = Result<Value, RpcError>;

pub fn dispatch(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<RpcResult> {
    if !method.starts_with("workspace.") {
        return None;
    }
    if method.starts_with("workspace.lease.") {
        return super::workspace_leases::dispatch(method, params, events);
    }
    let mut store = match WorkspaceHubStore::open() {
        Ok(store) => store,
        Err(error) => return Some(Err((error.code, error.message))),
    };
    let result = match method {
        "workspace.status" => store.status_json().map_err(rpc_error),
        "workspace.account.list" => store
            .list_accounts()
            .map(|accounts| json!({ "accounts": accounts }))
            .map_err(rpc_error),
        "workspace.account.create" => {
            let payload = request_payload(method, params);
            optional_bool(params, "activate").and_then(|activate| {
                store
                    .create_account(&payload, activate)
                    .and_then(to_json)
                    .map_err(rpc_error)
            })
        }
        "workspace.account.login" => required_string(
            params,
            &["accountId", "account_id", "handle"],
        )
        .and_then(|account_id| {
            optional_string(params, &["pin"]).and_then(|pin| {
                let status = store.login_account(&account_id, pin.as_deref()).map_err(rpc_error)?;
                align_active_project_to_channel(&status, context, events);
                events.push(PushEvent::new("workspace.changed", status.clone()));
                Ok(status)
            })
        }),
        "workspace.account.update" => {
            let payload = request_payload(method, params);
            required_string(params, &["accountId", "account_id"]).and_then(|account_id| {
                store
                    .update_account(&account_id, &payload)
                    .and_then(to_json)
                    .map_err(rpc_error)
            })
        }
        "workspace.account.lock" => store.lock_account().map_err(rpc_error),
        "workspace.account.unlock" => {
            optional_string(params, &["pin"]).and_then(|pin| {
                store
                    .unlock_account(pin.as_deref())
                    .map_err(rpc_error)
            })
        }
        "workspace.channel.list" => {
            optional_string(params, &["accountId", "account_id"]).and_then(|account_id| {
                optional_bool_names(params, &["includeArchived", "include_archived"]).and_then(
                    |include_archived| {
                        store
                            .list_channels(account_id.as_deref(), include_archived)
                            .map(|channels| json!({ "channels": channels }))
                            .map_err(rpc_error)
                    },
                )
            })
        }
        // Lit le catalogue du Navigateur sans démarrer Chromium.
        "workspace.browser_sessions" => crate::workspace_hub::store::cef_sessions()
            .map(|sessions| json!({ "sessions": sessions }))
            .ok_or_else(|| {
                (
                    "browser_sessions_unreadable",
                    "La liste des sessions du navigateur est illisible. Ouvrez le Navigateur puis réessayez.".to_owned(),
                )
            }),
        "workspace.channel.create" => {
            let payload = request_payload(method, params);
            optional_bool(params, "activate").and_then(|activate| {
                store
                    .create_channel(&payload, activate)
                    .and_then(to_json)
                    .map_err(rpc_error)
            })
        }
        "workspace.channel.activate" => {
            required_string(params, &["channelId", "channel_id"]).and_then(|channel_id| {
                let status = store.activate_channel(&channel_id).map_err(rpc_error)?;
                align_active_project_to_channel(&status, context, events);
                events.push(PushEvent::new("workspace.changed", status.clone()));
                Ok(status)
            })
        }
        "workspace.channel.update" => {
            let payload = request_payload(method, params);
            required_string(params, &["channelId", "channel_id"]).and_then(|channel_id| {
                store
                    .update_channel(&channel_id, &payload)
                    .and_then(to_json)
                    .map_err(rpc_error)
            })
        }
        "workspace.channel.assign_project" => {
            required_string(params, &["projectId", "project_id"]).and_then(|project_id| {
                required_string(params, &["channelId", "channel_id"]).and_then(|channel_id| {
                    optional_string(params, &["role"]).and_then(|role| {
                        store
                            .assign_project(
                                &project_id,
                                &channel_id,
                                role.as_deref().unwrap_or("production"),
                            )
                            .and_then(to_json)
                            .map_err(rpc_error)
                    })
                })
            })
        }
        "workspace.channel.niches" => {
            optional_string(params, &["channelId", "channel_id", "channel"]).and_then(
                |channel_ref| {
                    store
                        .list_channel_niches(channel_ref.as_deref())
                        .map_err(rpc_error)
                },
            )
        }
        "workspace.channel.link_niche" => {
            required_string(params, &["channelId", "channel_id", "channel"]).and_then(
                |channel_ref| {
                    required_string(params, &["nicheId", "niche_id", "niche"]).and_then(
                        |niche_ref| {
                            let role = optional_string(params, &["role"])?;
                            let notes = optional_string(params, &["notes"])?;
                            let share_pct = optional_u32(params, &["sharePct", "share_pct"])?;
                            let is_primary =
                                optional_tri_bool(params, &["isPrimary", "is_primary"])?;
                            let sync_identity = optional_tri_bool(
                                params,
                                &["syncIdentity", "sync_identity"],
                            )?
                            .unwrap_or(true);
                            store
                                .link_niche(
                                    &channel_ref,
                                    NicheLinkInput {
                                        niche_ref,
                                        role,
                                        share_pct,
                                        is_primary,
                                        notes,
                                    },
                                    sync_identity,
                                )
                                .and_then(to_json)
                                .map_err(rpc_error)
                        },
                    )
                },
            )
        }
        "workspace.channel.unlink_niche" => {
            required_string(params, &["channelId", "channel_id", "channel"]).and_then(
                |channel_ref| {
                    required_string(params, &["nicheId", "niche_id", "niche"]).and_then(
                        |niche_ref| {
                            store
                                .unlink_niche(&channel_ref, &niche_ref)
                                .and_then(to_json)
                                .map_err(rpc_error)
                        },
                    )
                },
            )
        }
        "workspace.channel.set_niches" => {
            required_string(params, &["channelId", "channel_id", "channel"]).and_then(
                |channel_ref| {
                    let payload = request_payload(method, params);
                    store
                        .set_channel_niches(&channel_ref, &payload)
                        .and_then(to_json)
                        .map_err(rpc_error)
                },
            )
        }
        _ => return Some(Err(("unknown_method", format!("Méthode workspace inconnue : {method}")))),
    };
    let read_only = matches!(
        method,
        "workspace.status"
            | "workspace.account.list"
            | "workspace.channel.list"
            | "workspace.channel.niches"
            | "workspace.browser_sessions"
    );
    if result.is_ok()
        && !read_only
        && let Ok(summary) = store.status_json()
    {
        events.push(PushEvent::new("workspace.changed", summary));
    }
    Some(result)
}

fn request_payload(method: &str, params: &Value) -> Value {
    if let Some(payload) = params.get("request").or_else(|| params.get("payload")) {
        return payload.clone();
    }
    let mut payload = params.clone();
    if let Some(object) = payload.as_object_mut() {
        object.remove("channelId");
        object.remove("channel_id");
        object.remove("channel");
        object.remove("activate");
        if method != "workspace.channel.create" {
            object.remove("accountId");
            object.remove("account_id");
        }
    }
    payload
}

fn optional_u32(params: &Value, names: &[&str]) -> Result<Option<u32>, RpcError> {
    let mut result = None;
    for name in names {
        if let Some(value) = params.get(*name) {
            if result.is_some() {
                return Err((
                    "invalid_params",
                    format!("Les paramètres {names:?} ne peuvent pas être combinés."),
                ));
            }
            if value.is_null() {
                continue;
            }
            let raw = value.as_u64().ok_or_else(|| {
                ("invalid_params", format!("Le paramètre {name} doit être un entier positif."))
            })?;
            result = Some(u32::try_from(raw).unwrap_or(u32::MAX));
        }
    }
    Ok(result)
}

fn optional_tri_bool(params: &Value, names: &[&str]) -> Result<Option<bool>, RpcError> {
    let mut result = None;
    for name in names {
        if let Some(value) = params.get(*name) {
            if result.is_some() {
                return Err((
                    "invalid_params",
                    format!("Les paramètres {names:?} ne peuvent pas être combinés."),
                ));
            }
            if value.is_null() {
                continue;
            }
            result = Some(value.as_bool().ok_or_else(|| {
                ("invalid_params", format!("Le paramètre {name} doit être booléen."))
            })?);
        }
    }
    Ok(result)
}

fn optional_string(params: &Value, names: &[&str]) -> Result<Option<String>, RpcError> {
    let mut result = None;
    for name in names {
        if let Some(value) = params.get(*name) {
            if result.is_some() {
                return Err((
                    "invalid_params",
                    format!("Les paramètres {names:?} ne peuvent pas être combinés."),
                ));
            }
            let value = value.as_str().ok_or_else(|| {
                ("invalid_params", format!("Le paramètre {name} doit être une chaîne."))
            })?;
            result = Some(value.to_owned());
        }
    }
    Ok(result)
}

fn required_string(params: &Value, names: &[&str]) -> Result<String, RpcError> {
    optional_string(params, names)?.filter(|value| !value.trim().is_empty()).ok_or_else(|| {
        (
            "invalid_params",
            format!("Le paramètre {} est requis.", names[0]),
        )
    })
}

fn optional_bool(params: &Value, name: &str) -> Result<bool, RpcError> {
    optional_bool_names(params, &[name])
}

fn optional_bool_names(params: &Value, names: &[&str]) -> Result<bool, RpcError> {
    let mut result = None;
    for name in names {
        if let Some(value) = params.get(*name) {
            if result.is_some() {
                return Err((
                    "invalid_params",
                    format!("Les paramètres {names:?} ne peuvent pas être combinés."),
                ));
            }
            result = Some(value.as_bool().ok_or_else(|| {
                ("invalid_params", format!("Le paramètre {name} doit être booléen."))
            })?);
        }
    }
    Ok(result.unwrap_or(false))
}

fn to_json(value: impl serde::Serialize) -> crate::workspace_hub::HubResult<Value> {
    serde_json::to_value(value).map_err(|error| {
        crate::workspace_hub::HubError::new("serialization_error", error.to_string())
    })
}

fn rpc_error(error: crate::workspace_hub::HubError) -> (&'static str, String) {
    (error.code, error.message)
}

fn project_belongs_to_channel(
    status: &Value,
    project_id: &str,
    channel_id: &str,
) -> bool {
    if project_id.is_empty() || channel_id.is_empty() {
        return false;
    }
    status
        .get("projectChannelMap")
        .and_then(Value::as_object)
        .and_then(|map| map.get(project_id))
        .and_then(|binding| binding.get("channelId"))
        .and_then(Value::as_str)
        == Some(channel_id)
}

fn align_active_project_to_channel(
    status: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) {
    let active_channel_id = status
        .get("activeChannel")
        .and_then(|channel| channel.get("channelId"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let current_project_id = {
        let state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_project_id.clone()
    };
    if project_belongs_to_channel(status, &current_project_id, active_channel_id) {
        return;
    }
    let Ok(mut database) = Database::open() else {
        return;
    };
    let Ok((active_projects, _archived)) =
        super::handlers::load_project_lists(&database)
    else {
        return;
    };
    let matched = active_projects
        .into_iter()
        .find(|project| project_belongs_to_channel(status, &project.project_id, active_channel_id));
    if let Some(project) = matched {
        let draft_id = project.draft_id.clone().unwrap_or_default();
        let _ = database.set_setting_text("active_project_id", &project.project_id);
        {
            let mut state = context
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.active_project_id = project.project_id.clone();
            state.active_folder_id = project.folder_id.clone();
            state.active_project_title = project.title.clone();
            state.active_draft_id = draft_id.clone();
        }
        context.notify_host_wakeup();
        events.push(PushEvent::new(
            "project.changed",
            json!({
                "activeProject": {
                    "projectId": project.project_id,
                    "folderId": project.folder_id,
                    "title": project.title,
                    "draftId": draft_id,
                }
            }),
        ));
    } else if !current_project_id.is_empty() {
        let _ = database.set_setting_text("active_project_id", "");
        {
            let mut state = context
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.active_project_id.clear();
            state.active_folder_id.clear();
            state.active_project_title.clear();
            state.active_draft_id.clear();
        }
        context.notify_host_wakeup();
        events.push(PushEvent::new(
            "project.changed",
            json!({
                "activeProject": {
                    "projectId": "",
                    "folderId": "",
                    "title": "",
                    "draftId": "",
                }
            }),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_belongs_to_channel_checks_map_and_ids() {
        let status = json!({
            "projectChannelMap": {
                "proj-1": { "channelId": "chan-a", "accountId": "acc-1" },
                "proj-2": { "channelId": "chan-b", "accountId": "acc-1" }
            }
        });
        assert!(project_belongs_to_channel(&status, "proj-1", "chan-a"));
        assert!(!project_belongs_to_channel(&status, "proj-1", "chan-b"));
        assert!(!project_belongs_to_channel(&status, "proj-missing", "chan-a"));
        assert!(!project_belongs_to_channel(&status, "", "chan-a"));
        assert!(!project_belongs_to_channel(&status, "proj-1", ""));
    }
}
