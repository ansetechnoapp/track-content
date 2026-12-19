//! Persistance SQLite dédiée `studio_frame_documents` (0 modification dans `src/storage.rs`).

use super::FrameCanvasDocument;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::PathBuf;

pub fn ensure_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS studio_frame_documents (
          doc_id TEXT PRIMARY KEY,
          project_id TEXT NOT NULL,
          composition_id TEXT NOT NULL,
          timecode_us INTEGER NOT NULL,
          title TEXT NOT NULL,
          parallax_grid_verified INTEGER NOT NULL DEFAULT 0,
          overscan_safe INTEGER NOT NULL DEFAULT 0,
          materialized_count INTEGER NOT NULL DEFAULT 0,
          document_json TEXT NOT NULL,
          created_at_ms INTEGER NOT NULL,
          updated_at_ms INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_frame_docs_project ON studio_frame_documents(project_id, updated_at_ms DESC);",
    )
    .map_err(|e| format!("Init studio_frame_documents impossible : {e}"))
}

pub fn open_db() -> Result<Connection, String> {
    let path = crate::desktop_data::root()?.join("track-content.sqlite");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Création dossier SQLite impossible : {e}"))?;
    }
    let conn = Connection::open(&path)
        .map_err(|e| format!("Ouverture SQLite frame_studio impossible : {e}"))?;
    ensure_schema(&conn)?;
    Ok(conn)
}

pub fn frame_doc_media_dir(project_id: &str, doc_id: &str) -> Result<PathBuf, String> {
    let safe_project = project_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();
    let safe_doc = doc_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();
    let dir = crate::desktop_data::root()?
        .join("projects")
        .join(safe_project)
        .join("media")
        .join("frame_studio")
        .join(safe_doc);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Création dossier frame_studio impossible : {e}"))?;
    Ok(dir)
}

pub fn save_document_in_conn(conn: &Connection, doc: &FrameCanvasDocument) -> Result<(), String> {
    ensure_schema(conn)?;
    let json = serde_json::to_string(doc)
        .map_err(|e| format!("Sérialisation FrameCanvasDocument impossible : {e}"))?;
    let verified = i64::from(doc.parallax_grid_verified);
    let safe = i64::from(doc.overscan.overscan_safe);
    let mat_count = doc.materialized_clip_ids.len() as i64;
    conn.execute(
        "INSERT INTO studio_frame_documents (
          doc_id, project_id, composition_id, timecode_us, title,
          parallax_grid_verified, overscan_safe, materialized_count,
          document_json, created_at_ms, updated_at_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(doc_id) DO UPDATE SET
          project_id = excluded.project_id,
          composition_id = excluded.composition_id,
          timecode_us = excluded.timecode_us,
          title = excluded.title,
          parallax_grid_verified = excluded.parallax_grid_verified,
          overscan_safe = excluded.overscan_safe,
          materialized_count = excluded.materialized_count,
          document_json = excluded.document_json,
          updated_at_ms = excluded.updated_at_ms",
        params![
            doc.doc_id,
            doc.project_id,
            doc.composition_id,
            doc.timecode_us,
            doc.title,
            verified,
            safe,
            mat_count,
            json,
            doc.created_at_ms,
            doc.updated_at_ms
        ],
    )
    .map_err(|e| format!("Sauvegarde FrameCanvasDocument impossible : {e}"))?;
    Ok(())
}

pub fn load_document_in_conn(conn: &Connection, doc_id: &str) -> Result<FrameCanvasDocument, String> {
    ensure_schema(conn)?;
    let raw: Option<String> = conn
        .query_row(
            "SELECT document_json FROM studio_frame_documents WHERE doc_id = ?1",
            params![doc_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Lecture FrameCanvasDocument impossible : {e}"))?;
    let json = raw.ok_or_else(|| format!("Document frame_studio introuvable : {doc_id}"))?;
    serde_json::from_str(&json)
        .map_err(|e| format!("Décodage FrameCanvasDocument impossible : {e}"))
}

pub fn list_documents_in_conn(
    conn: &Connection,
    project_id: Option<&str>,
) -> Result<Vec<FrameCanvasDocument>, String> {
    ensure_schema(conn)?;
    let mut out = Vec::new();
    if let Some(pid) = project_id.filter(|s| !s.trim().is_empty()) {
        let mut stmt = conn
            .prepare("SELECT document_json FROM studio_frame_documents WHERE project_id = ?1 ORDER BY updated_at_ms DESC")
            .map_err(|e| format!("Requête liste frame_studio impossible : {e}"))?;
        let rows = stmt
            .query_map(params![pid], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Lecture liste frame_studio impossible : {e}"))?;
        for row in rows {
            if let Ok(raw) = row
                && let Ok(doc) = serde_json::from_str::<FrameCanvasDocument>(&raw)
            {
                out.push(doc);
            }
        }
    } else {
        let mut stmt = conn
            .prepare("SELECT document_json FROM studio_frame_documents ORDER BY updated_at_ms DESC LIMIT 100")
            .map_err(|e| format!("Requête liste globale frame_studio impossible : {e}"))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| format!("Lecture liste globale frame_studio impossible : {e}"))?;
        for row in rows {
            if let Ok(raw) = row
                && let Ok(doc) = serde_json::from_str::<FrameCanvasDocument>(&raw)
            {
                out.push(doc);
            }
        }
    }
    Ok(out)
}

pub fn save_document(doc: &FrameCanvasDocument) -> Result<(), String> {
    let conn = open_db()?;
    save_document_in_conn(&conn, doc)
}

pub fn load_document(doc_id: &str) -> Result<FrameCanvasDocument, String> {
    let conn = open_db()?;
    load_document_in_conn(&conn, doc_id)
}

pub fn list_documents(project_id: Option<&str>) -> Result<Vec<FrameCanvasDocument>, String> {
    let conn = open_db()?;
    list_documents_in_conn(&conn, project_id)
}
