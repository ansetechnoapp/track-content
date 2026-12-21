//! Owns the Desktop agent session and keeps its SQLite work off the UI thread.

use super::{Session, contract::Request};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const COMMAND_CAPACITY: usize = 16;
const REPLY_CAPACITY: usize = 16;
const COMMANDS_PER_POLL: usize = 8;
const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub enum UiDecision {
    Completed {
        request_id: String,
        outcome: Result<Value, String>,
        event: Option<(String, Value)>,
    },
    Deferred {
        request_id: String,
        blocks_queue: bool,
    },
}

#[allow(clippy::large_enum_variant)]
pub enum RuntimeActorCommand {
    Poll {
        state: Value,
        blocked: bool,
        pending_completion: Option<(Request, Result<Value, String>)>,
    },
    Decision(UiDecision),
    Shutdown,
}

#[allow(clippy::large_enum_variant)]
pub enum RuntimeActorReply {
    Ready {
        generation: u64,
        messages: Vec<Value>,
        warning: Option<String>,
    },
    Request {
        generation: u64,
        request: Request,
        expires_at_ms: i64,
    },
    Updated {
        generation: u64,
        cursor: i64,
        messages: Option<Vec<Value>>,
    },
    CompletionPersisted {
        generation: u64,
        request_id: String,
    },
    CompletionRetrying {
        generation: u64,
        request_id: String,
        error: String,
    },
    Error {
        generation: u64,
        error: String,
    },
    StartupFailed {
        generation: u64,
        error: String,
    },
    Stopped {
        generation: u64,
        close_result: Result<(), String>,
    },
}

pub struct RuntimeActor {
    commands: SyncSender<RuntimeActorCommand>,
    replies: Receiver<RuntimeActorReply>,
    _thread: JoinHandle<()>,
}

impl RuntimeActor {
    pub fn spawn(generation: u64) -> Result<Self, String> {
        Self::spawn_with(generation, Session::open)
    }

    fn spawn_with(
        generation: u64,
        open_session: impl FnOnce() -> Result<Session, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_CAPACITY);
        let (reply_tx, reply_rx) = mpsc::sync_channel(REPLY_CAPACITY);
        let worker_reply_tx = reply_tx;
        let worker = thread::Builder::new()
            .name(format!("agent-runtime-{generation}"))
            .spawn(move || run_actor(generation, command_rx, worker_reply_tx, open_session))
            .map_err(|error| {
                format!("Impossible de démarrer le worker du runtime Agent : {error}")
            })?;
        Ok(Self {
            commands: command_tx,
            replies: reply_rx,
            _thread: worker,
        })
    }

    pub fn poll(
        &self,
        state: Value,
        blocked: bool,
        pending_completion: Option<(Request, Result<Value, String>)>,
    ) -> Result<(), &'static str> {
        self.commands
            .try_send(RuntimeActorCommand::Poll {
                state,
                blocked,
                pending_completion,
            })
            .map_err(|_| "actor_poll_channel_unavailable")
    }

    pub fn decide(&self, decision: UiDecision) -> Result<(), UiDecision> {
        self.commands
            .try_send(RuntimeActorCommand::Decision(decision))
            .map_err(|error| match error {
                TrySendError::Full(RuntimeActorCommand::Decision(decision))
                | TrySendError::Disconnected(RuntimeActorCommand::Decision(decision)) => decision,
                TrySendError::Full(_) | TrySendError::Disconnected(_) => unreachable!(),
            })
    }

    pub fn try_recv(&self) -> Result<RuntimeActorReply, mpsc::TryRecvError> {
        self.replies.try_recv()
    }

    #[allow(clippy::result_large_err)]
    pub fn try_shutdown(&self) -> Result<(), TrySendError<RuntimeActorCommand>> {
        self.commands.try_send(RuntimeActorCommand::Shutdown)
    }
}

impl Drop for RuntimeActor {
    fn drop(&mut self) {
        let _ = self.commands.try_send(RuntimeActorCommand::Shutdown);
        // Dropping the handle detaches it. Session::drop and its SQLite close
        // therefore run on the actor thread instead of blocking the UI.
    }
}

