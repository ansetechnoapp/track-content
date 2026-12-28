//! Persistance SQLite WAL autonome du Chat local (`local_chat.db`).
//!
//! 0 octet ajouté dans `src/storage/mod.rs`. Chaque projet garde ses propres fils,
//! brouillons, puces `tc-entity` attachées, favoris de modèles et cache de sonde CLI.

use super::providers::ChatModelSpec;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS chat_threads (
    thread_id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    effort TEXT NOT NULL DEFAULT 'medium',
    mode TEXT NOT NULL DEFAULT 'conseil',
    provider_session_id TEXT,
    provider_session_provider TEXT,
    draft_text TEXT NOT NULL DEFAULT '',
    draft_entities_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'idle',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chat_threads_project
    ON chat_threads(project_id, updated_at_ms DESC);

CREATE TABLE IF NOT EXISTS chat_messages (
    message_id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    provider_id TEXT NOT NULL DEFAULT '',
    model_id TEXT NOT NULL DEFAULT '',
    effort TEXT NOT NULL DEFAULT 'medium',
    mode TEXT NOT NULL DEFAULT 'conseil',
    entities_json TEXT NOT NULL DEFAULT '[]',
    tools_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'complete',
    error_text TEXT,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chat_messages_thread
    ON chat_messages(thread_id, created_at_ms ASC);

CREATE TABLE IF NOT EXISTS chat_model_favorites (
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    pinned_at_ms INTEGER NOT NULL,
    PRIMARY KEY (provider_id, model_id)
);

CREATE TABLE IF NOT EXISTS chat_provider_cache (
    provider_id TEXT PRIMARY KEY,
    version TEXT,
    models_json TEXT NOT NULL DEFAULT '[]',
    updated_at_ms INTEGER NOT NULL
);
";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatThreadSummary {
    pub thread_id: String,
    pub project_id: String,
    pub title: String,
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub mode: String,
    pub provider_session_id: Option<String>,
    pub provider_session_provider: Option<String>,
    pub draft_text: String,
    pub draft_entities: Vec<Value>,
    pub status: String,
    pub message_count: usize,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageRecord {
    pub message_id: String,
    pub thread_id: String,
    pub role: String,
    pub content: String,
    pub provider_id: String,
    pub model_id: String,
    pub effort: String,
    pub mode: String,
    pub entities: Vec<Value>,
    pub tools: Vec<Value>,
    pub status: String,
    pub error_text: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatThreadDetail {
    pub thread: ChatThreadSummary,
    pub messages: Vec<ChatMessageRecord>,
}

pub struct LocalChatStore {
    conn: Connection,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn default_db_path() -> Result<PathBuf, String> {
    let root = crate::desktop_data::root()?;
    Ok(root.join("local_chat.db"))
}

impl LocalChatStore {
    pub fn open() -> Result<Self, String> {
        let path = default_db_path()?;
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création dossier local_chat.db impossible : {e}"))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Ouverture local_chat.db impossible : {e}"))?;
        conn.busy_timeout(Duration::from_secs(2))
            .map_err(|e| format!("busy_timeout local_chat.db impossible : {e}"))?;
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| format!("Initialisation schéma local_chat.db impossible : {e}"))?;
        Ok(Self { conn })
    }

    pub fn create_thread(
        &mut self,
        project_id: &str,
        title: Option<&str>,
        provider_id: &str,
        model_id: &str,
        effort: &str,
        mode: &str,
    ) -> Result<ChatThreadSummary, String> {
        let now = now_ms();
        let thread_id = format!("cht_{}", Uuid::new_v4().simple());
        let clean_title = title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Nouvelle discussion")
            .chars()
            .take(80)
            .collect::<String>();
        self.conn
            .execute(
                "INSERT INTO chat_threads
                 (thread_id, project_id, title, provider_id, model_id, effort, mode,
                  provider_session_id, provider_session_provider, draft_text, draft_entities_json,
                  status, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, NULL, '', '[]', 'idle', ?8, ?8)",
                params![
                    thread_id,
                    project_id.trim(),
                    clean_title,
                    provider_id,
                    model_id,
                    effort,
                    mode,
                    now
                ],
            )
            .map_err(|e| format!("Création fil chat impossible : {e}"))?;
        self.get_thread_summary(&thread_id)?
            .ok_or_else(|| "Fil chat créé introuvable.".to_owned())
    }

    pub fn list_threads(&self, project_id: Option<&str>) -> Result<Vec<ChatThreadSummary>, String> {
        let mut out = Vec::new();
        let (sql, bound): (&str, Option<&str>) = match project_id.map(str::trim).filter(|s| !s.is_empty()) {
            Some(pid) => (
                "SELECT t.thread_id, t.project_id, t.title, t.provider_id, t.model_id, t.effort, t.mode,
                        t.provider_session_id, t.provider_session_provider, t.draft_text, t.draft_entities_json,
                        t.status, t.created_at_ms, t.updated_at_ms,
                        (SELECT COUNT(*) FROM chat_messages m WHERE m.thread_id = t.thread_id)
                 FROM chat_threads t
                 WHERE t.project_id = ?1
                 ORDER BY t.updated_at_ms DESC
                 LIMIT 60",
                Some(pid),
            ),
            None => (
                "SELECT t.thread_id, t.project_id, t.title, t.provider_id, t.model_id, t.effort, t.mode,
                        t.provider_session_id, t.provider_session_provider, t.draft_text, t.draft_entities_json,
                        t.status, t.created_at_ms, t.updated_at_ms,
                        (SELECT COUNT(*) FROM chat_messages m WHERE m.thread_id = t.thread_id)
                 FROM chat_threads t
                 ORDER BY t.updated_at_ms DESC
                 LIMIT 60",
                None,
            ),
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| format!("Lecture fils chat impossible : {e}"))?;
        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<ChatThreadSummary> {
            let entities_raw: String = row.get(10)?;
            let draft_entities = serde_json::from_str(&entities_raw).unwrap_or_default();
            Ok(ChatThreadSummary {
                thread_id: row.get(0)?,
                project_id: row.get(1)?,
                title: row.get(2)?,
                provider_id: row.get(3)?,
                model_id: row.get(4)?,
                effort: row.get(5)?,
                mode: row.get(6)?,
                provider_session_id: row.get(7)?,
                provider_session_provider: row.get(8)?,
                draft_text: row.get(9)?,
                draft_entities,
                status: row.get(11)?,
                created_at_ms: row.get(12)?,
                updated_at_ms: row.get(13)?,
                message_count: row.get::<_, i64>(14)?.max(0) as usize,
            })
        };
        if let Some(pid) = bound {
            let rows = stmt
                .query_map(params![pid], map_row)
                .map_err(|e| format!("Requête fils chat impossible : {e}"))?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        } else {
            let rows = stmt
                .query_map([], map_row)
                .map_err(|e| format!("Requête fils chat impossible : {e}"))?;
            for row in rows {
                out.push(row.map_err(|e| e.to_string())?);
            }
        }
        Ok(out)
    }

    pub fn get_thread_summary(&self, thread_id: &str) -> Result<Option<ChatThreadSummary>, String> {
        self.conn
            .query_row(
                "SELECT t.thread_id, t.project_id, t.title, t.provider_id, t.model_id, t.effort, t.mode,
                        t.provider_session_id, t.provider_session_provider, t.draft_text, t.draft_entities_json,
                        t.status, t.created_at_ms, t.updated_at_ms,
                        (SELECT COUNT(*) FROM chat_messages m WHERE m.thread_id = t.thread_id)
                 FROM chat_threads t WHERE t.thread_id = ?1",
                params![thread_id],
                |row| {
                    let entities_raw: String = row.get(10)?;
                    let draft_entities = serde_json::from_str(&entities_raw).unwrap_or_default();
                    Ok(ChatThreadSummary {
                        thread_id: row.get(0)?,
                        project_id: row.get(1)?,
                        title: row.get(2)?,
                        provider_id: row.get(3)?,
                        model_id: row.get(4)?,
                        effort: row.get(5)?,
                        mode: row.get(6)?,
                        provider_session_id: row.get(7)?,
                        provider_session_provider: row.get(8)?,
                        draft_text: row.get(9)?,
                        draft_entities,
                        status: row.get(11)?,
                        created_at_ms: row.get(12)?,
                        updated_at_ms: row.get(13)?,
                        message_count: row.get::<_, i64>(14)?.max(0) as usize,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("Lecture fil chat impossible : {e}"))
    }

    pub fn get_thread_detail(&self, thread_id: &str) -> Result<Option<ChatThreadDetail>, String> {
        let Some(thread) = self.get_thread_summary(thread_id)? else {
            return Ok(None);
        };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT message_id, thread_id, role, content, provider_id, model_id, effort, mode,
                        entities_json, tools_json, status, error_text, created_at_ms
                 FROM chat_messages
                 WHERE thread_id = ?1
                 ORDER BY created_at_ms ASC, rowid ASC",
            )
            .map_err(|e| format!("Lecture messages chat impossible : {e}"))?;
        let rows = stmt
            .query_map(params![thread_id], |row| {
                let entities_raw: String = row.get(8)?;
                let tools_raw: String = row.get(9)?;
                Ok(ChatMessageRecord {
                    message_id: row.get(0)?,
                    thread_id: row.get(1)?,
                    role: row.get(2)?,
                    content: row.get(3)?,
                    provider_id: row.get(4)?,
                    model_id: row.get(5)?,
                    effort: row.get(6)?,
                    mode: row.get(7)?,
                    entities: serde_json::from_str(&entities_raw).unwrap_or_default(),
                    tools: serde_json::from_str(&tools_raw).unwrap_or_default(),
                    status: row.get(10)?,
                    error_text: row.get(11)?,
                    created_at_ms: row.get(12)?,
                })
            })
            .map_err(|e| format!("Requête messages chat impossible : {e}"))?;
        let mut messages = Vec::new();
        for row in rows {
            messages.push(row.map_err(|e| e.to_string())?);
        }
        Ok(Some(ChatThreadDetail { thread, messages }))
    }

    pub fn delete_thread(&mut self, thread_id: &str) -> Result<bool, String> {
        self.conn
            .execute("DELETE FROM chat_messages WHERE thread_id = ?1", params![thread_id])
            .map_err(|e| format!("Suppression messages chat impossible : {e}"))?;
        let affected = self
            .conn
            .execute("DELETE FROM chat_threads WHERE thread_id = ?1", params![thread_id])
            .map_err(|e| format!("Suppression fil chat impossible : {e}"))?;
        Ok(affected > 0)
    }

    pub fn save_draft(
        &mut self,
        thread_id: &str,
        draft_text: &str,
        draft_entities: &[Value],
    ) -> Result<(), String> {
        let raw_entities = serde_json::to_string(draft_entities).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "UPDATE chat_threads SET draft_text = ?1, draft_entities_json = ?2 WHERE thread_id = ?3",
                params![draft_text, raw_entities, thread_id],
            )
            .map_err(|e| format!("Sauvegarde brouillon chat impossible : {e}"))?;
        Ok(())
    }

    pub fn update_thread_selection(
        &mut self,
        thread_id: &str,
        provider_id: &str,
        model_id: &str,
        effort: &str,
        mode: &str,
        status: &str,
        title_if_default: Option<&str>,
    ) -> Result<(), String> {
        let now = now_ms();
        self.conn
            .execute(
                "UPDATE chat_threads
                 SET provider_id = ?1, model_id = ?2, effort = ?3, mode = ?4, status = ?5, updated_at_ms = ?6
                 WHERE thread_id = ?7",
                params![provider_id, model_id, effort, mode, status, now, thread_id],
            )
            .map_err(|e| format!("Mise à jour fil chat impossible : {e}"))?;
        if let Some(new_title) = title_if_default
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let short = new_title.chars().take(64).collect::<String>();
            let _ = self.conn.execute(
                "UPDATE chat_threads SET title = ?1 WHERE thread_id = ?2 AND title = 'Nouvelle discussion'",
                params![short, thread_id],
            );
        }
        Ok(())
    }

    pub fn update_thread_status_and_session(
        &mut self,
        thread_id: &str,
        status: &str,
        provider_session_id: Option<&str>,
        provider_session_provider: Option<&str>,
    ) -> Result<(), String> {
        let now = now_ms();
        if let (Some(sid), Some(prov)) = (provider_session_id, provider_session_provider) {
            self.conn
                .execute(
                    "UPDATE chat_threads
                     SET status = ?1, provider_session_id = ?2, provider_session_provider = ?3, updated_at_ms = ?4
                     WHERE thread_id = ?5",
                    params![status, sid, prov, now, thread_id],
                )
                .map_err(|e| format!("Mise à jour session fil chat impossible : {e}"))?;
        } else {
            self.conn
                .execute(
                    "UPDATE chat_threads SET status = ?1, updated_at_ms = ?2 WHERE thread_id = ?3",
                    params![status, now, thread_id],
                )
                .map_err(|e| format!("Mise à jour statut fil chat impossible : {e}"))?;
        }
        Ok(())
    }

    pub fn insert_message(
        &mut self,
        thread_id: &str,
        role: &str,
        content: &str,
        provider_id: &str,
        model_id: &str,
        effort: &str,
        mode: &str,
        entities: &[Value],
        status: &str,
    ) -> Result<ChatMessageRecord, String> {
        let message_id = format!("msg_{}", Uuid::new_v4().simple());
        let created_at_ms = now_ms();
        let entities_json = serde_json::to_string(entities).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "INSERT INTO chat_messages
                 (message_id, thread_id, role, content, provider_id, model_id, effort, mode,
                  entities_json, tools_json, status, error_text, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, '[]', ?10, NULL, ?11)",
                params![
                    message_id,
                    thread_id,
                    role,
                    content,
                    provider_id,
                    model_id,
                    effort,
                    mode,
                    entities_json,
                    status,
                    created_at_ms
                ],
            )
            .map_err(|e| format!("Insertion message chat impossible : {e}"))?;
        Ok(ChatMessageRecord {
            message_id,
            thread_id: thread_id.to_owned(),
            role: role.to_owned(),
            content: content.to_owned(),
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            effort: effort.to_owned(),
            mode: mode.to_owned(),
            entities: entities.to_vec(),
            tools: Vec::new(),
            status: status.to_owned(),
            error_text: None,
            created_at_ms,
        })
    }

    pub fn finalize_message(
        &mut self,
        message_id: &str,
        content: &str,
        tools: &[Value],
        status: &str,
        error_text: Option<&str>,
    ) -> Result<(), String> {
        let tools_json = serde_json::to_string(tools).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "UPDATE chat_messages
                 SET content = ?1, tools_json = ?2, status = ?3, error_text = ?4
                 WHERE message_id = ?5",
                params![content, tools_json, status, error_text, message_id],
            )
            .map_err(|e| format!("Finalisation message chat impossible : {e}"))?;
        Ok(())
    }

    pub fn list_favorites(&self) -> Result<Vec<(String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT provider_id, model_id FROM chat_model_favorites ORDER BY pinned_at_ms ASC")
            .map_err(|e| format!("Lecture favoris modèles impossible : {e}"))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn set_favorite(
        &mut self,
        provider_id: &str,
        model_id: &str,
        favorite: bool,
    ) -> Result<Vec<Value>, String> {
        if favorite {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO chat_model_favorites (provider_id, model_id, pinned_at_ms)
                     VALUES (?1, ?2, ?3)",
                    params![provider_id.trim(), model_id.trim(), now_ms()],
                )
                .map_err(|e| format!("Ajout favori modèle impossible : {e}"))?;
        } else {
            self.conn
                .execute(
                    "DELETE FROM chat_model_favorites WHERE provider_id = ?1 AND model_id = ?2",
                    params![provider_id.trim(), model_id.trim()],
                )
                .map_err(|e| format!("Retrait favori modèle impossible : {e}"))?;
        }
        Ok(self
            .list_favorites()?
            .into_iter()
            .map(|(p, m)| json!({ "providerId": p, "modelId": m }))
            .collect())
    }

    pub fn load_provider_cache(
        &self,
    ) -> Result<HashMap<String, (Option<String>, Vec<ChatModelSpec>)>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT provider_id, version, models_json FROM chat_provider_cache")
            .map_err(|e| format!("Lecture cache fournisseurs impossible : {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let pid: String = row.get(0)?;
                let ver: Option<String> = row.get(1)?;
                let raw: String = row.get(2)?;
                let models: Vec<ChatModelSpec> = serde_json::from_str(&raw).unwrap_or_default();
                Ok((pid, (ver, models)))
            })
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        for row in rows {
            let (k, v) = row.map_err(|e| e.to_string())?;
            map.insert(k, v);
        }
        Ok(map)
    }

    pub fn save_provider_cache(
        &mut self,
        provider_id: &str,
        version: Option<&str>,
        models: &[ChatModelSpec],
    ) -> Result<(), String> {
        let models_json = serde_json::to_string(models).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chat_provider_cache (provider_id, version, models_json, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                params![provider_id, version, models_json, now_ms()],
            )
            .map_err(|e| format!("Sauvegarde cache fournisseur impossible : {e}"))?;
        Ok(())
    }
}
