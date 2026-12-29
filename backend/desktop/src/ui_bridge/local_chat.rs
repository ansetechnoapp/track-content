//! Pont JSON-RPC UI v2 pour le Chat multi-abonnements intégré (`chat.*`).

use super::handlers::BridgeContext;
use crate::local_chat::{
    self,
    runner::{ChatSendRequest, normalize_effort, normalize_mode, normalize_provider_id},
    store::LocalChatStore,
    usage::FallbackPolicy,
};
use serde_json::{Value, json};

type RpcResult = Result<Value, (&'static str, String)>;

fn opt_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Option<&'a str> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn req_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Result<&'a str, (&'static str, String)> {
    opt_str(params, camel, snake)
        .ok_or_else(|| ("invalid_params", format!("Paramètre requis manquant : {camel}.")))
}

pub fn dispatch(
    method: &str,
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    match method {
        "chat.status" => Ok(local_chat::status_snapshot_fast()),
        "chat.models.list" => Ok(local_chat::status_snapshot_fast()),
        "chat.models.refresh" => local_chat::refresh_all_providers_blocking()
            .map_err(|e| ("chat_refresh_failed", e)),
        "chat.models.favorite" => {
            let provider_id = normalize_provider_id(req_str(params, "providerId", "provider_id")?)
                .map_err(|e| ("invalid_params", e))?;
            let model_id = req_str(params, "modelId", "model_id")?;
            let favorite = params
                .get("favorite")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let mut store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let favorites = store
                .set_favorite(provider_id, model_id, favorite)
                .map_err(|e| ("chat_favorite_failed", e))?;
            Ok(json!({ "ok": true, "favorites": favorites }))
        }
        "chat.usage.status" => {
            let tid = opt_str(params, "threadId", "thread_id");
            local_chat::usage_status_fast(tid).map_err(|e| ("chat_usage_failed", e))
        }
        "chat.usage.refresh" => {
            let tid = opt_str(params, "threadId", "thread_id");
            local_chat::refresh_usage_with_hub(tid, context.hub.clone())
                .map_err(|e| ("chat_usage_refresh_failed", e))
        }
        "chat.fallback.get" => {
            let policy = local_chat::get_fallback_policy().map_err(|e| ("chat_fallback_failed", e))?;
            Ok(json!({ "ok": true, "policy": policy }))
        }
        "chat.fallback.set" => {
            let current = local_chat::get_fallback_policy().unwrap_or_default();
            let mode = opt_str(params, "mode", "mode")
                .unwrap_or(&current.mode)
                .to_owned();
            let order = params
                .get("order")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
                .filter(|v| !v.is_empty())
                .unwrap_or(current.order);
            let allow_claude_oauth_probe = params
                .get("allowClaudeOauthProbe")
                .or_else(|| params.get("allow_claude_oauth_probe"))
                .and_then(Value::as_bool)
                .unwrap_or(current.allow_claude_oauth_probe);
            let saved = local_chat::set_fallback_policy(&FallbackPolicy {
                mode,
                order,
                allow_claude_oauth_probe,
            })
            .map_err(|e| ("chat_fallback_save_failed", e))?;
            Ok(json!({ "ok": true, "policy": saved }))
        }
        "chat.threads.list" => {
            let pid = opt_str(params, "projectId", "project_id").or(
                (!active_project_id.trim().is_empty()).then_some(active_project_id),
            );
            let store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let threads = store
                .list_threads(pid)
                .map_err(|e| ("chat_threads_failed", e))?;
            Ok(json!({ "ok": true, "threads": threads }))
        }
        "chat.threads.get" => {
            let thread_id = req_str(params, "threadId", "thread_id")?;
            let store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let detail = store
                .get_thread_detail(thread_id)
                .map_err(|e| ("chat_thread_failed", e))?
                .ok_or(("not_found", format!("Fil introuvable : {thread_id}")))?;
            let thread_context = store.get_thread_usage(thread_id).ok().flatten();
            Ok(json!({
                "ok": true,
                "running": context.chat_manager.is_thread_running(thread_id),
                "thread": detail.thread,
                "messages": detail.messages,
                "threadContext": thread_context,
            }))
        }
        "chat.threads.create" => {
            let pid = opt_str(params, "projectId", "project_id").unwrap_or(active_project_id);
            let title = opt_str(params, "title", "title");
            let provider_id = opt_str(params, "providerId", "provider_id")
                .map(normalize_provider_id)
                .transpose()
                .map_err(|e| ("invalid_params", e))?
                .unwrap_or(local_chat::providers::PROVIDER_CLAUDE);
            let model_id = opt_str(params, "modelId", "model_id").unwrap_or("sonnet");
            let effort = normalize_effort(opt_str(params, "effort", "effort").unwrap_or("medium"));
            let mode = normalize_mode(opt_str(params, "mode", "mode").unwrap_or("conseil"));
            let mut store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let thread = store
                .create_thread(pid, title, provider_id, model_id, effort, mode)
                .map_err(|e| ("chat_thread_create_failed", e))?;
            Ok(json!({ "ok": true, "thread": thread }))
        }
        "chat.threads.fork_summary" => {
            let thread_id = req_str(params, "threadId", "thread_id")?;
            let mut store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let detail = store
                .fork_thread_with_summary(thread_id)
                .map_err(|e| ("chat_thread_fork_failed", e))?;
            Ok(json!({
                "ok": true,
                "thread": detail.thread,
                "messages": detail.messages,
            }))
        }
        "chat.threads.delete" => {
            let thread_id = req_str(params, "threadId", "thread_id")?;
            let _ = context.chat_manager.cancel_thread(thread_id);
            let mut store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            let deleted = store
                .delete_thread(thread_id)
                .map_err(|e| ("chat_thread_delete_failed", e))?;
            Ok(json!({ "ok": true, "deleted": deleted, "threadId": thread_id }))
        }
        "chat.threads.save_draft" => {
            let thread_id = req_str(params, "threadId", "thread_id")?;
            let draft_text = params
                .get("draftText")
                .or_else(|| params.get("draft_text"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let draft_entities = params
                .get("draftEntities")
                .or_else(|| params.get("draft_entities"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut store = LocalChatStore::open().map_err(|e| ("chat_store_failed", e))?;
            store
                .save_draft(thread_id, draft_text, &draft_entities)
                .map_err(|e| ("chat_draft_failed", e))?;
            Ok(json!({ "ok": true, "threadId": thread_id }))
        }
        "chat.send" => {
            let pid = opt_str(params, "projectId", "project_id")
                .unwrap_or(active_project_id)
                .to_owned();
            let prompt = req_str(params, "prompt", "prompt")?.to_owned();
            let provider_id = req_str(params, "providerId", "provider_id")?.to_owned();
            let model_id = req_str(params, "modelId", "model_id")?.to_owned();
            let effort = opt_str(params, "effort", "effort")
                .unwrap_or("medium")
                .to_owned();
            let mode = opt_str(params, "mode", "mode")
                .unwrap_or("conseil")
                .to_owned();
            let thread_id = opt_str(params, "threadId", "thread_id").map(str::to_owned);
            let entities = params
                .get("entities")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let studio_context = params
                .get("studioContext")
                .or_else(|| params.get("studio_context"))
                .cloned();
            let req = ChatSendRequest {
                project_id: pid,
                thread_id,
                prompt,
                provider_id,
                model_id,
                effort,
                mode,
                entities,
                studio_context,
            };
            context
                .chat_manager
                .start_turn(req, context.hub.clone())
                .map_err(|e| ("chat_send_failed", e))
        }
        "chat.cancel" => {
            let thread_id = req_str(params, "threadId", "thread_id")?;
            let cancelled = context.chat_manager.cancel_thread(thread_id);
            Ok(json!({ "ok": true, "cancelled": cancelled, "threadId": thread_id }))
        }
        other => Err(("unknown_method", format!("Méthode chat inconnue : {other}"))),
    }
}
