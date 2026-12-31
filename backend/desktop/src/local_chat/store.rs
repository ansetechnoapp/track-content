//! Persistance SQLite WAL autonome du Chat local (`local_chat.db`).
//!
//! 0 octet ajouté dans `src/storage/mod.rs`. Chaque projet garde ses propres fils,
//! brouillons, puces `tc-entity` attachées, favoris de modèles, cache de sonde CLI
//! (`binary_path`, `binary_mtime_ms`, `version`), contexte actif par fil (`chat_thread_usage`),
//! cache de quotas (`chat_provider_quota_cache` + `model_groups_json`), journal local
//! (`chat_usage_events`) et politique de relais (`chat_fallback_policy`).

use super::providers::{ALL_PROVIDER_IDS, ChatModelSpec};
use super::usage::{
    FallbackPolicy, ModelGroupQuotaSnapshot, QuotaWindowSnapshot, ThreadContextSnapshot, round1,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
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
    binary_path TEXT,
    binary_mtime_ms INTEGER,
    models_json TEXT NOT NULL DEFAULT '[]',
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_thread_usage (
    thread_id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    active_context_tokens INTEGER NOT NULL DEFAULT 0,
    context_window_max INTEGER NOT NULL DEFAULT 200000,
    cache_read_tokens INTEGER NOT NULL DEFAULT 0,
    session_total_tokens INTEGER NOT NULL DEFAULT 0,
    turns_counted INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_provider_quota_cache (
    provider_id TEXT NOT NULL,
    account_slot TEXT NOT NULL DEFAULT 'default',
    provenance TEXT NOT NULL DEFAULT 'unavailable',
    primary_json TEXT,
    secondary_json TEXT,
    model_groups_json TEXT,
    cooldown_until_ms INTEGER,
    note TEXT,
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (provider_id, account_slot)
);

CREATE TABLE IF NOT EXISTS chat_fallback_policy (
    policy_key TEXT PRIMARY KEY DEFAULT 'default',
    mode TEXT NOT NULL DEFAULT 'ask',
    order_json TEXT NOT NULL DEFAULT '[\"claude_code\",\"codex_cli\",\"antigravity_cli\"]',
    allow_claude_oauth_probe INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_usage_events (
    event_id TEXT PRIMARY KEY,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_chat_usage_events_provider_time
    ON chat_usage_events(provider_id, created_at_ms DESC);
";

#[derive(Clone, Debug, Default)]
pub struct CachedProviderMeta {
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub binary_mtime_ms: Option<i64>,
    pub models: Vec<ChatModelSpec>,
}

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

#[derive(Clone, Debug)]
pub struct CachedProviderQuota {
    pub provenance: String,
    pub primary: Option<QuotaWindowSnapshot>,
    pub secondary: Option<QuotaWindowSnapshot>,
    pub model_groups: Vec<ModelGroupQuotaSnapshot>,
    pub cooldown_until_ms: Option<i64>,
    pub note: Option<String>,
    pub updated_at_ms: i64,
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

fn ensure_column(conn: &Connection, table: &str, col: &str, col_type: &str) {
    let pragma = format!("PRAGMA table_info({table})");
    let has_col = conn
        .prepare(&pragma)
        .ok()
        .and_then(|mut stmt| {
            stmt.query_map([], |row| row.get::<_, String>(1))
                .ok()
                .map(|rows| rows.flatten().any(|name| name == col))
        })
        .unwrap_or(false);
    if !has_col {
        let alter = format!("ALTER TABLE {table} ADD COLUMN {col} {col_type}");
        let _ = conn.execute(&alter, []);
    }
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
        crate::sqlite_pragmas::configure_sqlite_connection(&conn)?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| format!("Initialisation schéma local_chat.db impossible : {e}"))?;
        // Migrations idempotentes Lot A sur bases local_chat.db déjà existantes.
        ensure_column(&conn, "chat_provider_cache", "binary_path", "TEXT");
        ensure_column(&conn, "chat_provider_cache", "binary_mtime_ms", "INTEGER");
        ensure_column(
            &conn,
            "chat_provider_quota_cache",
            "model_groups_json",
            "TEXT",
        );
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

    /// Crée un nouveau fil léger initialisé avec un condensé compact (<= 4 200 car.) du fil source.
    pub fn fork_thread_with_summary(&mut self, source_thread_id: &str) -> Result<ChatThreadDetail, String> {
        let detail = self
            .get_thread_detail(source_thread_id)?
            .ok_or_else(|| format!("Fil source introuvable : {source_thread_id}"))?;
        let new_title = format!("Suite · {}", detail.thread.title.chars().take(60).collect::<String>());
        let new_thread = self.create_thread(
            &detail.thread.project_id,
            Some(&new_title),
            &detail.thread.provider_id,
            &detail.thread.model_id,
            &detail.thread.effort,
            &detail.thread.mode,
        )?;

        let mut summary = String::from("Résumé condensé de la discussion précédente :\n");
        let start = detail.messages.len().saturating_sub(8);
        for msg in &detail.messages[start..] {
            if msg.content.trim().is_empty() {
                continue;
            }
            let role = if msg.role == "user" { "Utilisateur" } else { "Assistant" };
            let snippet: String = msg.content.trim().chars().take(420).collect();
            let line = format!("- {role} : {snippet}\n");
            if summary.len() + line.len() > 4_000 {
                break;
            }
            summary.push_str(&line);
        }
        self.insert_message(
            &new_thread.thread_id,
            "assistant",
            summary.trim(),
            &detail.thread.provider_id,
            &detail.thread.model_id,
            &detail.thread.effort,
            &detail.thread.mode,
            &[],
            "complete",
        )?;
        self.get_thread_detail(&new_thread.thread_id)?
            .ok_or_else(|| "Nouveau fil introuvable après création.".to_owned())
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
        let _ = self
            .conn
            .execute("DELETE FROM chat_thread_usage WHERE thread_id = ?1", params![thread_id]);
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

    #[allow(clippy::too_many_arguments)]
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

    #[allow(clippy::too_many_arguments)]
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

    pub fn load_provider_cache(&self) -> Result<HashMap<String, CachedProviderMeta>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT provider_id, version, binary_path, binary_mtime_ms, models_json
                 FROM chat_provider_cache",
            )
            .map_err(|e| format!("Lecture cache fournisseurs impossible : {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let pid: String = row.get(0)?;
                let ver: Option<String> = row.get(1)?;
                let binary_path: Option<String> = row.get(2)?;
                let binary_mtime_ms: Option<i64> = row.get(3)?;
                let raw: String = row.get(4)?;
                let models: Vec<ChatModelSpec> = serde_json::from_str(&raw).unwrap_or_default();
                Ok((
                    pid,
                    CachedProviderMeta {
                        version: ver,
                        binary_path,
                        binary_mtime_ms,
                        models,
                    },
                ))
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
        binary_path: Option<&str>,
        binary_mtime_ms: Option<i64>,
        models: &[ChatModelSpec],
    ) -> Result<(), String> {
        let models_json = serde_json::to_string(models).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chat_provider_cache
                 (provider_id, version, binary_path, binary_mtime_ms, models_json, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    provider_id,
                    version,
                    binary_path,
                    binary_mtime_ms,
                    models_json,
                    now_ms()
                ],
            )
            .map_err(|e| format!("Sauvegarde cache fournisseur impossible : {e}"))?;
        Ok(())
    }

    // ── Lots Q1/Q2 + Lot A : Contexte de fil, Cache Quotas & Politique de Relais ─────

    #[allow(clippy::too_many_arguments)]
    pub fn record_thread_usage(
        &mut self,
        thread_id: &str,
        provider_id: &str,
        model_id: &str,
        active_context_tokens: u64,
        context_window_max: u64,
        cache_read_tokens: u64,
        turn_total_tokens: u64,
    ) -> Result<ThreadContextSnapshot, String> {
        let now = now_ms();
        let existing = self.get_thread_usage(thread_id)?;
        let prev_total = existing.as_ref().map(|e| e.session_total_tokens).unwrap_or(0);
        let prev_turns = existing.as_ref().map(|e| e.turns_counted).unwrap_or(0);
        let session_total = prev_total.saturating_add(turn_total_tokens);
        let turns_counted = prev_turns.saturating_add(1);
        let max_w = context_window_max.max(1);
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chat_thread_usage
                 (thread_id, provider_id, model_id, active_context_tokens, context_window_max,
                  cache_read_tokens, session_total_tokens, turns_counted, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    thread_id,
                    provider_id,
                    model_id,
                    active_context_tokens as i64,
                    max_w as i64,
                    cache_read_tokens as i64,
                    session_total as i64,
                    i64::from(turns_counted),
                    now
                ],
            )
            .map_err(|e| format!("Sauvegarde contexte fil impossible : {e}"))?;
        let used_percent = round1(((active_context_tokens as f64) / (max_w as f64) * 100.0).clamp(0.0, 100.0));
        let cache_hit_percent = (active_context_tokens > 0 && cache_read_tokens > 0).then(|| {
            round1(((cache_read_tokens.min(active_context_tokens) as f64) / (active_context_tokens as f64) * 100.0).clamp(0.0, 100.0))
        });
        Ok(ThreadContextSnapshot {
            thread_id: thread_id.to_owned(),
            provider_id: provider_id.to_owned(),
            model_id: model_id.to_owned(),
            active_context_tokens,
            context_window_max: max_w,
            used_percent,
            cache_read_tokens,
            cache_hit_percent,
            session_total_tokens: session_total,
            turns_counted,
            updated_at_ms: now,
        })
    }

    pub fn get_thread_usage(&self, thread_id: &str) -> Result<Option<ThreadContextSnapshot>, String> {
        self.conn
            .query_row(
                "SELECT thread_id, provider_id, model_id, active_context_tokens, context_window_max,
                        cache_read_tokens, session_total_tokens, turns_counted, updated_at_ms
                 FROM chat_thread_usage WHERE thread_id = ?1",
                params![thread_id],
                |row| {
                    let active = row.get::<_, i64>(3)?.max(0) as u64;
                    let max_w = row.get::<_, i64>(4)?.max(1) as u64;
                    let cache_read = row.get::<_, i64>(5)?.max(0) as u64;
                    let used_percent =
                        round1(((active as f64) / (max_w as f64) * 100.0).clamp(0.0, 100.0));
                    let cache_hit_percent = (active > 0 && cache_read > 0).then(|| {
                        round1(((cache_read.min(active) as f64) / (active as f64) * 100.0).clamp(0.0, 100.0))
                    });
                    Ok(ThreadContextSnapshot {
                        thread_id: row.get(0)?,
                        provider_id: row.get(1)?,
                        model_id: row.get(2)?,
                        active_context_tokens: active,
                        context_window_max: max_w,
                        used_percent,
                        cache_read_tokens: cache_read,
                        cache_hit_percent,
                        session_total_tokens: row.get::<_, i64>(6)?.max(0) as u64,
                        turns_counted: row.get::<_, i64>(7)?.max(0) as u32,
                        updated_at_ms: row.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("Lecture contexte fil impossible : {e}"))
    }

    pub fn record_usage_event(
        &mut self,
        provider_id: &str,
        model_id: &str,
        input_tokens: u64,
        output_tokens: u64,
    ) -> Result<(), String> {
        let now = now_ms();
        let eid = format!("uev_{}", Uuid::new_v4().simple());
        self.conn
            .execute(
                "INSERT INTO chat_usage_events (event_id, provider_id, model_id, input_tokens, output_tokens, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![eid, provider_id, model_id, input_tokens as i64, output_tokens as i64, now],
            )
            .map_err(|e| format!("Insertion événement usage impossible : {e}"))?;
        let cutoff = now.saturating_sub(30 * 24 * 60 * 60 * 1_000);
        let _ = self.conn.execute(
            "DELETE FROM chat_usage_events WHERE created_at_ms < ?1",
            params![cutoff],
        );
        Ok(())
    }

    pub fn sum_local_usage_window(
        &self,
        provider_id: &str,
        since_ms: i64,
    ) -> Result<(u64, usize), String> {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(input_tokens + output_tokens), 0), COUNT(*)
                 FROM chat_usage_events
                 WHERE provider_id = ?1 AND created_at_ms >= ?2",
                params![provider_id, since_ms],
                |row| Ok((row.get::<_, i64>(0)?.max(0) as u64, row.get::<_, i64>(1)?.max(0) as usize)),
            )
            .map_err(|e| format!("Somme usage local impossible : {e}"))
    }

    pub fn load_quota_cache(&self) -> Result<HashMap<String, CachedProviderQuota>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT provider_id, provenance, primary_json, secondary_json, model_groups_json,
                        cooldown_until_ms, note, updated_at_ms
                 FROM chat_provider_quota_cache
                 WHERE account_slot = 'default'",
            )
            .map_err(|e| format!("Lecture cache quotas impossible : {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let pid: String = row.get(0)?;
                let primary_raw: Option<String> = row.get(2)?;
                let secondary_raw: Option<String> = row.get(3)?;
                let groups_raw: Option<String> = row.get(4)?;
                Ok((
                    pid,
                    CachedProviderQuota {
                        provenance: row.get(1)?,
                        primary: primary_raw.and_then(|s| serde_json::from_str(&s).ok()),
                        secondary: secondary_raw.and_then(|s| serde_json::from_str(&s).ok()),
                        model_groups: groups_raw
                            .and_then(|s| serde_json::from_str(&s).ok())
                            .unwrap_or_default(),
                        cooldown_until_ms: row.get(5)?,
                        note: row.get(6)?,
                        updated_at_ms: row.get(7)?,
                    },
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        for row in rows {
            let (k, v) = row.map_err(|e| e.to_string())?;
            map.insert(k, v);
        }
        Ok(map)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_quota_cache(
        &mut self,
        provider_id: &str,
        account_slot: &str,
        provenance: &str,
        primary: Option<&QuotaWindowSnapshot>,
        secondary: Option<&QuotaWindowSnapshot>,
        cooldown_until_ms: Option<i64>,
        note: Option<&str>,
    ) -> Result<(), String> {
        self.save_quota_cache_with_groups(
            provider_id,
            account_slot,
            provenance,
            primary,
            secondary,
            &[],
            cooldown_until_ms,
            note,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save_quota_cache_with_groups(
        &mut self,
        provider_id: &str,
        account_slot: &str,
        provenance: &str,
        primary: Option<&QuotaWindowSnapshot>,
        secondary: Option<&QuotaWindowSnapshot>,
        model_groups: &[ModelGroupQuotaSnapshot],
        cooldown_until_ms: Option<i64>,
        note: Option<&str>,
    ) -> Result<(), String> {
        let p_json = primary.and_then(|w| serde_json::to_string(w).ok());
        let s_json = secondary.and_then(|w| serde_json::to_string(w).ok());
        let g_json = if model_groups.is_empty() {
            None
        } else {
            serde_json::to_string(model_groups).ok()
        };
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chat_provider_quota_cache
                 (provider_id, account_slot, provenance, primary_json, secondary_json,
                  model_groups_json, cooldown_until_ms, note, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    provider_id,
                    account_slot,
                    provenance,
                    p_json,
                    s_json,
                    g_json,
                    cooldown_until_ms,
                    note,
                    now_ms()
                ],
            )
            .map_err(|e| format!("Sauvegarde cache quota impossible : {e}"))?;
        Ok(())
    }

    pub fn set_provider_cooldown(
        &mut self,
        provider_id: &str,
        cooldown_until_ms: i64,
        note: Option<&str>,
    ) -> Result<(), String> {
        let existing = self.load_quota_cache()?.remove(provider_id);
        let provenance = existing
            .as_ref()
            .map(|c| c.provenance.as_str())
            .unwrap_or("unavailable");
        let groups = existing
            .as_ref()
            .map(|c| c.model_groups.as_slice())
            .unwrap_or(&[]);
        self.save_quota_cache_with_groups(
            provider_id,
            "default",
            provenance,
            existing.as_ref().and_then(|c| c.primary.as_ref()),
            existing.as_ref().and_then(|c| c.secondary.as_ref()),
            groups,
            Some(cooldown_until_ms),
            note.or(existing.as_ref().and_then(|c| c.note.as_deref())),
        )
    }

    pub fn get_fallback_policy(&self) -> Result<FallbackPolicy, String> {
        let row = self
            .conn
            .query_row(
                "SELECT mode, order_json, allow_claude_oauth_probe
                 FROM chat_fallback_policy WHERE policy_key = 'default'",
                [],
                |r| {
                    let mode: String = r.get(0)?;
                    let order_raw: String = r.get(1)?;
                    let opt_in: i64 = r.get(2)?;
                    Ok((mode, order_raw, opt_in != 0))
                },
            )
            .optional()
            .map_err(|e| format!("Lecture politique relais impossible : {e}"))?;
        let Some((mode, order_raw, allow_opt_in)) = row else {
            return Ok(FallbackPolicy::default());
        };
        let mut order: Vec<String> = serde_json::from_str(&order_raw).unwrap_or_default();
        for pid in ALL_PROVIDER_IDS {
            if !order.iter().any(|p| p == pid) {
                order.push((*pid).to_owned());
            }
        }
        Ok(FallbackPolicy {
            mode: if mode == "auto" {
                "auto".to_owned()
            } else {
                "ask".to_owned()
            },
            order,
            allow_claude_oauth_probe: allow_opt_in,
        })
    }

    pub fn save_fallback_policy(&mut self, policy: &FallbackPolicy) -> Result<FallbackPolicy, String> {
        let mode = if policy.mode.eq_ignore_ascii_case("auto") {
            "auto".to_owned()
        } else {
            "ask".to_owned()
        };
        let mut clean_order = Vec::new();
        for item in &policy.order {
            let trimmed = item.trim();
            if ALL_PROVIDER_IDS.contains(&trimmed) && !clean_order.iter().any(|x| x == trimmed) {
                clean_order.push(trimmed.to_owned());
            }
        }
        for pid in ALL_PROVIDER_IDS {
            if !clean_order.iter().any(|x| x == pid) {
                clean_order.push((*pid).to_owned());
            }
        }
        let order_json = serde_json::to_string(&clean_order).unwrap_or_else(|_| "[]".to_owned());
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chat_fallback_policy
                 (policy_key, mode, order_json, allow_claude_oauth_probe, updated_at_ms)
                 VALUES ('default', ?1, ?2, ?3, ?4)",
                params![
                    mode,
                    order_json,
                    if policy.allow_claude_oauth_probe { 1i64 } else { 0i64 },
                    now_ms()
                ],
            )
            .map_err(|e| format!("Sauvegarde politique relais impossible : {e}"))?;
        Ok(FallbackPolicy {
            mode,
            order: clean_order,
            allow_claude_oauth_probe: policy.allow_claude_oauth_probe,
        })
    }
}

#[cfg(test)]
mod pragma_tests {
    use super::*;

    #[test]
    fn local_chat_store_uses_canonical_ten_second_busy_timeout() {
        let dir = std::env::temp_dir().join(format!("tc-local-chat-pragma-{}", Uuid::new_v4()));
        let db_path = dir.join("local_chat.db");
        let store = LocalChatStore::open_at(&db_path).expect("open local_chat.db");
        let timeout_ms: i64 = store
            .conn
            .pragma_query_value(None, "busy_timeout", |row| row.get(0))
            .expect("query busy_timeout");
        assert_eq!(
            timeout_ms,
            crate::sqlite_pragmas::DEFAULT_BUSY_TIMEOUT_MS as i64
        );
        drop(store);
        let _ = fs::remove_dir_all(&dir);
    }
}
