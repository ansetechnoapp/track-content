//! Durable local mailbox. This is communication state, never a project authority.
use super::contract::{PROTOCOL, Request, SESSION_TTL_MS};
use crate::storage::Database;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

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
        database
            .connection
            // GUI heartbeats and the short-lived CLI share this WAL database.
            // Give a concurrent commit time to finish instead of returning a
            // transient "database is locked" during a browser transition.
            .busy_timeout(std::time::Duration::from_secs(2))
            .map_err(|e| e.to_string())?;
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
             CREATE INDEX IF NOT EXISTS desktop_agent_event_session ON desktop_agent_events(session_id,event_id);"
        ).map_err(|e| format!("Journal agents Desktop indisponible : {e}"))?;
        Ok(Self { database })
    }

    pub fn register(&self, id: &str) -> Result<(), String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(|error| {
                format!("Impossible de préparer l’ouverture de la session Agent {id} : {error}")
            })?;
        tx.execute(
            "INSERT INTO desktop_agent_sessions VALUES(?1,?2,?3,?3,1,'{}')",
            params![id, std::process::id(), now],
        )
        .map_err(|error| format!("Impossible d’enregistrer la session Agent {id} : {error}"))?;
        Self::insert_event(
            &tx,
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
        self.database.connection.execute("UPDATE desktop_agent_sessions SET state_json=?2,updated_at_ms=?3 WHERE session_id=?1 AND active=1", params![id,state.to_string(),now_ms()]).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn close(&self, id: &str) -> Result<(), String> {
        let tx = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(|error| {
                format!("Impossible de préparer la fermeture de la session Agent {id} : {error}")
            })?;
        tx.execute(
            "UPDATE desktop_agent_sessions SET active=0 WHERE session_id=?1",
            [id],
        )
        .map_err(|error| format!("Impossible de désactiver la session Agent {id} : {error}"))?;
        Self::insert_event(&tx, id, "session.closed", &json!({})).map_err(|error| {
            format!("Impossible d’enregistrer l’événement session.closed pour la session Agent {id} : {error}")
        })?;
        tx.commit().map_err(|error| {
            format!("Impossible de valider la fermeture de la session Agent {id} : {error}")
        })?;
        Ok(())
    }

    pub fn status(&self) -> Result<Value, String> {
        let mut query=self.database.connection.prepare("SELECT session_id,process_id,started_at_ms,updated_at_ms,state_json FROM desktop_agent_sessions WHERE active=1 AND updated_at_ms>=?1 ORDER BY started_at_ms").map_err(|e|e.to_string())?;
        let rows = query
            .query_map([now_ms() - SESSION_TTL_MS], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, u32>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut sessions = Vec::new();
        for row in rows {
            let (id, pid, started, updated, state) = row.map_err(|e| e.to_string())?;
            let state: Value = serde_json::from_str(&state)
                .map_err(|e| format!("État de session illisible : {e}"))?;
            sessions.push(json!({"session_id":id,"process_id":pid,"started_at_ms":started,"updated_at_ms":updated,"state":state}));
        }
        Ok(
            json!({"schema_version":1,"protocol":PROTOCOL,"running":!sessions.is_empty(),"sessions":sessions}),
        )
    }

    pub fn is_live(&self, id: &str) -> Result<bool, String> {
        self.database.connection.query_row("SELECT EXISTS(SELECT 1 FROM desktop_agent_sessions WHERE session_id=?1 AND active=1 AND updated_at_ms>=?2)",params![id,now_ms()-SESSION_TTL_MS],|r|r.get(0)).map_err(|e|e.to_string())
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
            let live:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM desktop_agent_sessions WHERE session_id=?1 AND active=1 AND updated_at_ms>=?2)",params![request.session_id,now_ms()-SESSION_TTL_MS],|r|r.get(0)).map_err(|e|e.to_string())?;
            if !live {
                return Err(
                    "Fenêtre Desktop absente ou session expirée; redécouvrir desktop status."
                        .into(),
                );
            }
            let now = now_ms();
            let pending:i64=tx.query_row("SELECT COUNT(*) FROM desktop_agent_commands WHERE session_id=?1 AND status IN ('queued','running')",[&request.session_id],|r|r.get(0)).map_err(|e|e.to_string())?;
            if pending >= 128 {
                return Err("File Desktop pleine; attendre les résultats avant de soumettre d’autres commandes.".into());
            }
            tx.execute("INSERT INTO desktop_agent_commands(request_id,session_id,request_json,status,requested_at_ms,expires_at_ms) VALUES(?1,?2,?3,'queued',?4,?5)",params![request.request_id,request.session_id,text,now,now+request.timeout_ms]).map_err(|e|e.to_string())?;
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
        let row:Option<(String,String,i64)>=tx.query_row("SELECT request_id,request_json,expires_at_ms FROM desktop_agent_commands WHERE session_id=?1 AND status='queued' ORDER BY requested_at_ms,rowid LIMIT 1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|e|e.to_string())?;
        let Some((request_id, text, expires)) = row else {
            return Ok(None);
        };
        let request: Request = serde_json::from_str(&text)
            .map_err(|e| format!("Commande persistée illisible : {e}"))?;
        tx.execute("UPDATE desktop_agent_commands SET status='running',started_at_ms=?2 WHERE request_id=?1",params![request_id,now_ms()]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(Some((request, expires)))
    }

    pub fn complete(
        &mut self,
        request: &Request,
        result: Result<Value, String>,
    ) -> Result<(), String> {
        let (status, result) = match result {
            Ok(value) => ("completed", json!({"ok":true,"value":value})),
            Err(message) => ("failed", json!({"ok":false,"error":message})),
        };
        let tx = self
            .database
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let changed=tx.execute("UPDATE desktop_agent_commands SET status=?2,result_json=?3,completed_at_ms=?4 WHERE request_id=?1 AND status='running'",params![request.request_id,status,result.to_string(),now_ms()]).map_err(|e|e.to_string())?;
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
        tx.execute("INSERT INTO desktop_agent_events(session_id,kind,payload_json,created_at_ms) VALUES(?1,'command.completed',?2,?3)",params![request.session_id,json!({"request_id":request.request_id,"agent_id":request.agent_id,"status":status,"result":result}).to_string(),now_ms()]).map_err(|e|e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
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
            return Err("Seule une commande encore en file peut être annulée; une action commencée garde son résultat.".into());
        }
        if status == "queued" {
            let result = json!({"ok":false,"error":"Commande annulée avant traitement; aucune action effectuée."});
            tx.execute("UPDATE desktop_agent_commands SET status='cancelled',result_json=?2,completed_at_ms=?3 WHERE request_id=?1",params![id,result.to_string(),now_ms()]).map_err(|e|e.to_string())?;
            tx.execute("INSERT INTO desktop_agent_events(session_id,kind,payload_json,created_at_ms) VALUES(?1,'command.completed',?2,?3)",params![session,json!({"request_id":id,"status":"cancelled","result":result}).to_string(),now_ms()]).map_err(|e|e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.result(id)
    }

    pub fn result(&self, id: &str) -> Result<Value, String> {
        #[allow(clippy::type_complexity)]
        let row:Option<(String,String,i64,i64,Option<i64>,Option<i64>,Option<String>)>=self.database.connection.query_row("SELECT session_id,status,requested_at_ms,expires_at_ms,started_at_ms,completed_at_ms,result_json FROM desktop_agent_commands WHERE request_id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).optional().map_err(|e|e.to_string())?;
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
        Ok(
            json!({"schema_version":1,"request_id":id,"session_id":session,"status":status,"result_state":result_state,"effect_verification_required":effect_verification_required,"requested_at_ms":requested,"expires_at_ms":expires,"started_at_ms":started,"completed_at_ms":completed,"session_live":session_live,"result":result}),
        )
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
        Ok(connection.last_insert_rowid())
    }

    pub fn events(&self, id: &str, after: i64) -> Result<Value, String> {
        let mut q=self.database.connection.prepare("SELECT event_id,kind,payload_json,created_at_ms FROM desktop_agent_events WHERE session_id=?1 AND event_id>?2 ORDER BY event_id LIMIT 101").map_err(|e|e.to_string())?;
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
        Ok(
            json!({"schema_version":1,"session_id":id,"events":events,"next_event_id":cursor,"has_more":more,"session_live":self.is_live(id)?}),
        )
    }

    pub fn recent_messages(&self) -> Result<Vec<Value>, String> {
        let mut q=self.database.connection.prepare("SELECT event_id,kind,payload_json,created_at_ms FROM desktop_agent_events WHERE kind IN ('user.message','agent.message') ORDER BY event_id DESC LIMIT 100").map_err(|e|e.to_string())?;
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
}
