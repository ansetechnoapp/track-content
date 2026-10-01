use crate::storage::Database;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn temporary_root(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("track-content-{name}-{}", uuid::Uuid::new_v4()))
}

fn archive_fixture(root: &Path) -> PathBuf {
    let path = root.join("browser-export.json");
    let project = serde_json::json!({
        "projectId": "browser-project-1",
        "title": "Browser project",
        "capcutDrafts": [{"draftId": "browser-draft-1", "label": "Browser project"}],
        "media": []
    });
    let payload = serde_json::json!({
        "schema_version": 1,
        "kind": "track-content-browser-storage-export",
        "exported_at": "2026-09-30T12:00:00.000Z",
        "origin": "http://localhost:3000",
        "local_storage": {
            "track-content-projects": serde_json::to_string(&project).unwrap(),
            "track-content:tools-state:v1": serde_json::json!({"assets":[],"runs":[{
                "operationId":"tool-run-browser-1","toolId":"captures","projectId":"browser-project-1","draftId":"browser-draft-1",
                "inputAssetIds":["asset-1"],"inputFingerprints":["sha-input"],"settings":{"mode":"frames"},
                "status":"completed","outputIds":["capture-1"],"createdAt":"2026-09-30T12:00:00.000Z","updatedAt":"2026-09-30T12:00:02.000Z"
            }]}).to_string()
        },
        "indexed_db": [{
            "name": "TrackContent",
            "version": 1,
            "stores": [{
                "name": "assets",
                "keyPath": "id",
                "autoIncrement": false,
                "count": 1,
                "entries": [{
                    "key": "asset-1",
                    "value": {"name": "frame.png", "data": {
                        "$type": "file", "name": "frame.png", "lastModified": 1_759_320_000_000_i64,
                        "mimeType": "image/png", "size": 4, "base64": "AQIDBA=="
                    }}
                }]
            }]
        }]
    });
    fs::write(&path, serde_json::to_vec(&payload).unwrap()).unwrap();
    path
}

#[test]
fn browser_import_preserves_source_media_and_exact_links_and_is_idempotent() {
    let root = temporary_root("browser-import");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let source_before = fs::read(&source).unwrap();
    let mut database = Database::open_at(&root).unwrap();

    let preview = database.preview_browser_import(&source).unwrap();
    assert_eq!(preview.local_storage_key_count, 2);
    assert_eq!(preview.indexed_database_count, 1);
    assert_eq!(preview.indexed_record_count, 1);
    assert_eq!(preview.project_versions_found, 1);
    assert_eq!(preview.tool_runs_found, 1);
    assert_eq!(preview.safe_links, 1);
    assert_eq!(preview.blocked_links, 0);
    assert_eq!(preview.embedded_binary_bytes, 4);

    let report = database.apply_browser_import(&source, &preview.source_fingerprint).unwrap();
    assert_eq!(report.storage_entries_imported, 3);
    assert_eq!(report.tool_runs_imported, 1);
    assert_eq!(report.blocked_tool_runs, 0);
    assert_eq!(report.projects_imported, 1);
    assert_eq!(report.links_added, 1);
    assert_eq!(report.binary_files_imported, 1);
    assert_eq!(report.binary_bytes_imported, 4);
    assert!(!report.idempotent_replay);

    let replay = database.apply_browser_import(&source, &preview.source_fingerprint).unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.storage_entries_imported, 0);
    assert_eq!(replay.tool_runs_imported, 0);
    assert_eq!(replay.binary_files_imported, 0);
    assert_eq!(fs::read(&source).unwrap(), source_before);

    let link: String = database.connection.query_row(
        "SELECT draft_id FROM capcut_links WHERE project_id='browser-project-1'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(link, "browser-draft-1");
    let imported_file: (String, String, i64) = database.connection.query_row(
        "SELECT sha256,storage_ref,size_bytes FROM browser_import_files WHERE source_fingerprint=?1",
        [&preview.source_fingerprint],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).unwrap();
    let expected_digest = Sha256::digest([1_u8, 2, 3, 4]).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    assert_eq!(imported_file.0, expected_digest);
    assert_eq!(imported_file.2, 4);
    let media_path = root.join("TrackContent/Desktop").join(imported_file.1);
    assert_eq!(fs::read(media_path).unwrap(), [1_u8, 2, 3, 4]);

    let saved_entry: String = database.connection.query_row(
        "SELECT value_json FROM browser_storage_entries WHERE storage_kind='indexedDB'", [], |row| row.get(0),
    ).unwrap();
    let saved_value: Value = serde_json::from_str(&saved_entry).unwrap();
    assert_eq!(saved_value["data"]["sha256"], expected_digest);
    assert_eq!(saved_value["data"]["$type"], "file");
    assert_eq!(saved_value["data"]["name"], "frame.png");
    assert_eq!(saved_value["data"]["lastModified"], 1_759_320_000_000_i64);
    assert!(saved_value["data"].get("base64").is_none());

    let operations = database.list_operations("browser-project-1").unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].operation_id, "tool-run-browser-1");
    assert_eq!(operations[0].tool_id, "captures");
    assert_eq!(operations[0].status, "completed");
    assert_eq!(operations[0].created_at_ms, 1_790_769_600_000);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_import_keeps_divergent_browser_revision_beside_d1_current_revision() {
    let root = temporary_root("browser-conflict");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES('browser-project-1','Browser project',1,'d1',1,1)", [],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES('browser-project-1',1,'Browser project','{\"projectId\":\"browser-project-1\",\"title\":\"Browser project\",\"capcutDrafts\":[],\"media\":[],\"d1Only\":true}','d1','d1-fingerprint',1)", [],
    ).unwrap();

    let preview = database.preview_browser_import(&source).unwrap();
    assert_eq!(preview.local_conflicts, 1);
    let report = database.apply_browser_import(&source, &preview.source_fingerprint).unwrap();
    assert_eq!(report.conflicts_preserved, 1);
    assert_eq!(report.project_revisions_added, 1);
    let current: (i64, String) = database.connection.query_row(
        "SELECT current_revision,source FROM projects WHERE project_id='browser-project-1'", [], |row| Ok((row.get(0)?,row.get(1)?)),
    ).unwrap();
    assert_eq!(current, (1, "d1".to_owned()));
    let browser_revision: String = database.connection.query_row(
        "SELECT source FROM project_revisions WHERE project_id='browser-project-1' AND revision=2", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(browser_revision, "browser");

    drop(database);
    fs::remove_dir_all(root).unwrap();
}
