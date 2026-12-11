//! HyperFrames Studio RPC and shared UI v2 state.

use super::{handlers::BridgeContext, protocol::PushEvent};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
#[derive(Default)]
pub struct HyperframesViewportRequest {
    pub visible: bool,
    pub rect: Option<super::browser::BrowserViewportRect>,
    pub overlay_occluding: bool,
    pub use_shared_error_feedback: bool,
}


#[derive(Default)]
pub struct UiV2HyperframesHostState {
    pub snapshot: Value,
    pub viewport: HyperframesViewportRequest,
    pub pending_commands: Vec<HyperframesCommand>,
}

#[derive(Clone, Debug)]
pub enum HyperframesCommand {
    Start(String),
    Reload,
    Back,
    Forward,
}

pub type SharedHyperframesHostState = Arc<Mutex<UiV2HyperframesHostState>>;

pub fn shared_initial_state() -> SharedHyperframesHostState {
    Arc::new(Mutex::new(UiV2HyperframesHostState {
        snapshot: json!({
            "projectId": "",
            "starting": false,
            "checking": false,
            "connected": false,
            "attempted": false,
            "currentUrl": "",
            "canGoBack": false,
            "canGoForward": false,
            "notice": null,
            "noticeIsError": false,
            "error": null,
            "statusBadge": "waiting",
            "windowsSupported": cfg!(windows)
        }),
        ..Default::default()
    }))
}

pub fn dispatch(
    request: &super::protocol::RpcRequest,
    context: &BridgeContext,
) -> (super::protocol::RpcResponse, Vec<PushEvent>) {
    let method = request.method.as_str();
    let params = &request.params;
    let mut state = context
        .hyperframes_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let result = match method {
        "hyperframes.state" => Ok(state.snapshot.clone()),
        "hyperframes.viewport.sync" => {
            state.viewport.visible =
                params.get("visible").and_then(Value::as_bool).unwrap_or(false);
            state.viewport.overlay_occluding = params
                .get("overlayOccluding")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            state.viewport.use_shared_error_feedback = params
                .get("useSharedErrorFeedback")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            state.viewport.rect = params.get("rect").and_then(|value| {
                Some(super::browser::BrowserViewportRect {
                    x: value.get("x")?.as_f64()?,
                    y: value.get("y")?.as_f64()?,
                    width: value.get("width")?.as_f64()?,
                    height: value.get("height")?.as_f64()?,
                })
            });
            Ok(json!({"ok": true}))
        }
        "hyperframes.start" => {
            let project_id = params
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            state.pending_commands.push(HyperframesCommand::Start(project_id));
            Ok(json!({"ok": true}))
        }
        "hyperframes.reload" => {
            state.pending_commands.push(HyperframesCommand::Reload);
            Ok(json!({"ok": true}))
        }
        "hyperframes.back" => {
            state.pending_commands.push(HyperframesCommand::Back);
            Ok(json!({"ok": true}))
        }
        "hyperframes.forward" => {
            state.pending_commands.push(HyperframesCommand::Forward);
            Ok(json!({"ok": true}))
        }
        _ => Err(("unknown_method", format!("Méthode RPC inconnue : {method}"))),
    };

    drop(state);
    if method != "hyperframes.state" && result.is_ok() {
        context.notify_host_wakeup();
    }
    match result {
        Ok(value) => (
            super::protocol::RpcResponse::success(request.id.clone(), value),
            Vec::new(),
        ),
        Err((code, message)) => (
            super::protocol::RpcResponse::failure(request.id.clone(), code, message),
            Vec::new(),
        ),
    }
}
