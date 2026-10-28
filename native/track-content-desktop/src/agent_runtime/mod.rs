pub mod contract;
pub mod store;
#[cfg(test)]
mod tests;

use serde_json::Value;
use std::time::Instant;

pub struct SnapshotWorkerResult {
    pub request_id: String,
    pub result: Result<Value, String>,
}

pub struct Session {
    pub id: String,
    pub store: store::Store,
}
impl Session {
    pub fn open() -> Result<Self, String> {
        let store = store::Store::open()?;
        let id = uuid::Uuid::new_v4().to_string();
        store.register(&id)?;
        Ok(Self { id, store })
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Err(error) = self.store.close(&self.id) {
            eprintln!("Fermeture du canal agents : {error}");
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub session: Option<Session>,
    pub last_poll: Option<Instant>,
    pub last_state: Value,
    pub draft: String,
    pub messages: Vec<Value>,
    pub cursor: i64,
    pub error: Option<String>,
    pub pending_completion: Option<(contract::Request, Result<Value, String>)>,
    pub pending_input: Option<(contract::Request, u64)>,
    pub pending_snapshot: Option<(contract::Request, Instant)>,
    pub snapshot_receiver: Option<std::sync::mpsc::Receiver<SnapshotWorkerResult>>,
    pub input_frames: std::collections::VecDeque<Vec<eframe::egui::Event>>,
    pub frame_serial: u64,
    pub injected_this_frame: bool,
    pub input_started: bool,
    pub viewport: [f32; 3],
    pub request_rect: Option<[f32; 4]>,
    pub send_rect: Option<[f32; 4]>,
}
