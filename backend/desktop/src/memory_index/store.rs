//! Socle SQLite isolé et reconstructible `memory_index.db` (FTS5 BM25 + `memory_vectors`).

use super::embeddings::{CF_BGE_M3_MODEL, EMBED_DAILY_NEURONS_CAP, read_embed_neurons_used_today};
use super::{
    CollectionCount, MEDIA_COOLDOWN_MS, MEMORY_INDEX_DB_FILE, MemoryCollection, MemoryDocInput,
    MemoryDocRecord, MemoryStatusReport, now_ms,
};
use crate::sqlite_pragmas::configure_sqlite_connection;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS memory_docs (
    doc_id TEXT PRIMARY KEY,
    collection TEXT NOT NULL,
    account_id TEXT NOT NULL DEFAULT '',
    channel_id TEXT NOT NULL DEFAULT '',
    project_id TEXT NOT NULL DEFAULT '',
    entity_id TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    tags TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active',
    pinned INTEGER NOT NULL DEFAULT 0,
    commercial_safe INTEGER NOT NULL DEFAULT 1,
    media_sha256 TEXT,
    content_sha256 TEXT NOT NULL,
    expires_at_ms INTEGER,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_memory_docs_scope
    ON memory_docs(collection, status, account_id, channel_id, updated_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_memory_docs_sha
    ON memory_docs(media_sha256) WHERE media_sha256 IS NOT NULL;

CREATE VIRTUAL TABLE IF NOT EXISTS memory_docs_fts USING fts5(
    doc_id UNINDEXED,
    title,
    body,
    tags,
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TABLE IF NOT EXISTS memory_vectors (
    doc_id TEXT NOT NULL,
    chunk_index INTEGER NOT NULL DEFAULT 0,
    model_id TEXT NOT NULL,
    dim INTEGER NOT NULL,
    norm REAL NOT NULL,
    vec_blob BLOB NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (doc_id, chunk_index, model_id)
);
CREATE INDEX IF NOT EXISTS idx_memory_vectors_model
    ON memory_vectors(model_id, dim);

CREATE TABLE IF NOT EXISTS memory_media_usage (
    channel_id TEXT NOT NULL,
    media_sha256 TEXT NOT NULL,
    last_used_at_ms INTEGER NOT NULL,
    usage_count INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (channel_id, media_sha256)
);
";

const DOC_COLUMNS: &str = "doc_id,collection,account_id,channel_id,project_id,entity_id,title,\
body,tags,status,pinned,commercial_safe,media_sha256,content_sha256,expires_at_ms,metadata_json,\
created_at_ms,updated_at_ms";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpsertOutcome {
    InsertedOrUpdated,
    Unchanged,
}

pub struct MemoryIndexStore {
    path: PathBuf,
    conn: Connection,
}

pub fn default_memory_db_path() -> Result<PathBuf, String> {
    Ok(crate::desktop_data::root()?.join(MEMORY_INDEX_DB_FILE))
}

pub fn compute_content_sha256(doc: &MemoryDocInput) -> String {
    let mut hasher = Sha256::new();
    hasher.update(doc.collection.as_str().as_bytes());
    hasher.update(b"|");
    hasher.update(doc.account_id.as_bytes());
    hasher.update(b"|");
    hasher.update(doc.channel_id.as_bytes());
    hasher.update(b"|");
    hasher.update(doc.project_id.as_bytes());
    hasher.update(b"|");
    hasher.update(doc.title.as_bytes());
    hasher.update(b"|");
    hasher.update(doc.body.as_bytes());
    hasher.update(b"|");
    hasher.update(doc.tags.as_bytes());
    hasher.update(b"|");
    hasher.update(if doc.commercial_safe { b"1" } else { b"0" });
    if let Some(sha) = doc.media_sha256.as_deref() {
        hasher.update(b"|");
        hasher.update(sha.as_bytes());
    }
    if let Some(exp) = doc.expires_at_ms {
        hasher.update(b"|");
        hasher.update(exp.to_string().as_bytes());
    }
    format!("{:x}", hasher.finalize())
}

impl MemoryIndexStore {
    pub fn open() -> Result<Self, String> {
        let path = default_memory_db_path()?;
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Création dossier memory_index.db impossible : {e}"))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Ouverture memory_index.db impossible : {e}"))?;
        configure_sqlite_connection(&conn)?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| format!("Init schéma memory_index.db impossible : {e}"))?;
        Ok(Self {
            path: path.to_path_buf(),
            conn,
        })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn db_path(&self) -> &Path {
        &self.path
    }

    /// Upsert incrémental par `content_sha256` : ne touche ni à FTS5 ni aux vecteurs si inchangé,
    /// et préserve les drapeaux humains `pinned` et `status = 'superseded'`.
    pub fn upsert_doc(&mut self, input: &MemoryDocInput) -> Result<UpsertOutcome, String> {
        let doc_id = input.doc_id.trim();
        if doc_id.is_empty() {
            return Err("MemoryDocInput.doc_id est requis.".to_owned());
        }
        let content_sha = compute_content_sha256(input);
        let existing_sha: Option<String> = self
            .conn
            .query_row(
                "SELECT content_sha256 FROM memory_docs WHERE doc_id = ?1",
                [doc_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Vérification content_sha256 impossible : {e}"))?;

        if existing_sha.as_deref() == Some(content_sha.as_str()) {
            return Ok(UpsertOutcome::Unchanged);
        }

        let now = now_ms();
        let meta_str = serde_json::to_string(&input.metadata_json)
            .unwrap_or_else(|_| "{}".to_owned());
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| format!("Transaction upsert_doc impossible : {e}"))?;

        tx.execute(
            "INSERT INTO memory_docs (
                doc_id, collection, account_id, channel_id, project_id, entity_id,
                title, body, tags, status, pinned, commercial_safe, media_sha256,
                content_sha256, expires_at_ms, metadata_json, created_at_ms, updated_at_ms
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,'active',0,?10,?11,?12,?13,?14,?15,?15)
             ON CONFLICT(doc_id) DO UPDATE SET
                collection = excluded.collection,
                account_id = excluded.account_id,
                channel_id = excluded.channel_id,
                project_id = excluded.project_id,
                entity_id = excluded.entity_id,
                title = excluded.title,
                body = excluded.body,
                tags = excluded.tags,
                commercial_safe = excluded.commercial_safe,
                media_sha256 = excluded.media_sha256,
                content_sha256 = excluded.content_sha256,
                expires_at_ms = excluded.expires_at_ms,
                metadata_json = excluded.metadata_json,
                updated_at_ms = excluded.updated_at_ms",
            params![
                doc_id,
                input.collection.as_str(),
                input.account_id.trim(),
                input.channel_id.trim(),
                input.project_id.trim(),
                input.entity_id.trim(),
                input.title.trim(),
                input.body.trim(),
                input.tags.trim(),
                i64::from(input.commercial_safe),
                input.media_sha256.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                content_sha,
                input.expires_at_ms,
                meta_str,
                now,
            ],
        )
        .map_err(|e| format!("Upsert memory_docs impossible : {e}"))?;

        // Synchroniser la ligne FTS5 et invalider les anciens vecteurs devenus périmés.
        tx.execute("DELETE FROM memory_docs_fts WHERE doc_id = ?1", [doc_id])
            .map_err(|e| format!("Nettoyage FTS5 doc impossible : {e}"))?;
        tx.execute(
            "INSERT INTO memory_docs_fts (doc_id, title, body, tags) VALUES (?1, ?2, ?3, ?4)",
            params![doc_id, input.title.trim(), input.body.trim(), input.tags.trim()],
        )
        .map_err(|e| format!("Insertion FTS5 doc impossible : {e}"))?;
        tx.execute("DELETE FROM memory_vectors WHERE doc_id = ?1", [doc_id])
            .map_err(|e| format!("Invalidation vecteurs doc impossible : {e}"))?;

        tx.commit()
            .map_err(|e| format!("Commit upsert_doc impossible : {e}"))?;
        Ok(UpsertOutcome::InsertedOrUpdated)
    }

    pub fn set_doc_status(&mut self, doc_id: &str, status: &str) -> Result<bool, String> {
        let normalized = status.trim().to_ascii_lowercase();
        if !matches!(normalized.as_str(), "active" | "superseded") {
            return Err(format!(
                "Statut mémoire invalide : '{status}' (attendu : active | superseded)."
            ));
        }
        let changed = self
            .conn
            .execute(
                "UPDATE memory_docs SET status = ?2, updated_at_ms = ?3 WHERE doc_id = ?1",
                params![doc_id.trim(), normalized, now_ms()],
            )
            .map_err(|e| format!("Mise à jour statut mémoire impossible : {e}"))?;
        Ok(changed > 0)
    }

    pub fn set_doc_pinned(&mut self, doc_id: &str, pinned: bool) -> Result<bool, String> {
        let changed = self
            .conn
            .execute(
                "UPDATE memory_docs SET pinned = ?2, updated_at_ms = ?3 WHERE doc_id = ?1",
                params![doc_id.trim(), i64::from(pinned), now_ms()],
            )
            .map_err(|e| format!("Mise à jour épinglage mémoire impossible : {e}"))?;
        Ok(changed > 0)
    }

    pub fn get_doc(&self, doc_id: &str) -> Result<Option<MemoryDocRecord>, String> {
        self.conn
            .query_row(
                &format!("SELECT {DOC_COLUMNS} FROM memory_docs WHERE doc_id = ?1"),
                [doc_id.trim()],
                doc_from_row,
            )
            .optional()
            .map_err(|e| format!("Lecture memory_doc impossible : {e}"))
    }

    pub fn record_media_usage(
        &mut self,
        channel_id: &str,
        media_sha256: &str,
        used_at_ms: i64,
    ) -> Result<(), String> {
        let ch = channel_id.trim();
        let sha = media_sha256.trim().to_ascii_lowercase();
        if ch.is_empty() || sha.is_empty() {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT INTO memory_media_usage (channel_id, media_sha256, last_used_at_ms, usage_count)
                 VALUES (?1, ?2, ?3, 1)
                 ON CONFLICT(channel_id, media_sha256) DO UPDATE SET
                    last_used_at_ms = MAX(memory_media_usage.last_used_at_ms, excluded.last_used_at_ms),
                    usage_count = memory_media_usage.usage_count + 1",
                params![ch, sha, used_at_ms],
            )
            .map_err(|e| format!("Enregistrement usage média impossible : {e}"))?;
        Ok(())
    }

    pub fn is_media_in_cooldown(
        &self,
        channel_id: &str,
        media_sha256: &str,
        now: i64,
    ) -> bool {
        let ch = channel_id.trim();
        let sha = media_sha256.trim().to_ascii_lowercase();
        if ch.is_empty() || sha.is_empty() {
            return false;
        }
        let cutoff = now.saturating_sub(MEDIA_COOLDOWN_MS);
        self.conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM memory_media_usage
                    WHERE channel_id = ?1 AND media_sha256 = ?2 AND last_used_at_ms >= ?3
                 )",
                params![ch, sha, cutoff],
                |row| row.get::<_, bool>(0),
            )
            .unwrap_or(false)
    }

    pub fn save_vector(
        &mut self,
        doc_id: &str,
        chunk_index: i64,
        model_id: &str,
        vector: &[f32],
    ) -> Result<(), String> {
        if vector.is_empty() {
            return Err("Vecteur d'embedding vide refusé.".to_owned());
        }
        let norm = super::embeddings::l2_norm(vector);
        if norm <= 1e-8 || !norm.is_finite() {
            return Err("Vecteur d'embedding de norme nulle refusé.".to_owned());
        }
        let blob = super::embeddings::encode_f32_vec(vector);
        self.conn
            .execute(
                "INSERT INTO memory_vectors (doc_id, chunk_index, model_id, dim, norm, vec_blob, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(doc_id, chunk_index, model_id) DO UPDATE SET
                    dim = excluded.dim,
                    norm = excluded.norm,
                    vec_blob = excluded.vec_blob,
                    updated_at_ms = excluded.updated_at_ms",
                params![
                    doc_id.trim(),
                    chunk_index,
                    model_id.trim(),
                    vector.len() as i64,
                    f64::from(norm),
                    blob,
                    now_ms(),
                ],
            )
            .map_err(|e| format!("Sauvegarde memory_vectors impossible : {e}"))?;
        Ok(())
    }

    pub fn list_docs_missing_vectors(
        &self,
        model_id: &str,
        limit: usize,
    ) -> Result<Vec<(String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT d.doc_id, d.title || ' ' || d.body || ' ' || d.tags
                 FROM memory_docs d
                 WHERE d.status = 'active'
                   AND NOT EXISTS (
                       SELECT 1 FROM memory_vectors v
                       WHERE v.doc_id = d.doc_id AND v.model_id = ?1
                   )
                 ORDER BY d.pinned DESC, d.updated_at_ms DESC
                 LIMIT ?2",
            )
            .map_err(|e| format!("Préparation docs sans vecteurs impossible : {e}"))?;
        let rows = stmt
            .query_map(params![model_id, limit.clamp(1, 200) as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| format!("Lecture docs sans vecteurs impossible : {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Collecte docs sans vecteurs impossible : {e}"))
    }

    pub fn list_channel_memory_docs(
        &self,
        channel_id: &str,
        collection: Option<MemoryCollection>,
        include_superseded: bool,
        limit: usize,
    ) -> Result<Vec<MemoryDocRecord>, String> {
        let col_str = collection.map(MemoryCollection::as_str);
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {DOC_COLUMNS} FROM memory_docs
                 WHERE (?1 = '' OR channel_id = ?1)
                   AND (?2 IS NULL OR collection = ?2)
                   AND (?3 = 1 OR status = 'active')
                 ORDER BY pinned DESC, updated_at_ms DESC
                 LIMIT ?4"
            ))
            .map_err(|e| format!("Préparation liste mémoire chaîne impossible : {e}"))?;
        let rows = stmt
            .query_map(
                params![
                    channel_id.trim(),
                    col_str,
                    i64::from(include_superseded),
                    limit.clamp(1, 200) as i64
                ],
                doc_from_row,
            )
            .map_err(|e| format!("Exécution liste mémoire chaîne impossible : {e}"))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Lecture liste mémoire chaîne impossible : {e}"))
    }

    pub fn status_report(&self) -> Result<MemoryStatusReport, String> {
        let db_size_bytes = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let total_docs: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM memory_docs", [], |r| r.get(0))
            .unwrap_or(0);
        let total_vectors: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM memory_vectors", [], |r| r.get(0))
            .unwrap_or(0);

        let mut collections = Vec::with_capacity(MemoryCollection::ALL.len());
        for col in MemoryCollection::ALL {
            let cs = col.as_str();
            let active_docs: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM memory_docs WHERE collection = ?1 AND status = 'active'",
                    [cs],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let superseded_docs: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM memory_docs WHERE collection = ?1 AND status = 'superseded'",
                    [cs],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let pinned_docs: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM memory_docs WHERE collection = ?1 AND pinned = 1",
                    [cs],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let vectors_count: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM memory_vectors v
                     JOIN memory_docs d ON d.doc_id = v.doc_id
                     WHERE d.collection = ?1",
                    [cs],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            collections.push(CollectionCount {
                collection: col,
                label_fr: col.label_fr().to_owned(),
                active_docs: active_docs.max(0) as usize,
                superseded_docs: superseded_docs.max(0) as usize,
                pinned_docs: pinned_docs.max(0) as usize,
                vectors_count: vectors_count.max(0) as usize,
            });
        }

        Ok(MemoryStatusReport {
            db_path: self.path.display().to_string(),
            db_size_bytes,
            total_docs: total_docs.max(0) as usize,
            total_vectors: total_vectors.max(0) as usize,
            embedding_model_id: CF_BGE_M3_MODEL.to_owned(),
            embedding_neurons_used_today: read_embed_neurons_used_today(),
            embedding_neurons_daily_cap: EMBED_DAILY_NEURONS_CAP,
            collections,
        })
    }
}

pub(crate) fn doc_from_row(row: &Row<'_>) -> rusqlite::Result<MemoryDocRecord> {
    let col_raw: String = row.get(1)?;
    let meta_raw: String = row.get(15)?;
    Ok(MemoryDocRecord {
        doc_id: row.get(0)?,
        collection: MemoryCollection::parse(&col_raw).unwrap_or(MemoryCollection::EditorialEpisodes),
        account_id: row.get(2)?,
        channel_id: row.get(3)?,
        project_id: row.get(4)?,
        entity_id: row.get(5)?,
        title: row.get(6)?,
        body: row.get(7)?,
        tags: row.get(8)?,
        status: row.get(9)?,
        pinned: row.get::<_, i64>(10)? != 0,
        commercial_safe: row.get::<_, i64>(11)? != 0,
        media_sha256: row.get(12)?,
        content_sha256: row.get(13)?,
        expires_at_ms: row.get(14)?,
        metadata_json: serde_json::from_str(&meta_raw).unwrap_or(Value::Null),
        created_at_ms: row.get(16)?,
        updated_at_ms: row.get(17)?,
    })
}
