use serde::Serialize;
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;

pub const UI_BRIDGE_PROTOCOL_VERSION: u32 = 1;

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

#[derive(Default)]
pub struct EventHub {
    subscribers: Mutex<Vec<Sender<String>>>,
}

impl EventHub {
    pub fn subscribe(&self) -> Receiver<String> {
        let (sender, receiver) = mpsc::channel();
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(sender);
        receiver
    }

    pub fn broadcast(&self, event: &PushEvent) {
        let Ok(serialized) = serde_json::to_string(event) else {
            return;
        };
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|sender| sender.send(serialized.clone()).is_ok());
    }

    pub fn client_count(&self) -> usize {
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }
}

pub mod cli_notify;
