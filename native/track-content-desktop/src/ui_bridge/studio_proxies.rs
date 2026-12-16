use serde_json::Value;

use super::handlers::BridgeContext;

fn resolve_project_id(params: &Value, context: &BridgeContext) -> String {
    params
        .get("projectId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            context
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .active_project_id
                .clone()
        })
}

fn resolve_composition_id(params: &Value) -> Option<String> {
    params
        .get("compositionId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn to_rpc_value<T: serde::Serialize>(value: T) -> Result<Value, (&'static str, String)> {
    serde_json::to_value(value).map_err(|err| ("internal_error", err.to_string()))
}

pub(crate) fn handle_studio_proxies(
    method: &str,
    params: &Value,
    context: &BridgeContext,
) -> Option<Result<Value, (&'static str, String)>> {
    match method {
        "studio.media.proxies.status" => {
            let project_id = resolve_project_id(params, context);
            let comp_id = resolve_composition_id(params);
            let res = context
                .proxy_jobs
                .status(&project_id, comp_id.as_deref())
                .map_err(|e| ("invalid_params", e))
                .and_then(to_rpc_value);
            Some(res)
        }
        "studio.media.proxies.toggle" => {
            let project_id = resolve_project_id(params, context);
            let comp_id = resolve_composition_id(params);
            let Some(enabled) = params.get("enabled").and_then(Value::as_bool) else {
                return Some(Err((
                    "invalid_params",
                    "Paramètre booléen 'enabled' requis.".to_owned(),
                )));
            };
            let res = context
                .proxy_jobs
                .set_enabled(&project_id, comp_id.as_deref(), enabled, context.hub.as_ref())
                .map_err(|e| ("invalid_params", e))
                .and_then(to_rpc_value);
            Some(res)
        }
        "studio.media.proxies.build" => {
            let project_id = resolve_project_id(params, context);
            let comp_id = resolve_composition_id(params);
            let asset_ids = params.get("assetIds").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            });
            let res = context
                .proxy_jobs
                .start_build(
                    &project_id,
                    comp_id.as_deref(),
                    asset_ids,
                    context.hub.clone(),
                )
                .map_err(|e| ("invalid_params", e))
                .and_then(to_rpc_value);
            Some(res)
        }
        "studio.media.proxies.cancel" => {
            let project_id = resolve_project_id(params, context);
            let comp_id = resolve_composition_id(params);
            let res = context
                .proxy_jobs
                .cancel(&project_id, comp_id.as_deref(), context.hub.as_ref())
                .map_err(|e| ("invalid_params", e))
                .and_then(to_rpc_value);
            Some(res)
        }
        "studio.media.proxies.clear" => {
            let project_id = resolve_project_id(params, context);
            let comp_id = resolve_composition_id(params);
            let res = context
                .proxy_jobs
                .clear(&project_id, comp_id.as_deref(), context.hub.as_ref())
                .map_err(|e| ("invalid_params", e))
                .and_then(to_rpc_value);
            Some(res)
        }
        _ => None,
    }
}
