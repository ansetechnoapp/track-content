#[path = "../../../src/agent_runtime/contract.rs"]
pub mod contract;
#[path = "../../../src/agent_runtime/skill_telemetry.rs"]
pub mod skill_telemetry;
#[path = "../../../src/agent_runtime/store.rs"]
pub mod store;
#[path = "../../../src/agent_runtime/actor.rs"]
pub mod actor;
pub use actor::{RuntimeActor, UiDecision};

use serde_json::Value;
use std::time::Instant;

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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RuntimeActorShutdownState {
    #[default]
    Running,
    Requested,
    Complete,
    #[cfg(test)]
    Failed(String),
    #[cfg(test)]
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
            Self::Requested => false,
            #[cfg(test)]
            Self::Failed(_) => false,
            Self::Complete => true,
            #[cfg(test)]
            Self::AllowClose => true,
        }
    }

    #[cfg(test)]
    pub fn stay_open(&mut self) {
        if matches!(self, Self::Failed(_)) {
            *self = Self::Running;
        }
    }

    #[cfg(test)]
    pub fn close_anyway(&mut self) {
        if matches!(self, Self::Failed(_)) {
            *self = Self::AllowClose;
        }
    }
}

#[derive(Default)]
pub struct Workspace {
    pub messages: Vec<Value>,
    pub cursor: i64,
    pub error: Option<String>,
    pub actor: Option<RuntimeActor>,
    pub actor_generation: u64,
    pub actor_shutdown_state: RuntimeActorShutdownState,
    pub actor_retry_at: Option<Instant>,
    pub pending_actor_decision: Option<(u64, UiDecision)>,
    pub pending_completion: Option<(contract::Request, Result<Value, String>)>,
    pub pending_completion_queue:
        std::collections::VecDeque<(contract::Request, Result<Value, String>)>,
    #[cfg(test)]
    pub pending_input: Option<(contract::Request, u64)>,
    #[cfg(test)]
    pub pending_snapshot: Option<(contract::Request, Instant)>,
}

impl Workspace {
    pub fn acknowledge_completion(&mut self, request_id: &str) {
        if self
            .pending_completion
            .as_ref()
            .is_some_and(|(request, _)| request.request_id == request_id)
        {
            self.pending_completion = self.pending_completion_queue.pop_front();
        }
    }

    #[cfg(test)]
    pub fn blocks_agent_queue(&self) -> bool {
        self.pending_input.is_some() || self.pending_snapshot.is_some()
    }

    #[cfg(not(test))]
    pub fn blocks_agent_queue(&self) -> bool {
        false
    }
}

#[cfg(test)]
#[path = "../../../src/agent_runtime/tests.rs"]
mod tests;
