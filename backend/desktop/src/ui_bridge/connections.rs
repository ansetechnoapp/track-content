//! Handlers RPC UI v2 pour le centre unifié Connexions & Clés API (`connections.*`).

use crate::connections_hub;
use serde_json::Value;

fn opt_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Option<&'a str> {
    params
        .get(camel)
        .or_else(|| params.get(snake))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn req_str<'a>(params: &'a Value, camel: &str, snake: &str) -> Result<&'a str, (&'static str, String)> {
    opt_str(params, camel, snake)
        .ok_or_else(|| ("invalid_params", format!("Paramètre requis manquant : {camel}.")))
}

fn map_err(error: String) -> (&'static str, String) {
    ("connections_hub_error", error)
}

pub fn dispatch(method: &str, params: &Value) -> Result<Value, (&'static str, String)> {
    match method {
        "connections.status" => {
            let mut status = connections_hub::connections_status().map_err(map_err)?;
            if let Some(obj) = status.as_object_mut() {
                obj.insert(
                    "localAgentSubscriptions".to_owned(),
                    crate::local_chat::status_snapshot_fast(),
                );
            }
            Ok(status)
        }
        "connections.guide" => {
            let service = req_str(params, "service", "service_id")?;
            connections_hub::get_guide(service).map_err(map_err)
        }
        "connections.open_guide" => {
            let service = req_str(params, "service", "service_id")?;
            let target = opt_str(params, "target", "target");
            connections_hub::open_guide_url(service, target).map_err(map_err)
        }
        "connections.oauth.client_set" => {
            let provider = req_str(params, "provider", "provider")?;
            let client_id = opt_str(params, "clientId", "client_id");
            let delete = params
                .get("delete")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            connections_hub::oauth_client_set(provider, client_id, delete).map_err(map_err)
        }
        "connections.oauth.start" => {
            let provider = req_str(params, "provider", "provider")?;
            connections_hub::oauth_start(provider).map_err(map_err)
        }
        "connections.oauth.poll" => {
            let provider = req_str(params, "provider", "provider")?;
            let session_id = req_str(params, "sessionId", "session_id")?;
            connections_hub::oauth_poll(provider, session_id).map_err(map_err)
        }
        "connections.oauth.disconnect" => {
            let provider = req_str(params, "provider", "provider")?;
            connections_hub::oauth_disconnect(provider).map_err(map_err)
        }
        other => Err((
            "unknown_method",
            format!("Méthode connexions inconnue : {other}"),
        )),
    }
}
