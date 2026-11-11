mod actor;
pub mod contract;
pub mod store;
pub use actor::{RuntimeActor, RuntimeActorReply, UiDecision};
#[cfg(test)]
mod tests;

use serde_json::Value;
use std::sync::{Mutex, TryLockError};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SnapshotPublicationState {
    Active,
    Publishing,
    Cancelled,
    TimedOutAfterPublish,
    Completed,
}

pub struct SnapshotWorkerResult {
    pub request_id: String,
    pub outcome: SnapshotWorkerOutcome,
}

pub struct SnapshotSaveWorker {
    pub request_id: String,
    pub receiver: std::sync::mpsc::Receiver<SnapshotWorkerResult>,
    pub control: std::sync::Arc<SnapshotControl>,
    pub timed_out: bool,
}

pub enum SnapshotWorkerOutcome {
    Saved(Value),
    Failed(String),
    Cancelled { cleanup_error: Option<String> },
}

/// Serializes the timeout/cancel decision against publishing a completed PNG.
pub struct SnapshotControl {
    state: Mutex<SnapshotPublicationState>,
    artifact_paths: Mutex<Option<(std::path::PathBuf, std::path::PathBuf)>>,
    cleanup_error: Mutex<Option<String>>,
}

impl SnapshotControl {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SnapshotPublicationState::Active),
            artifact_paths: Mutex::new(None),
            cleanup_error: Mutex::new(None),
        }
    }

    pub fn record_artifact_paths(&self, temporary: std::path::PathBuf, output: std::path::PathBuf) {
        *self
            .artifact_paths
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((temporary, output));
    }

    pub fn artifact_paths(&self) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
        let paths = match self.artifact_paths.try_lock() {
            Ok(paths) => paths,
            Err(TryLockError::WouldBlock) => return None,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
        };
        paths.clone()
    }

    pub fn record_cleanup_error(&self, error: String) {
        *self
            .cleanup_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error);
    }

    pub fn take_cleanup_error(&self) -> Option<String> {
        self.cleanup_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }

    /// Returns true if cancellation won or had already won before publication.
    /// False means publication was admitted/completed or the brief gate lock is busy.
    /// The UI uses `try_lock` so this arbitration never waits on the UI thread.
    pub fn cancel_before_publish(&self) -> bool {
        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => return false,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
        };
        match *state {
            SnapshotPublicationState::Active => {
                *state = SnapshotPublicationState::Cancelled;
                true
            }
            SnapshotPublicationState::Cancelled
            | SnapshotPublicationState::TimedOutAfterPublish => true,
            SnapshotPublicationState::Publishing | SnapshotPublicationState::Completed => false,
        }
    }

    /// Marks a request expired without waiting for the filesystem worker.
    /// A worker already inside publication stays tracked and must clean up when
    /// its filesystem operation returns.
    pub fn expire(&self) -> bool {
        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::WouldBlock) => return false,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
        };
        match *state {
            SnapshotPublicationState::Active => {
                *state = SnapshotPublicationState::Cancelled;
                true
            }
            SnapshotPublicationState::Publishing => {
                *state = SnapshotPublicationState::TimedOutAfterPublish;
                true
            }
            SnapshotPublicationState::Cancelled
            | SnapshotPublicationState::TimedOutAfterPublish => true,
            SnapshotPublicationState::Completed => false,
        }
    }

    /// The deadline check and publication decision share one short critical section.
    /// Filesystem calls happen after the lock is released.
    pub fn begin_publish_before(&self, deadline: Instant) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *state {
            SnapshotPublicationState::Active if Instant::now() < deadline => {
                *state = SnapshotPublicationState::Publishing;
                true
            }
            SnapshotPublicationState::Active => {
                *state = SnapshotPublicationState::Cancelled;
                false
            }
            SnapshotPublicationState::Publishing
            | SnapshotPublicationState::Cancelled
            | SnapshotPublicationState::TimedOutAfterPublish
            | SnapshotPublicationState::Completed => false,
        }
    }

    /// Commits a published file only if the complete publication finished in
    /// time and the UI has not already expired the request.
    pub fn finish_publish_before(&self, deadline: Instant) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *state {
            SnapshotPublicationState::Publishing if Instant::now() < deadline => {
                *state = SnapshotPublicationState::Completed;
                true
            }
            SnapshotPublicationState::Publishing => {
                *state = SnapshotPublicationState::TimedOutAfterPublish;
                false
            }
            SnapshotPublicationState::Active => {
                *state = SnapshotPublicationState::Cancelled;
                false
            }
            SnapshotPublicationState::Cancelled
            | SnapshotPublicationState::TimedOutAfterPublish
            | SnapshotPublicationState::Completed => false,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        matches!(
            *state,
            SnapshotPublicationState::Cancelled | SnapshotPublicationState::TimedOutAfterPublish
        )
    }
}

