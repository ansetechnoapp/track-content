//! Durable local mailbox. This is communication state, never a project authority.
use super::contract::{Request, SESSION_TTL_MS};
use crate::sqlite_pragmas::{ImmediateTxGuard, apply_busy_timeout};
use crate::storage::Database;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

const MAX_RETAINED_NON_MESSAGE_EVENTS: i64 = 2_000;
const MAX_RETAINED_MESSAGE_EVENTS: i64 = 500;
const EVENT_PRUNE_STRIDE: i64 = 100;
const ACTION_HISTORY_PRUNE_STRIDE: i64 = 100;

pub(super) fn prune_old_events(
    connection: &rusqlite::Connection,
    max_non_messages: i64,
    max_messages: i64,
) -> Result<(), String> {
    connection
        .execute(
            "DELETE FROM desktop_agent_events
             WHERE kind NOT IN ('user.message', 'agent.message')
               AND event_id <= COALESCE(
                   (SELECT event_id FROM desktop_agent_events
                    WHERE kind NOT IN ('user.message', 'agent.message')
                    ORDER BY event_id DESC LIMIT 1 OFFSET ?1),
                   -1
               )",
            [max_non_messages],
        )
        .map_err(|error| error.to_string())?;
    connection
        .execute(
            "DELETE FROM desktop_agent_events
             WHERE kind IN ('user.message', 'agent.message')
               AND event_id <= COALESCE(
                   (SELECT event_id FROM desktop_agent_events
                    WHERE kind IN ('user.message', 'agent.message')
                    ORDER BY event_id DESC LIMIT 1 OFFSET ?1),
                   -1
               )",
            [max_messages],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AgentActionLog {
    pub action_id: i64,
    pub session_id: Option<String>,
    pub agent_id: String,
    pub command_id: String,
    pub surface: String,
    pub domain: String,
    pub project_id: Option<String>,
    pub ok: bool,
    pub error_code: Option<String>,
    pub duration_ms: i64,
    pub created_at_ms: i64,
}

pub struct Store {
    pub(super) database: Database,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

impl Store {
    pub fn open() -> Result<Self, String> {
        Self::from_database(Database::open()?)
    }

    pub(super) fn from_database(database: Database) -> Result<Self, String> {
        apply_busy_timeout(&database.connection)?;
        database.connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop_agent_sessions(
             session_id TEXT PRIMARY KEY, process_id INTEGER NOT NULL, started_at_ms INTEGER NOT NULL,
             updated_at_ms INTEGER NOT NULL, active INTEGER NOT NULL, state_json TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS desktop_agent_commands(
             request_id TEXT PRIMARY KEY, session_id TEXT NOT NULL, request_json TEXT NOT NULL,
             status TEXT NOT NULL, requested_at_ms INTEGER NOT NULL, expires_at_ms INTEGER NOT NULL,
             started_at_ms INTEGER, completed_at_ms INTEGER, result_json TEXT);
             CREATE INDEX IF NOT EXISTS desktop_agent_pending ON desktop_agent_commands(session_id,status,requested_at_ms);
             CREATE TABLE IF NOT EXISTS desktop_agent_events(
             event_id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, kind TEXT NOT NULL,
             payload_json TEXT NOT NULL, created_at_ms INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS desktop_agent_event_session ON desktop_agent_events(session_id,event_id);
             CREATE TABLE IF NOT EXISTS agent_action_history(
             action_id INTEGER PRIMARY KEY AUTOINCREMENT,
             session_id TEXT,
             agent_id TEXT NOT NULL,
             command_id TEXT NOT NULL,
             surface TEXT NOT NULL,
             domain TEXT NOT NULL,
             project_id TEXT,
             ok INTEGER NOT NULL,
             error_code TEXT,
             duration_ms INTEGER NOT NULL DEFAULT 0,
             created_at_ms INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_agent_action_history_agent_ts
             ON agent_action_history(agent_id, action_id DESC);
             CREATE INDEX IF NOT EXISTS idx_agent_action_history_cmd
             ON agent_action_history(command_id, action_id DESC);"
        ).map_err(|e| format!("Journal agents Desktop indisponible : {e}"))?;
        Ok(Self { database })
    }

    pub fn register(&self, id: &str) -> Result<(), String> {
        let now = now_ms();
        let tx = ImmediateTxGuard::begin(&self.database.connection).map_err(|error| {
            format!("Impossible de préparer l’ouverture de la session Agent {id} : {error}")
        })?;
        self.database
            .connection
            .execute(
                "INSERT INTO desktop_agent_sessions VALUES(?1,?2,?3,?3,1,'{}')",
                params![id, std::process::id(), now],
            )
            .map_err(|error| format!("Impossible d’enregistrer la session Agent {id} : {error}"))?;
        Self::insert_event(
            &self.database.connection,
            id,
            "session.opened",
            &json!({"process_id":std::process::id()}),
        )
        .map_err(|error| {
            format!("Impossible d’enregistrer l’ouverture de la session Agent {id} : {error}")
        })?;
        tx.commit().map_err(|error| {
            format!("Impossible de valider l’ouverture de la session Agent {id} : {error}")
        })?;
        Ok(())
    }

    pub fn heartbeat(&self, id: &str, state: &Value) -> Result<(), String> {
        self.database
            .connection
            .execute(
                "UPDATE desktop_agent_sessions SET state_json=?2,updated_at_ms=?3 WHERE session_id=?1 AND active=1",
                params![id, state.to_string(), now_ms()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn close(&self, id: &str) -> Result<(), String> {
        let tx = ImmediateTxGuard::begin(&self.database.connection).map_err(|error| {
            format!("Impossible de préparer la fermeture de la session Agent {id} : {error}")
        })?;
        self.database
            .connection
            .execute(
                "UPDATE desktop_agent_sessions SET active=0 WHERE session_id=?1",
                [id],
            )
            .map_err(|error| format!("Impossible de désactiver la session Agent {id} : {error}"))?;
        Self::insert_event(&self.database.connection, id, "session.closed", &json!({})).map_err(
            |error| {
                format!(
                    "Impossible d’enregistrer l’événement session.closed pour la session Agent {id} : {error}"
                )
            },
        )?;
        tx.commit().map_err(|error| {
            format!("Impossible de valider la fermeture de la session Agent {id} : {error}")
        })?;
        Ok(())
    }

    pub fn status(&self) -> Result<Value, String> {
        tc_core::agent_runtime_status::status(&self.database)
    }

    pub fn is_live(&self, id: &str) -> Result<bool, String> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM desktop_agent_sessions WHERE session_id=?1 AND active=1 AND updated_at_ms>=?2)",
                params![id, now_ms() - SESSION_TTL_MS],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    pub fn enqueue(&mut self, request: &Request) -> Result<Value, String> {
        request.validate()?;
        let text = serde_json::to_string(request).map_err(|e| e.to_string())?;
        let tx = self
            .database
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT request_json FROM desktop_agent_commands WHERE request_id=?1",
                [&request.request_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(existing) = existing {
            if existing != text {
                return Err("request_id déjà utilisé avec une autre commande.".into());
            }
        } else {
            let live: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM desktop_agent_sessions WHERE session_id=?1 AND active=1 AND updated_at_ms>=?2)",
                    params![request.session_id, now_ms() - SESSION_TTL_MS],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if !live {
                return Err(
                    "Fenêtre Desktop absente ou session expirée; redécouvrir desktop status.".into(),
                );
            }
            let now = now_ms();
            let pending: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM desktop_agent_commands WHERE session_id=?1 AND status IN ('queued','running')",
                    [&request.session_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if pending >= 128 {
                return Err(
                    "File Desktop pleine; attendre les résultats avant de soumettre d’autres commandes."
                        .into(),
                );
            }
            tx.execute(
                "INSERT INTO desktop_agent_commands(request_id,session_id,request_json,status,requested_at_ms,expires_at_ms) VALUES(?1,?2,?3,'queued',?4,?5)",
                params![request.request_id, request.session_id, text, now, now + request.timeout_ms],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.result(&request.request_id)
    }

    pub fn take_next(&mut self, id: &str) -> Result<Option<(Request, i64)>, String> {
        let tx = self
            .database
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let row: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT request_id,request_json,expires_at_ms FROM desktop_agent_commands WHERE session_id=?1 AND status='queued' ORDER BY requested_at_ms,rowid LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((request_id, text, expires)) = row else {
            return Ok(None);
        };
        let request: Request = serde_json::from_str(&text)
            .map_err(|e| format!("Commande persistée illisible : {e}"))?;
        tx.execute(
            "UPDATE desktop_agent_commands SET status='running',started_at_ms=?2 WHERE request_id=?1",
            params![request_id, now_ms()],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Some((request, expires)))
    }

    pub fn complete(
        &mut self,
        request: &Request,
        result: Result<Value, String>,
        domain: &str,
    ) -> Result<(), String> {
        let ok_flag = result.is_ok();
        let error_code = result.as_ref().err().cloned();
        let (status, result) = match result {
            Ok(value) => ("completed", json!({"ok":true,"value":value})),
            Err(message) => ("failed", json!({"ok":false,"error":message})),
        };
        let tx = self
            .database
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed = tx
            .execute(
                "UPDATE desktop_agent_commands SET status=?2,result_json=?3,completed_at_ms=?4 WHERE request_id=?1 AND status='running'",
                params![request.request_id, status, result.to_string(), now_ms()],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            let existing: Option<(String, Option<String>)> = tx
                .query_row(
                    "SELECT status,result_json FROM desktop_agent_commands WHERE request_id=?1",
                    [&request.request_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if existing == Some((status.into(), Some(result.to_string()))) {
                return Ok(());
            }
            return Err("L’état du reçu ne permet pas cette finalisation.".into());
        }
        tx.execute(
            "INSERT INTO desktop_agent_events(session_id,kind,payload_json,created_at_ms) VALUES(?1,'command.completed',?2,?3)",
            params![
                request.session_id,
                json!({"request_id":request.request_id,"agent_id":request.agent_id,"status":status,"result":result}).to_string(),
                now_ms()
            ],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        let action_name = serde_json::to_value(&request.command)
            .ok()
            .and_then(|v| v.get("action").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| "unknown".to_owned());
        let command_id = format!("live.{action_name}");
        let project_id = request.expected_project_id.clone().or_else(|| {
            serde_json::to_value(&request.command)
                .ok()
                .and_then(|v| v.get("project_id").and_then(Value::as_str).map(str::to_owned))
        });
        let _ = self.record_agent_action(&AgentActionLog {
            action_id: 0,
            session_id: Some(request.session_id.clone()),
            agent_id: request.agent_id.clone(),
            command_id,
            surface: "live".to_owned(),
            domain: domain.to_owned(),
            project_id,
            ok: ok_flag,
            error_code,
            duration_ms: 0,
            created_at_ms: now_ms(),
        });
        Ok(())
    }

    pub fn cancel(&mut self, id: &str) -> Result<Value, String> {
        super::contract::validate_id(id, "request_id")?;
        let tx = self
            .database
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let row: Option<(String, String)> = tx
            .query_row(
                "SELECT session_id,status FROM desktop_agent_commands WHERE request_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((session, status)) = row else {
            return Err("Commande Desktop inconnue.".into());
        };
        if status != "queued" && status != "cancelled" {
            return Err(
                "Seule une commande encore en file peut être annulée; une action commencée garde son résultat."
                    .into(),
            );
        }
        if status == "queued" {
            let result = json!({"ok":false,"error":"Commande annulée avant traitement; aucune action effectuée."});
            tx.execute(
                "UPDATE desktop_agent_commands SET status='cancelled',result_json=?2,completed_at_ms=?3 WHERE request_id=?1",
                params![id, result.to_string(), now_ms()],
            )
            .map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO desktop_agent_events(session_id,kind,payload_json,created_at_ms) VALUES(?1,'command.completed',?2,?3)",
                params![
                    session,
                    json!({"request_id":id,"status":"cancelled","result":result}).to_string(),
                    now_ms()
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.result(id)
    }

    pub fn result(&self, id: &str) -> Result<Value, String> {
        #[allow(clippy::type_complexity)]
        let row: Option<(String, String, i64, i64, Option<i64>, Option<i64>, Option<String>)> = self
            .database
            .connection
            .query_row(
                "SELECT session_id,status,requested_at_ms,expires_at_ms,started_at_ms,completed_at_ms,result_json FROM desktop_agent_commands WHERE request_id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((session, status, requested, expires, started, completed, result)) = row else {
            return Err("Commande Desktop inconnue.".into());
        };
        let result = result
            .map(|r| serde_json::from_str::<Value>(&r))
            .transpose()
            .map_err(|e| e.to_string())?;
        let session_live = self.is_live(&session)?;
        let effect_verification_required =
            !session_live && matches!(status.as_str(), "queued" | "running");
        let result_state = if effect_verification_required {
            "effect_indeterminate"
        } else {
            status.as_str()
        };
        Ok(json!({
            "schema_version": 1,
            "request_id": id,
            "session_id": session,
            "status": status,
            "result_state": result_state,
            "effect_verification_required": effect_verification_required,
            "requested_at_ms": requested,
            "expires_at_ms": expires,
            "started_at_ms": started,
            "completed_at_ms": completed,
            "session_live": session_live,
            "result": result
        }))
    }

    pub fn event(&self, id: &str, kind: &str, payload: &Value) -> Result<i64, String> {
        Self::insert_event(&self.database.connection, id, kind, payload)
    }

    fn insert_event(
        connection: &rusqlite::Connection,
        id: &str,
        kind: &str,
        payload: &Value,
    ) -> Result<i64, String> {
        connection
            .execute(
                "INSERT INTO desktop_agent_events(session_id,kind,payload_json,created_at_ms) VALUES(?1,?2,?3,?4)",
                params![id, kind, payload.to_string(), now_ms()],
            )
            .map_err(|error| error.to_string())?;
        let row_id = connection.last_insert_rowid();
        if row_id > 0 && row_id % EVENT_PRUNE_STRIDE == 0 {
            let _ = prune_old_events(
                connection,
                MAX_RETAINED_NON_MESSAGE_EVENTS,
                MAX_RETAINED_MESSAGE_EVENTS,
            );
        }
        Ok(row_id)
    }

    pub fn events(&self, id: &str, after: i64) -> Result<Value, String> {
        let mut q = self
            .database
            .connection
            .prepare("SELECT event_id,kind,payload_json,created_at_ms FROM desktop_agent_events WHERE session_id=?1 AND event_id>?2 ORDER BY event_id LIMIT 101")
            .map_err(|e| e.to_string())?;
        let rows = q
            .query_map(params![id, after], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut events = Vec::new();
        for row in rows {
            let (event_id, kind, payload, created) = row.map_err(|e| e.to_string())?;
            let payload: Value =
                serde_json::from_str(&payload).map_err(|e| format!("Événement illisible : {e}"))?;
            events.push(
                json!({"event_id":event_id,"kind":kind,"payload":payload,"created_at_ms":created}),
            );
        }
        let more = events.len() > 100;
        events.truncate(100);
        let cursor = events
            .last()
            .and_then(|e| e["event_id"].as_i64())
            .unwrap_or(after);
        Ok(json!({
            "schema_version": 1,
            "session_id": id,
            "events": events,
            "next_event_id": cursor,
            "has_more": more,
            "session_live": self.is_live(id)?
        }))
    }

    pub fn recent_messages(&self) -> Result<Vec<Value>, String> {
        let mut q = self
            .database
            .connection
            .prepare("SELECT event_id,kind,payload_json,created_at_ms FROM desktop_agent_events WHERE kind IN ('user.message','agent.message') ORDER BY event_id DESC LIMIT 100")
            .map_err(|e| e.to_string())?;
        let rows = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut messages = Vec::new();
        for row in rows {
            let (id, kind, payload, created) = row.map_err(|e| e.to_string())?;
            let payload: Value = serde_json::from_str(&payload).map_err(|e| e.to_string())?;
            messages
                .push(json!({"event_id":id,"kind":kind,"payload":payload,"created_at_ms":created}));
        }
        messages.reverse();
        Ok(messages)
    }

    pub fn record_agent_action(&self, entry: &AgentActionLog) -> Result<i64, String> {
        let created_at_ms = if entry.created_at_ms > 0 {
            entry.created_at_ms
        } else {
            now_ms()
        };
        self.database
            .connection
            .execute(
                "INSERT INTO agent_action_history(
                    session_id, agent_id, command_id, surface, domain,
                    project_id, ok, error_code, duration_ms, created_at_ms
                ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    entry.session_id,
                    entry.agent_id,
                    entry.command_id,
                    entry.surface,
                    entry.domain,
                    entry.project_id,
                    if entry.ok { 1_i64 } else { 0_i64 },
                    entry.error_code,
                    entry.duration_ms.max(0),
                    created_at_ms,
                ],
            )
            .map_err(|e| e.to_string())?;
        let action_id = self.database.connection.last_insert_rowid();
        if action_id > 0 && action_id % ACTION_HISTORY_PRUNE_STRIDE == 0 {
            let _ = self.database.connection.execute(
                "DELETE FROM agent_action_history
                 WHERE action_id <= COALESCE(
                     (SELECT action_id FROM agent_action_history ORDER BY action_id DESC LIMIT 1 OFFSET 5000),
                     -1
                 )",
                [],
            );
        }
        Ok(action_id)
    }

    pub fn list_agent_actions(
        &self,
        agent_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<AgentActionLog>, String> {
        let clamped = limit.clamp(1, 200) as i64;
        let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<AgentActionLog> {
            Ok(AgentActionLog {
                action_id: r.get(0)?,
                session_id: r.get(1)?,
                agent_id: r.get(2)?,
                command_id: r.get(3)?,
                surface: r.get(4)?,
                domain: r.get(5)?,
                project_id: r.get(6)?,
                ok: r.get::<_, i64>(7)? != 0,
                error_code: r.get(8)?,
                duration_ms: r.get(9)?,
                created_at_ms: r.get(10)?,
            })
        };
        let mut out = Vec::new();
        if let Some(agent_id) = agent_id {
            let mut stmt = self
                .database
                .connection
                .prepare(
                    "SELECT action_id, session_id, agent_id, command_id, surface, domain,
                            project_id, ok, error_code, duration_ms, created_at_ms
                     FROM agent_action_history
                     WHERE agent_id = ?1
                     ORDER BY action_id DESC
                     LIMIT ?2",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![agent_id, clamped], map_row)
                .map_err(|e| e.to_string())?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = self
                .database
                .connection
                .prepare(
                    "SELECT action_id, session_id, agent_id, command_id, surface, domain,
                            project_id, ok, error_code, duration_ms, created_at_ms
                     FROM agent_action_history
                     ORDER BY action_id DESC
                     LIMIT ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![clamped], map_row)
                .map_err(|e| e.to_string())?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        }
        Ok(out)
    }

    #[cfg(test)]
    pub fn open_at_path(path: &std::path::Path) -> Result<Self, String> {
        Self::from_database(Database::open_at(path)?)
    }
}
