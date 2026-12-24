use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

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
    subscribers: Mutex<Vec<(u64, Sender<String>)>>,
    next_id: AtomicU64,
}

/// Retire son abonné dès qu'il est lâché, sans attendre la prochaine diffusion.
pub struct Subscription {
    hub: Arc<EventHub>,
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.hub
            .subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|(id, _)| *id != self.id);
    }
}

impl EventHub {
    pub fn subscribe(&self) -> Receiver<String> {
        self.register().1
    }

    pub fn subscribe_scoped(self: &Arc<Self>) -> (Subscription, Receiver<String>) {
        let (id, receiver) = self.register();
        let hub = Arc::clone(self);
        (Subscription { hub, id }, receiver)
    }

    fn register(&self) -> (u64, Receiver<String>) {
        let (sender, receiver) = mpsc::channel();
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((id, sender));
        (id, receiver)
    }

    pub fn broadcast(&self, event: &PushEvent) {
        let Ok(serialized) = serde_json::to_string(event) else {
            return;
        };
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|(_, sender)| sender.send(serialized.clone()).is_ok());
    }

    pub fn client_count(&self) -> usize {
        self.subscribers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }
}

pub mod cli_notify;