pub struct Session {
    pub id: String,
    pub store: store::Store,
    close_result: Option<Result<(), String>>,
}
impl Session {
    pub fn open() -> Result<Self, String> {
        let store = store::Store::open()?;
        let id = uuid::Uuid::new_v4().to_string();
        store.register(&id)?;
        Ok(Self {
            id,
            store,
            close_result: None,
        })
    }

    pub fn close(&mut self) -> Result<(), String> {
        if let Some(result) = &self.close_result {
            return result.clone();
        }
        let result = self.store.close(&self.id);
        if let Err(error) = &result {
            eprintln!("Fermeture du canal agents : {error}");
        }
        self.close_result = Some(result.clone());
        result
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.close_result.is_none() {
            let _ = self.close();
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub enum RuntimeActorShutdownState {
    #[default]
    Running,
    Requested,
    Complete,
    Failed(String),
    AllowClose,
}

impl RuntimeActorShutdownState {
    pub fn prepare_close(&mut self, actor_running: bool) -> bool {
        match self {
            Self::Running if actor_running => {
                *self = Self::Requested;
                false
            }
            Self::Running => {
                *self = Self::Complete;
                true
            }
            Self::Requested | Self::Failed(_) => false,
            Self::Complete | Self::AllowClose => true,
        }
    }

    pub fn stay_open(&mut self) {
        if matches!(self, Self::Failed(_)) {
            *self = Self::Running;
        }
    }

    pub fn close_anyway(&mut self) {
        if matches!(self, Self::Failed(_)) {
            *self = Self::AllowClose;
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub last_poll: Option<Instant>,
    pub messages: Vec<Value>,
    pub cursor: i64,
    pub error: Option<String>,
    pub actor: Option<RuntimeActor>,
    pub actor_generation: u64,
    pub actor_shutdown_state: RuntimeActorShutdownState,
    pub actor_shutdown_command_sent: bool,
    pub actor_retry_at: Option<Instant>,
    pub pending_actor_decision: Option<(u64, UiDecision)>,
    pub pending_completion: Option<(contract::Request, Result<Value, String>)>,
    pub pending_completion_queue:
        std::collections::VecDeque<(contract::Request, Result<Value, String>)>,
    pub pending_input: Option<(contract::Request, u64)>,
    /// The monotonic deadline includes time spent waiting in the SQLite queue.
    pub pending_snapshot: Option<(contract::Request, Instant)>,
    /// Lifecycle for the sole active save worker, retained after its request times out.
    pub snapshot_worker: Option<SnapshotSaveWorker>,
    /// Secondary worker diagnostics after the timed-out reply was completed.
    pub snapshot_warning: Option<String>,
    pub input_frames: std::collections::VecDeque<Vec<eframe::egui::Event>>,
    pub frame_serial: u64,
    pub injected_this_frame: bool,
    pub input_started: bool,
    pub viewport: [f32; 3],
}

impl Workspace {
    pub fn queue_completion(&mut self, request: contract::Request, outcome: Result<Value, String>) {
        if self.pending_completion.is_none() {
            self.pending_completion = Some((request, outcome));
        } else {
            self.pending_completion_queue.push_back((request, outcome));
        }
    }

    pub fn acknowledge_completion(&mut self, request_id: &str) {
        if self
            .pending_completion
            .as_ref()
            .is_some_and(|(request, _)| request.request_id == request_id)
        {
            self.pending_completion = self.pending_completion_queue.pop_front();
        }
    }

    pub fn blocks_agent_queue(&self) -> bool {
        self.pending_input.is_some() || self.pending_snapshot.is_some()
    }

    pub fn snapshot_in_flight(&self) -> bool {
        self.pending_snapshot.is_some() || self.snapshot_worker.is_some()
    }
}
