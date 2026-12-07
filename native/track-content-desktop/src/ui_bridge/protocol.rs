//! Versioned JSON-RPC and push event contracts between the Rust engine and UI v2.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const UI_BRIDGE_PROTOCOL_VERSION: u32 = 1;

#[derive(Clone, Debug, Deserialize)]
pub struct RpcRequest {
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct RpcError {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RpcResponse {
    pub schema_version: u32,
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl RpcResponse {
    pub fn success(id: impl Into<String>, result: Value) -> Self {
        Self {
            schema_version: UI_BRIDGE_PROTOCOL_VERSION,
            id: id.into(),
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(
        id: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            schema_version: UI_BRIDGE_PROTOCOL_VERSION,
            id: id.into(),
            ok: false,
            result: None,
            error: Some(RpcError {
                code: code.into(),
                message: message.into(),
            }),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PushEvent {
    pub schema_version: u32,
    pub event: String,
    pub payload: Value,
}

impl PushEvent {
    pub fn new(event: impl Into<String>, payload: Value) -> Self {
        Self {
            schema_version: UI_BRIDGE_PROTOCOL_VERSION,
            event: event.into(),
            payload,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCommand {
    Minimize,
    ToggleMaximize,
    SetFullscreen(bool),
    Close,
    StartDrag,
}

impl WindowCommand {
    pub fn parse(action: &str) -> Result<Self, String> {
        match action.trim().to_ascii_lowercase().as_str() {
            "minimize" => Ok(Self::Minimize),
            "toggle_maximize" | "maximize" | "restore" => Ok(Self::ToggleMaximize),
            "enter_fullscreen" => Ok(Self::SetFullscreen(true)),
            "exit_fullscreen" => Ok(Self::SetFullscreen(false)),
            "close" => Ok(Self::Close),
            "start_drag" | "drag" => Ok(Self::StartDrag),
            other => Err(format!("Action de fenêtre inconnue « {other} ».")),
        }
    }
}
