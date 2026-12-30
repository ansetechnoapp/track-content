//! Persistance SQLite unifiée `studio_frame_documents` dans `track-content.db`
//! avec migration idempotente via `ATTACH DATABASE` depuis l'ancien `track-content.sqlite`.

use super::FrameCanvasDocument;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static LEGACY_SQLITE_MIGRATED: AtomicBool = AtomicBool::new(false);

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

/// Migre de manière idempotente toutes les lignes de `legacy_path` (`track-content.sqlite`)
/// vers `conn` (`track-content.db`) via `ATTACH DATABASE`, sans écraser les lignes déjà présentes.
pub fn migrate_legacy_frame_sqlite(conn: &Connection, legacy_path: &Path) -> Result<usize, String> {
    if !legacy_path.is_file() {
        return Ok(0);
    }
    ensure_schema(conn)?;
    let legacy_str = legacy_path.to_string_lossy().to_string();
    conn.execute(
        "ATTACH DATABASE ?1 AS legacy_frame_db",
        params![legacy_str],
    )
    .map_err(|e| format!("ATTACH track-content.sqlite impossible : {e}"))?;

    let copy_result = (|| -> Result<usize, String> {
        let has_table: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM legacy_frame_db.sqlite_master
                 WHERE type='table' AND name='studio_frame_documents'",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("Inspection legacy studio_frame_documents impossible : {e}"))?;
        if has_table == 0 {
            return Ok(0);
        }
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO main.studio_frame_documents (
                    doc_id, project_id, composition_id, timecode_us, title,
                    parallax_grid_verified, overscan_safe, materialized_count,
                    document_json, created_at_ms, updated_at_ms
                 )
                 SELECT
                    doc_id, project_id, composition_id, timecode_us, title,
                    parallax_grid_verified, overscan_safe, materialized_count,
                    document_json, created_at_ms, updated_at_ms
                 FROM legacy_frame_db.studio_frame_documents",
                [],
            )
            .map_err(|e| format!("Migration studio_frame_documents impossible : {e}"))?;
        Ok(inserted)
    })();

    let _ = conn.execute("DETACH DATABASE legacy_frame_db", []);
    copy_result
}

pub fn open_db() -> Result<Connection, String> {
    let database = crate::storage::Database::open()?;
    let conn = database.connection;
    ensure_schema(&conn)?;
    if !LEGACY_SQLITE_MIGRATED.load(Ordering::Acquire) {
        if let Ok(root) = crate::desktop_data::root() {
            let legacy_path = root.join("track-content.sqlite");
            if legacy_path.is_file() {
                migrate_legacy_frame_sqlite(&conn, &legacy_path)?;
            }
        }
        LEGACY_SQLITE_MIGRATED.store(true, Ordering::Release);
    }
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

#[cfg(test)]
mod migration_tests {
    use super::*;

    #[test]
    fn migrates_legacy_track_content_sqlite_idempotently() {
        let tmp = std::env::temp_dir().join(format!(
            "tc-frame-studio-mig-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let legacy_path = tmp.join("track-content.sqlite");
        let target_path = tmp.join("track-content.db");

        {
            let legacy = Connection::open(&legacy_path).expect("open legacy");
            ensure_schema(&legacy).expect("legacy schema");
            legacy
                .execute(
                    "INSERT INTO studio_frame_documents (
                        doc_id, project_id, composition_id, timecode_us, title,
                        parallax_grid_verified, overscan_safe, materialized_count,
                        document_json, created_at_ms, updated_at_ms
                     ) VALUES ('fdoc_leg_1', 'proj_1', 'comp_1', 1000, 'Legacy', 0, 1, 0, '{}', 10, 20)",
                    [],
                )
                .expect("insert legacy");
        }

        let target = Connection::open(&target_path).expect("open target");
        let first = migrate_legacy_frame_sqlite(&target, &legacy_path).expect("migrate 1");
        assert_eq!(first, 1);
        let second = migrate_legacy_frame_sqlite(&target, &legacy_path).expect("migrate 2");
        assert_eq!(second, 0);
        let count: i64 = target
            .query_row("SELECT COUNT(*) FROM studio_frame_documents", [], |r| r.get(0))
            .expect("count");
        assert_eq!(count, 1);

        drop(target);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