struct PendingCompletion {
    request: Request,
    outcome: Result<Value, String>,
    event: Option<(String, Value)>,
    event_recorded: bool,
    clears_active: bool,
    unblocks_deferred: bool,
}

struct ActorState {
    generation: u64,
    session: Session,
    reply_tx: SyncSender<RuntimeActorReply>,
    last_state: Value,
    cursor: i64,
    blocked: bool,
    blocked_request_id: Option<String>,
    batch_remaining: usize,
    active_request_id: Option<String>,
    active_request: Option<Request>,
    pending_completion: Option<PendingCompletion>,
    last_persisted_completion_id: Option<String>,
}

fn run_actor(
    generation: u64,
    command_rx: Receiver<RuntimeActorCommand>,
    reply_tx: SyncSender<RuntimeActorReply>,
    open_session: impl FnOnce() -> Result<Session, String>,
) {
    let session = match open_session() {
        Ok(session) => session,
        Err(error) => {
            let _ = reply_tx.send(RuntimeActorReply::StartupFailed { generation, error });
            return;
        }
    };
    let (messages, warning) = match session.store.recent_messages() {
        Ok(messages) => (messages, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    if reply_tx
        .send(RuntimeActorReply::Ready {
            generation,
            messages,
            warning,
        })
        .is_err()
    {
        return;
    }

    let mut state = ActorState {
        generation,
        session,
        reply_tx,
        last_state: Value::Null,
        cursor: 0,
        blocked: false,
        blocked_request_id: None,
        batch_remaining: 0,
        active_request_id: None,
        active_request: None,
        pending_completion: None,
        last_persisted_completion_id: None,
    };

    loop {
        let command = match command_rx.recv_timeout(HEARTBEAT_INTERVAL) {
            Ok(command) => command,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Err(error) = state.heartbeat() {
                    state.send_error(error);
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match command {
            RuntimeActorCommand::Shutdown => {
                let close_result = state.session.close();
                let _ = state.send(RuntimeActorReply::Stopped {
                    generation,
                    close_result,
                });
                break;
            }
            RuntimeActorCommand::Poll {
                state: snapshot,
                blocked,
                pending_completion,
            } => {
                state.blocked = blocked || state.blocked_request_id.is_some();
                state.cursor = state.cursor.max(0);
                if let Some((request, outcome)) = pending_completion {
                    state.accept_completion(request, outcome, None);
                }
                if let Err(error) = state.publish_snapshot(&snapshot) {
                    state.send_error(error);
                    continue;
                }
                if let Err(error) = state.read_events() {
                    state.send_error(error);
                    continue;
                }
                if !state.persist_pending_completion() {
                    continue;
                }
                if state.active_request_id.is_none() && state.batch_remaining == 0 && !state.blocked
                {
                    state.batch_remaining = COMMANDS_PER_POLL;
                }
                state.take_next();
            }
            RuntimeActorCommand::Decision(decision) => state.handle_decision(decision),
        }
    }
    // The owned Session is dropped here, on this worker thread.
}

impl ActorState {
    fn send(&self, reply: RuntimeActorReply) -> bool {
        self.reply_tx.send(reply).is_ok()
    }

    fn send_error(&self, error: String) {
        let _ = self.send(RuntimeActorReply::Error {
            generation: self.generation,
            error,
        });
    }

    fn publish_snapshot(&mut self, snapshot: &Value) -> Result<(), String> {
        if snapshot != &self.last_state {
            self.session
                .store
                .event(&self.session.id, "state.changed", snapshot)?;
            self.last_state = snapshot.clone();
        }
        self.heartbeat()
    }

    fn heartbeat(&mut self) -> Result<(), String> {
        self.session
            .store
            .heartbeat(&self.session.id, &self.last_state)?;
        Ok(())
    }

    fn read_events(&mut self) -> Result<(), String> {
        for _ in 0..4 {
            let page = self.session.store.events(&self.session.id, self.cursor)?;
            let messages_changed = page["events"].as_array().is_some_and(|events| {
                events.iter().any(|event| {
                    matches!(
                        event["kind"].as_str(),
                        Some("user.message" | "agent.message")
                    )
                })
            });
            let messages = if messages_changed {
                Some(self.session.store.recent_messages()?)
            } else {
                None
            };
            let next_cursor = page["next_event_id"]
                .as_i64()
                .unwrap_or(self.cursor)
                .max(self.cursor);
            let has_more = page["has_more"].as_bool().unwrap_or(false);
            self.cursor = next_cursor;
            if !self.send(RuntimeActorReply::Updated {
                generation: self.generation,
                cursor: next_cursor,
                messages,
            }) {
                return Err("L’interface du runtime Agent n’est plus disponible.".into());
            }
            if !has_more {
                break;
            }
        }
        Ok(())
    }

    fn accept_completion(
        &mut self,
        request: Request,
        outcome: Result<Value, String>,
        event: Option<(String, Value)>,
    ) {
        if self.last_persisted_completion_id.as_deref() == Some(&request.request_id) {
            let _ = self.send(RuntimeActorReply::CompletionPersisted {
                generation: self.generation,
                request_id: request.request_id,
            });
            return;
        }
        if self
            .pending_completion
            .as_ref()
            .is_some_and(|pending| pending.request.request_id == request.request_id)
        {
            return;
        }
        if self.pending_completion.is_some() {
            // The UI keeps the front completion until an explicit persisted
            // reply. Ignore a duplicate/newer poll payload without replacing
            // the completion already being retried.
            return;
        }
        let unblocks_deferred = self.blocked_request_id.as_deref() == Some(&request.request_id);
        self.pending_completion = Some(PendingCompletion {
            clears_active: self.active_request_id.as_deref() == Some(&request.request_id),
            unblocks_deferred,
            request,
            outcome,
            event,
            event_recorded: false,
        });
    }

    fn persist_pending_completion(&mut self) -> bool {
        let Some(pending) = self.pending_completion.as_mut() else {
            return true;
        };
        if !pending.event_recorded {
            if let Some((kind, payload)) = &pending.event
                && let Err(error) = self.session.store.event(&self.session.id, kind, payload) {
                let request_id = pending.request.request_id.clone();
                let _ = self.send(RuntimeActorReply::CompletionRetrying {
                    generation: self.generation,
                    request_id,
                    error,
                });
                return false;
            }
            pending.event_recorded = true;
        }
        let action_name = serde_json::to_value(&pending.request.command)
            .ok()
            .and_then(|value| {
                value
                    .get("action")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "unknown".to_owned());
        let command_id = format!("live.{action_name}");
        let domain = crate::agent_registry::find_by_id(&command_id)
            .map(|descriptor| crate::agent_registry::enum_label(&descriptor.domain))
            .unwrap_or_else(|| "window".to_owned());
        if let Err(error) = self
            .session
            .store
            .complete(&pending.request, pending.outcome.clone(), &domain)
        {
            let request_id = pending.request.request_id.clone();
            let _ = self.send(RuntimeActorReply::CompletionRetrying {
                generation: self.generation,
                request_id,
                error,
            });
            return false;
        }
        let request_id = pending.request.request_id.clone();
        let clears_active = pending.clears_active;
        let unblocks_deferred = pending.unblocks_deferred;
        self.pending_completion = None;
        if clears_active {
            self.active_request_id = None;
            self.active_request = None;
        }
        if unblocks_deferred && self.blocked_request_id.as_deref() == Some(request_id.as_str()) {
            self.blocked_request_id = None;
            self.blocked = false;
        }
        self.last_persisted_completion_id = Some(request_id.clone());
        let _ = self.send(RuntimeActorReply::CompletionPersisted {
            generation: self.generation,
            request_id,
        });
        true
    }

    fn handle_decision(&mut self, decision: UiDecision) {
        match decision {
            UiDecision::Completed {
                request_id,
                outcome,
                event,
            } => {
                if self.active_request_id.as_deref() != Some(&request_id) {
                    return;
                }
                self.accept_completion_by_id(&request_id, outcome, event);
                if self.persist_pending_completion() && !self.blocked {
                    self.take_next();
                } else {
                    self.batch_remaining = 0;
                }
            }
            UiDecision::Deferred {
                request_id,
                blocks_queue,
            } => {
                if self.active_request_id.as_deref() != Some(&request_id) {
                    return;
                }
                self.active_request_id = None;
                self.active_request = None;
                if blocks_queue {
                    self.blocked_request_id = Some(request_id);
                }
                self.blocked = blocks_queue;
                if self.blocked {
                    self.batch_remaining = 0;
                } else {
                    self.take_next();
                }
            }
        }
    }

    fn accept_completion_by_id(
        &mut self,
        request_id: &str,
        outcome: Result<Value, String>,
        event: Option<(String, Value)>,
    ) {
        // The actor has only one active UI request, so this lookup is bounded
        // and avoids trusting a stale response to choose another request.
        let Some(request) = self
            .active_request_id
            .as_ref()
            .filter(|active_id| active_id.as_str() == request_id)
            .and_then(|_| self.active_request.take())
        else {
            return;
        };
        self.accept_completion(request, outcome, event);
    }

    fn take_next(&mut self) {
        if self.active_request_id.is_some()
            || self.pending_completion.is_some()
            || self.blocked
            || self.batch_remaining == 0
        {
            return;
        }
        let next = self.session.store.take_next(&self.session.id);
        match next {
            Ok(Some((request, expires_at_ms))) => {
                self.batch_remaining = self.batch_remaining.saturating_sub(1);
                self.active_request_id = Some(request.request_id.clone());
                self.active_request = Some(request.clone());
                if !self.send(RuntimeActorReply::Request {
                    generation: self.generation,
                    request,
                    expires_at_ms,
                }) {
                    self.active_request_id = None;
                    self.active_request = None;
                    self.batch_remaining = 0;
                }
            }
            Ok(None) => self.batch_remaining = 0,
            Err(error) => {
                self.batch_remaining = 0;
                self.send_error(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_runtime::{contract::Command, store::Store};
    use crate::storage::Database;
    use rusqlite::Connection;
    use serde_json::json;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Instant;

    fn session_with_requests(count: usize) -> Session {
        let mut store = Store::from_database(Database {
            connection: Connection::open_in_memory().unwrap(),
        })
        .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        store.register(&id).unwrap();
        for index in 0..count {
            let request = Request {
                schema_version: 1,
                request_id: format!("request-{index:02}"),
                session_id: id.clone(),
                agent_id: "actor-test".into(),
                expected_project_id: None,
                timeout_ms: 15_000,
                command: Command::Navigate {
                    destination: "home".into(),
                },
            };
            store.enqueue(&request).unwrap();
        }
        Session {
            id,
            store,
            close_result: None,
        }
    }

    fn session_at_path(path: &std::path::Path) -> Session {
        let store = Store::from_database(Database {
            connection: Connection::open(path).unwrap(),
        })
        .unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        store.register(&id).unwrap();
        Session {
            id,
            store,
            close_result: None,
        }
    }

    fn wait_for_session_close(connection: &Connection, session_id: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let active: i64 = connection
                .query_row(
                    "SELECT active FROM desktop_agent_sessions WHERE session_id=?1",
                    [session_id],
                    |row| row.get(0),
                )
                .unwrap();
            if active == 0 {
                return;
            }
            assert!(Instant::now() < deadline, "actor did not close its session");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn remove_database_when_unlocked(path: &std::path::Path) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match std::fs::remove_file(path) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("could not remove test database {}: {error}", path.display()),
            }
        }
    }

    fn next_request(actor: &RuntimeActor) -> Request {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let reply = match actor.try_recv() {
                Ok(reply) => reply,
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            };
            match reply {
                RuntimeActorReply::Request { request, .. } => return request,
                RuntimeActorReply::Ready { .. }
                | RuntimeActorReply::Updated { .. }
                | RuntimeActorReply::CompletionPersisted { .. }
                | RuntimeActorReply::Stopped { .. } => {}
                RuntimeActorReply::Error { error, .. }
                | RuntimeActorReply::CompletionRetrying { error, .. }
                | RuntimeActorReply::StartupFailed { error, .. } => {
                    panic!("actor failed before returning a request: {error}");
                }
            }
        }
    }

    #[test]
    fn opening_the_session_does_not_block_the_caller() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let open_gate = Arc::clone(&gate);
        let release_gate = Arc::clone(&gate);
        let release_thread = thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            *release_gate.0.lock().unwrap() = true;
            release_gate.1.notify_one();
        });
        let started = Instant::now();
        let actor = RuntimeActor::spawn_with(1, move || {
            let mut released = open_gate.0.lock().unwrap();
            while !*released {
                released = open_gate.1.wait(released).unwrap();
            }
            Ok(session_with_requests(0))
        })
        .unwrap();
        assert!(started.elapsed() < Duration::from_millis(200));
        actor
            .poll(json!({"screen":"home"}), false, None)
            .expect("poll is queued without waiting for SQLite open");
        release_thread.join().unwrap();
    }

    #[test]
    fn refused_session_open_is_reported_from_the_worker() {
        let actor = RuntimeActor::spawn_with(2, || Err("injected open failure".into())).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match actor.try_recv() {
                Ok(RuntimeActorReply::StartupFailed { generation, error }) => {
                    assert_eq!(generation, 2);
                    assert_eq!(error, "injected open failure");
                    break;
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            }
        }
    }

    #[test]
    fn shutdown_reports_a_successful_session_close_after_persisting_it() {
        let path = std::env::temp_dir().join(format!(
            "track-content-agent-shutdown-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        let session = session_at_path(&path);
        let session_id = session.id.clone();
        let actor = RuntimeActor::spawn_with(12, move || Ok(session)).unwrap();
        let observer = Connection::open(&path).unwrap();

        actor.try_shutdown().expect("shutdown command is queued");
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match actor.try_recv() {
                Ok(RuntimeActorReply::Stopped {
                    generation,
                    close_result,
                }) => {
                    assert_eq!(generation, 12);
                    close_result.expect("session close succeeds");
                    break;
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("actor did not report shutdown: {error:?}"),
            }
        }

        let active: i64 = observer
            .query_row(
                "SELECT active FROM desktop_agent_sessions WHERE session_id=?1",
                [&session_id],
                |row| row.get(0),
            )
            .unwrap();
        let close_events: i64 = observer
            .query_row(
                "SELECT COUNT(*) FROM desktop_agent_events WHERE session_id=?1 AND kind='session.closed'",
                [&session_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(active, 0);
        assert_eq!(close_events, 1);
        drop(observer);
        drop(actor);
        remove_database_when_unlocked(&path);
    }

    #[test]
    fn shutdown_reports_sqlite_failure_and_rolls_back_the_partial_close() {
        let path = std::env::temp_dir().join(format!(
            "track-content-agent-shutdown-error-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        let session = session_at_path(&path);
        let session_id = session.id.clone();
        let observer = Connection::open(&path).unwrap();
        observer
            .execute_batch(
                "CREATE TRIGGER reject_session_close BEFORE INSERT ON desktop_agent_events
                 WHEN NEW.kind='session.closed'
                 BEGIN SELECT RAISE(ABORT, 'injected close-event failure'); END;",
            )
            .unwrap();
        let actor = RuntimeActor::spawn_with(13, move || Ok(session)).unwrap();

        actor.try_shutdown().expect("shutdown command is queued");
        let deadline = Instant::now() + Duration::from_secs(5);
        let close_error = loop {
            match actor.try_recv() {
                Ok(RuntimeActorReply::Stopped {
                    generation,
                    close_result: Err(error),
                }) => {
                    assert_eq!(generation, 13);
                    break error;
                }
                Ok(RuntimeActorReply::Stopped {
                    close_result: Ok(()),
                    ..
                }) => {
                    panic!("injected close failure was reported as success");
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(error) => panic!("actor did not report shutdown: {error:?}"),
            }
        };
        assert!(close_error.contains("session.closed"));
        assert!(close_error.contains("injected close-event failure"));

        let active: i64 = observer
            .query_row(
                "SELECT active FROM desktop_agent_sessions WHERE session_id=?1",
                [&session_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(active, 1, "close failure must roll back the active flag");
        drop(actor);
        drop(observer);
        remove_database_when_unlocked(&path);
    }

    #[test]
    fn a_full_command_queue_retries_shutdown_without_blocking_the_caller() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let open_gate = Arc::clone(&gate);
        let release_gate = Arc::clone(&gate);
        let actor = RuntimeActor::spawn_with(14, move || {
            let mut released = open_gate.0.lock().unwrap();
            while !*released {
                released = open_gate.1.wait(released).unwrap();
            }
            Ok(session_with_requests(0))
        })
        .unwrap();
        for _ in 0..COMMAND_CAPACITY {
            actor
                .poll(json!({"screen":"home"}), false, None)
                .expect("bounded command channel accepts its capacity");
        }
        let started = Instant::now();
        assert!(matches!(
            actor.try_shutdown(),
            Err(TrySendError::Full(RuntimeActorCommand::Shutdown))
        ));
        assert!(started.elapsed() < Duration::from_millis(100));

        *release_gate.0.lock().unwrap() = true;
        release_gate.1.notify_one();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut shutdown_queued = false;
        loop {
            if !shutdown_queued {
                shutdown_queued = actor.try_shutdown().is_ok();
            }
            match actor.try_recv() {
                Ok(RuntimeActorReply::Stopped {
                    generation,
                    close_result,
                }) => {
                    assert_eq!(generation, 14);
                    close_result.expect("retry eventually closes the session");
                    break;
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(error) => panic!("actor did not finish retried shutdown: {error:?}"),
            }
            assert!(Instant::now() < deadline, "shutdown did not make progress");
        }
        assert!(shutdown_queued);
    }

    #[test]
    fn heartbeat_continues_without_another_poll() {
        let path = std::env::temp_dir().join(format!(
            "track-content-agent-heartbeat-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        let session = session_at_path(&path);
        let session_id = session.id.clone();
        let actor = RuntimeActor::spawn_with(4, move || Ok(session)).unwrap();
        let observer = Connection::open(&path).unwrap();
        actor.poll(json!({"screen":"home"}), false, None).unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut got_ready = false;
        let mut got_update = false;
        while !(got_ready && got_update) && Instant::now() < deadline {
            match actor.try_recv() {
                Ok(RuntimeActorReply::Ready { .. }) => got_ready = true,
                Ok(RuntimeActorReply::Updated { .. }) => got_update = true,
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(5)),
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            }
        }
        assert!(
            got_ready && got_update,
            "actor did not process its initial poll"
        );
        let before: i64 = observer
            .query_row(
                "SELECT updated_at_ms FROM desktop_agent_sessions WHERE session_id=?1",
                [&session_id],
                |row| row.get(0),
            )
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut after = before;
        while after <= before && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(25));
            after = observer
                .query_row(
                    "SELECT updated_at_ms FROM desktop_agent_sessions WHERE session_id=?1",
                    [&session_id],
                    |row| row.get(0),
                )
                .unwrap();
        }
        assert!(
            after > before,
            "heartbeat must advance while the UI is idle"
        );

        drop(actor);
        wait_for_session_close(&observer, &session_id);
        drop(observer);
        remove_database_when_unlocked(&path);
    }

    #[test]
    fn event_pages_advance_monotonically_and_continue_on_the_next_poll() {
        let path = std::env::temp_dir().join(format!(
            "track-content-agent-events-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        let session = session_at_path(&path);
        let session_id = session.id.clone();
        for index in 0..450 {
            let (kind, payload) = if index == 350 {
                (
                    "agent.message",
                    json!({
                        "message_id":"page-message",
                        "agent_id":"actor-test",
                        "text":"message from a later event page",
                        "project_id":null,
                        "links":[]
                    }),
                )
            } else {
                ("test.event", json!({"index":index}))
            };
            session.store.event(&session_id, kind, &payload).unwrap();
        }
        let actor = RuntimeActor::spawn_with(5, move || Ok(session)).unwrap();
        let observer = Connection::open(&path).unwrap();
        actor.poll(json!({"screen":"home"}), false, None).unwrap();

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut cursors = Vec::new();
        let mut messages_refreshed = false;
        while cursors.len() < 4 && Instant::now() < deadline {
            match actor.try_recv() {
                Ok(RuntimeActorReply::Updated {
                    cursor, messages, ..
                }) => {
                    cursors.push(cursor);
                    messages_refreshed |= messages.is_some_and(|messages| {
                        messages.iter().any(|message| {
                            message["payload"]["message_id"] == "page-message"
                                || message["payload"]["text"] == "message from a later event page"
                        })
                    });
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(5)),
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            }
        }
        assert_eq!(
            cursors.len(),
            4,
            "one poll must drain no more than four pages"
        );
        assert!(cursors.windows(2).all(|pair| pair[1] >= pair[0]));
        assert!(
            messages_refreshed,
            "message events must refresh the message snapshot"
        );
        let final_event_id: i64 = observer
            .query_row(
                "SELECT MAX(event_id) FROM desktop_agent_events WHERE session_id=?1",
                [&session_id],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            cursors[3] < final_event_id,
            "the first poll is page bounded"
        );

        actor.poll(json!({"screen":"home"}), false, None).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut final_cursor = None;
        while final_cursor.is_none() && Instant::now() < deadline {
            match actor.try_recv() {
                Ok(RuntimeActorReply::Updated { cursor, .. }) => final_cursor = Some(cursor),
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(5)),
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            }
        }
        assert_eq!(final_cursor, Some(final_event_id));

        drop(actor);
        wait_for_session_close(&observer, &session_id);
        drop(observer);
        remove_database_when_unlocked(&path);
    }

    #[test]
    fn a_full_command_channel_refuses_without_blocking_the_caller() {
        let gate = Arc::new((Mutex::new((false, false)), Condvar::new()));
        let open_gate = Arc::clone(&gate);
        let release_gate = Arc::clone(&gate);
        let actor = RuntimeActor::spawn_with(3, move || {
            let mut state = open_gate.0.lock().unwrap();
            state.0 = true;
            open_gate.1.notify_one();
            while !state.1 {
                state = open_gate.1.wait(state).unwrap();
            }
            Ok(session_with_requests(0))
        })
        .unwrap();
        {
            let mut state = gate.0.lock().unwrap();
            while !state.0 {
                state = gate.1.wait(state).unwrap();
            }
        }

        for _ in 0..COMMAND_CAPACITY {
            actor.poll(json!({"screen":"home"}), false, None).unwrap();
        }
        assert!(actor.poll(json!({"screen":"home"}), false, None).is_err());
        *release_gate.0.lock().unwrap() = (true, true);
        release_gate.1.notify_one();
    }

    #[test]
    fn each_poll_handles_at_most_eight_requests_in_fifo_order() {
        let session = session_with_requests(10);
        let actor = RuntimeActor::spawn_with(7, move || Ok(session)).unwrap();
        actor.poll(json!({"screen":"home"}), false, None).unwrap();
        let mut seen = Vec::new();
        for _ in 0..COMMANDS_PER_POLL {
            let request = next_request(&actor);
            seen.push(request.request_id.clone());
            actor
                .decide(UiDecision::Completed {
                    request_id: request.request_id,
                    outcome: Ok(json!({"ok":true})),
                    event: None,
                })
                .unwrap();
        }
        assert_eq!(
            seen,
            (0..8)
                .map(|index| format!("request-{index:02}"))
                .collect::<Vec<_>>()
        );
        while let Ok(reply) = actor.try_recv() {
            assert!(
                !matches!(reply, RuntimeActorReply::Request { .. }),
                "the actor must stop after eight commands in one poll"
            );
        }

        actor.poll(json!({"screen":"home"}), false, None).unwrap();
        assert_eq!(next_request(&actor).request_id, "request-08");
    }

    #[test]
    fn deferred_blocking_request_resumes_only_after_its_completion() {
        let session = session_with_requests(2);
        let actor = RuntimeActor::spawn_with(9, move || Ok(session)).unwrap();
        actor.poll(json!({"screen":"home"}), false, None).unwrap();
        let first = next_request(&actor);
        actor
            .decide(UiDecision::Deferred {
                request_id: first.request_id.clone(),
                blocks_queue: true,
            })
            .unwrap();
        actor.poll(json!({"screen":"home"}), true, None).unwrap();
        while let Ok(reply) = actor.try_recv() {
            assert!(
                !matches!(reply, RuntimeActorReply::Request { .. }),
                "a deferred input must hold the FIFO"
            );
        }

        actor
            .poll(
                json!({"screen":"home"}),
                false,
                Some((first, Ok(json!({"delivered":true})))),
            )
            .unwrap();
        assert_eq!(next_request(&actor).request_id, "request-01");
    }

    #[test]
    fn deferred_blocking_request_does_not_unblock_for_an_earlier_completion() {
        let session = session_with_requests(3);
        let actor = RuntimeActor::spawn_with(11, move || Ok(session)).unwrap();
        actor.poll(json!({"screen":"home"}), false, None).unwrap();
        let earlier = next_request(&actor);
        actor
            .decide(UiDecision::Deferred {
                request_id: earlier.request_id.clone(),
                blocks_queue: false,
            })
            .unwrap();
        let blocked = next_request(&actor);
        actor
            .decide(UiDecision::Deferred {
                request_id: blocked.request_id.clone(),
                blocks_queue: true,
            })
            .unwrap();

        actor
            .poll(
                json!({"screen":"home"}),
                false,
                Some((earlier.clone(), Ok(json!({"earlier":true})))),
            )
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut earlier_completion_persisted = false;
        let mut poll_finished = false;
        while !(poll_finished && earlier_completion_persisted) && Instant::now() < deadline {
            let reply = match actor.try_recv() {
                Ok(reply) => reply,
                Err(mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(error) => panic!("actor reply channel failed: {error:?}"),
            };
            match reply {
                RuntimeActorReply::CompletionPersisted { request_id, .. }
                    if request_id == earlier.request_id =>
                {
                    earlier_completion_persisted = true;
                }
                RuntimeActorReply::Updated { .. } => poll_finished = true,
                RuntimeActorReply::Request { .. } => {
                    panic!("an earlier completion must not resume the blocked FIFO");
                }
                _ => {}
            }
        }
        assert!(
            poll_finished,
            "actor did not finish processing the earlier completion"
        );
        assert!(earlier_completion_persisted);

        actor
            .poll(
                json!({"screen":"home"}),
                false,
                Some((blocked, Ok(json!({"delivered":true})))),
            )
            .unwrap();
        assert_eq!(next_request(&actor).request_id, "request-02");
    }

    #[test]
    fn failed_completion_retries_without_recording_the_message_event_twice() {
        let mut session = session_with_requests(1);
        let request = session
            .store
            .take_next(&session.id)
            .unwrap()
            .expect("queued test request")
            .0;
        session
            .store
            .database
            .connection
            .execute_batch(
                "CREATE TEMP TRIGGER fail_command_completion
                 BEFORE INSERT ON desktop_agent_events
                 WHEN NEW.kind = 'command.completed'
                 BEGIN SELECT RAISE(ABORT, 'injected completion failure'); END;",
            )
            .unwrap();
        let (reply_tx, _reply_rx) = mpsc::sync_channel(REPLY_CAPACITY);
        let request_id = request.request_id.clone();
        let mut actor = ActorState {
            generation: 13,
            session,
            reply_tx,
            last_state: Value::Null,
            cursor: 0,
            blocked: false,
            blocked_request_id: None,
            batch_remaining: 0,
            active_request_id: Some(request_id.clone()),
            active_request: Some(request.clone()),
            pending_completion: None,
            last_persisted_completion_id: None,
        };

        actor.handle_decision(UiDecision::Completed {
            request_id: request_id.clone(),
            outcome: Ok(json!({"disposition":"applied"})),
            event: Some(("agent.message".into(), json!({"message_id":request_id}))),
        });
        assert!(actor.pending_completion.is_some());
        assert_eq!(
            actor.active_request_id.as_deref(),
            Some(request_id.as_str())
        );
        assert!(
            actor
                .pending_completion
                .as_ref()
                .is_some_and(|completion| completion.event_recorded)
        );

        actor
            .session
            .store
            .database
            .connection
            .execute_batch("DROP TRIGGER fail_command_completion")
            .unwrap();
        assert!(actor.persist_pending_completion());
        assert!(actor.pending_completion.is_none());
        assert!(actor.active_request_id.is_none());
        let message_events: i64 = actor
            .session
            .store
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM desktop_agent_events WHERE session_id=?1 AND kind='agent.message'",
                [&actor.session.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(message_events, 1);
    }
}
