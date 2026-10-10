//! Versioned host/component contract, shared directly with the native client.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_MESSAGE: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub parent_window: u64,
    pub parent_process_id: u32,
    pub bounds: Bounds,
    pub url: String,
    pub profile: PathBuf,
    pub port: u16,
    pub token: String,
    pub controlled: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Navigate { url: String },
    Back,
    Forward,
    Reload,
    Bounds { bounds: Bounds, visible: bool },
    Close,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Hello {
        schema_version: u32,
        token: String,
        process_id: u32,
    },
    Created {
        window: u64,
    },
    Page {
        url: String,
    },
    Error {
        message: String,
    },
    Closed,
}
