use crate::storage::Database;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn temporary_root(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("track-content-{name}-{}", uuid::Uuid::new_v4()))
}

fn browser_tool_run(status: &str, output_id: &str, updated_at: &str) -> Value {
    serde_json::json!({
        "operationId":"tool-run-browser-1", "toolId":"captures", "projectId":"browser-project-1", "draftId":"browser-draft-1",
        "inputAssetIds":["asset-1"], "inputFingerprints":["sha-input"], "settings":{"mode":"frames"},
        "status":status, "outputIds":[output_id], "createdAt":"2026-09-30T12:00:00.000Z", "updatedAt":updated_at
    })
}

fn replace_browser_archive_run(path: &Path, exported_at: &str, run: Value) {
    let mut payload: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    payload["exported_at"] = Value::String(exported_at.to_owned());
    let local_storage = payload["local_storage"].as_object_mut().unwrap();
    local_storage.insert(
        "track-content:tools-state:v1".to_owned(),
        Value::String(serde_json::json!({"assets":[],"runs":[run]}).to_string()),
    );
    fs::write(path, serde_json::to_vec(&payload).unwrap()).unwrap();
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
            "track-content:tools-state:v1": serde_json::json!({"assets":[],"runs":[browser_tool_run(
                "completed", "capture-1", "2026-09-30T12:00:02.000Z"
            )]}).to_string()
        },
        "indexed_db": [{
            "name": "TrackContent",
            "version": 4,
            "stores": [
                {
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
                },
                {"name":"generated","keyPath":null,"autoIncrement":true,"count":0,"entries":[]},
                {"name":"compound","keyPath":["tenantId","assetId"],"autoIncrement":false,"count":0,"entries":[]}
            ]
        }, {
            "name":"EmptyDatabase",
            "version":7,
            "stores":[]
        }]
    });
    fs::write(&path, serde_json::to_vec(&payload).unwrap()).unwrap();
    path
}

fn d1_history_fixture(root: &Path) -> PathBuf {
    let path = root.join("d1-history.sqlite");
    let source = rusqlite::Connection::open(&path).unwrap();
    source.execute_batch(
        "CREATE TABLE content_production_projects(owner_user_id TEXT,project_id TEXT,title TEXT,project_json TEXT);
         CREATE TABLE production_document_history(owner_user_id TEXT NOT NULL,kind TEXT NOT NULL,document_id TEXT NOT NULL,revision INTEGER NOT NULL,document_json TEXT NOT NULL,created_at TEXT NOT NULL,PRIMARY KEY(owner_user_id,kind,document_id,revision));",
    ).unwrap();
    let current = serde_json::json!({
        "projectId":"history-project", "title":"Current title", "revision":4, "capcutDrafts":[], "media":[]
    });
    source.execute(
        "INSERT INTO content_production_projects VALUES('owner-a','history-project','Current title',?1)",
        [current.to_string()],
    ).unwrap();
    for (revision, title, created_at) in [
        (2, "Earlier title", "2026-09-28T10:00:00.000Z"),
        (3, "Previous title", "2026-09-29T10:00:00.000Z"),
    ] {
        let snapshot = serde_json::json!({
            "projectId":"history-project", "title":title, "revision":revision, "capcutDrafts":[], "media":[], "snapshotMarker":format!("history-{revision}")
        });
        source.execute(
            "INSERT INTO production_document_history VALUES('owner-a','project','history-project',?1,?2,?3)",
            rusqlite::params![revision, snapshot.to_string(), created_at],
        ).unwrap();
    }
    let unrelated =
        serde_json::json!({"projectId":"history-project","title":"Must not import","revision":8});
    source.execute(
        "INSERT INTO production_document_history VALUES('owner-b','project','history-project',8,?1,'2026-09-30T10:00:00.000Z')",
        [unrelated.to_string()],
    ).unwrap();
    source.execute(
        "INSERT INTO production_document_history VALUES('owner-a','idea','history-project',9,?1,'2026-09-30T10:00:00.000Z')",
        [unrelated.to_string()],
    ).unwrap();
    source.execute(
        "INSERT INTO production_document_history VALUES('owner-a','project','unrelated-document',10,?1,'2026-09-30T10:00:00.000Z')",
        [unrelated.to_string()],
    ).unwrap();
    drop(source);
    path
}

fn seed_local_project_link(database: &Database, project_id: &str, title: &str, draft_id: &str) {
    let content = serde_json::json!({
        "projectId":project_id,
        "title":title,
        "revision":1,
        "capcutDrafts":[{"draftId":draft_id,"label":title}],
        "media":[]
    });
    database.connection.execute(
        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',1,1)",
        rusqlite::params![project_id,title],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,1)",
        rusqlite::params![project_id,title,content.to_string()],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,1)",
        rusqlite::params![project_id,draft_id,title],
    ).unwrap();
}

fn set_d1_current_link(source_path: &Path, draft_id: Option<&str>) {
    let source = rusqlite::Connection::open(source_path).unwrap();
    let mut current: Value = source.query_row(
        "SELECT project_json FROM content_production_projects WHERE project_id='history-project'",
        [],
        |row| row.get::<_, String>(0),
    ).map(|json| serde_json::from_str(&json).unwrap()).unwrap();
    current["capcutDrafts"] = draft_id.map_or_else(
        || serde_json::json!([]),
        |draft_id| serde_json::json!([{"draftId":draft_id,"label":"Current title"}]),
    );
    source.execute(
        "UPDATE content_production_projects SET project_json=?1 WHERE project_id='history-project'",
        [current.to_string()],
    ).unwrap();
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
    assert_eq!(preview.indexed_database_count, 2);
    assert_eq!(preview.indexed_store_count, 3);
    assert_eq!(preview.indexed_record_count, 1);
    assert_eq!(preview.project_versions_found, 1);
    assert_eq!(preview.tool_runs_found, 1);
    assert_eq!(preview.safe_links, 1);
    assert_eq!(preview.blocked_links, 0);
    assert_eq!(preview.embedded_binary_bytes, 4);

    let report = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.storage_entries_imported, 3);
    assert_eq!(report.indexed_databases_imported, 2);
    assert_eq!(report.indexed_stores_imported, 3);
    assert_eq!(report.tool_runs_imported, 1);
    assert_eq!(report.tool_runs_replayed, 0);
    assert_eq!(report.tool_run_conflicts_preserved, 0);
    assert_eq!(report.blocked_tool_runs, 0);
    assert_eq!(report.projects_imported, 1);
    assert_eq!(report.links_added, 1);
    assert_eq!(report.binary_files_imported, 1);
    assert_eq!(report.binary_bytes_imported, 4);
    assert!(!report.idempotent_replay);

    let replay = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.storage_entries_imported, 0);
    assert_eq!(replay.indexed_databases_imported, 0);
    assert_eq!(replay.indexed_stores_imported, 0);
    assert_eq!(replay.tool_runs_imported, 0);
    assert_eq!(replay.binary_files_imported, 0);
    assert_eq!(fs::read(&source).unwrap(), source_before);

    let link: String = database
        .connection
        .query_row(
            "SELECT draft_id FROM capcut_links WHERE project_id='browser-project-1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(link, "browser-draft-1");
    let imported_file: (String, String, i64) = database.connection.query_row(
        "SELECT sha256,storage_ref,size_bytes FROM browser_import_files WHERE source_fingerprint=?1",
        [&preview.source_fingerprint],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    ).unwrap();
    let expected_digest = Sha256::digest([1_u8, 2, 3, 4])
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(imported_file.0, expected_digest);
    assert_eq!(imported_file.2, 4);
    let media_path = root.join("TrackContent/Desktop").join(imported_file.1);
    assert_eq!(fs::read(media_path).unwrap(), [1_u8, 2, 3, 4]);

    let saved_entry: String = database
        .connection
        .query_row(
            "SELECT value_json FROM browser_storage_entries WHERE storage_kind='indexedDB'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let saved_value: Value = serde_json::from_str(&saved_entry).unwrap();
    assert_eq!(saved_value["data"]["sha256"], expected_digest);
    assert_eq!(saved_value["data"]["$type"], "file");
    assert_eq!(saved_value["data"]["name"], "frame.png");
    assert_eq!(saved_value["data"]["lastModified"], 1_759_320_000_000_i64);
    assert!(saved_value["data"].get("base64").is_none());

    let databases: Vec<(String, i64)> = {
        let mut statement = database.connection.prepare(
            "SELECT database_name,version FROM browser_storage_databases WHERE source_fingerprint=?1 ORDER BY database_name",
        ).unwrap();
        let rows = statement
            .query_map([&preview.source_fingerprint], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        rows.map(|row| row.unwrap()).collect()
    };
    assert_eq!(
        databases,
        vec![
            ("EmptyDatabase".to_owned(), 7),
            ("TrackContent".to_owned(), 4)
        ]
    );
    let stores: Vec<(String, String, i64)> = {
        let mut statement = database.connection.prepare(
            "SELECT store_name,key_path_json,auto_increment FROM browser_storage_stores WHERE source_fingerprint=?1",
        ).unwrap();
        let rows = statement
            .query_map([&preview.source_fingerprint], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        rows.map(|row| row.unwrap()).collect()
    };
    assert_eq!(stores.len(), 3);
    let assets_store = stores.iter().find(|store| store.0 == "assets").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&assets_store.1).unwrap(),
        Value::String("id".to_owned())
    );
    assert_eq!(assets_store.2, 0);
    let compound_store = stores.iter().find(|store| store.0 == "compound").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&compound_store.1).unwrap(),
        serde_json::json!(["tenantId", "assetId"])
    );
    assert_eq!(compound_store.2, 0);
    let generated_store = stores.iter().find(|store| store.0 == "generated").unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&generated_store.1).unwrap(),
        Value::Null
    );
    assert_eq!(generated_store.2, 1);
    let receipt_json: String = database.connection.query_row(
        "SELECT report_json FROM import_receipts WHERE source_kind='browser' AND source_fingerprint=?1",
        [&preview.source_fingerprint],
        |row| row.get(0),
    ).unwrap();
    let receipt: Value = serde_json::from_str(&receipt_json).unwrap();
    assert_eq!(receipt["indexed_databases_imported"], 2);
    assert_eq!(receipt["indexed_stores_imported"], 3);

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
fn browser_import_rollback_removes_only_blobs_created_by_the_failed_run() {
    let root = temporary_root("browser-binary-rollback");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let existing_bytes = [7_u8, 8, 9];
    let new_bytes = [1_u8, 2, 3, 4];
    let mut payload: Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    payload["indexed_db"][0]["stores"][0]["entries"] = serde_json::json!([
        {
            "key":"already-present",
            "value":{"data":{"$type":"blob","mimeType":"image/png","size":3,"base64":"BwgJ"}}
        },
        {
            "key":"created-by-this-run",
            "value":{"data":{"$type":"blob","mimeType":"image/png","size":4,"base64":"AQIDBA=="}}
        },
        {
            "key":"duplicate-of-created-blob",
            "value":{"data":{"$type":"blob","mimeType":"image/png","size":4,"base64":"AQIDBA=="}}
        }
    ]);
    fs::write(&source, serde_json::to_vec(&payload).unwrap()).unwrap();
    let source_hash = Sha256::digest(fs::read(&source).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    let mut database = Database::open_at(&root).unwrap();
    let preview = database.preview_browser_import(&source).unwrap();
    let blob_directory = root
        .join("TrackContent/Desktop/resources/browser-import")
        .join(&preview.source_fingerprint[..16]);
    fs::create_dir_all(&blob_directory).unwrap();
    let existing_sha = Sha256::digest(existing_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let new_sha = Sha256::digest(new_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let existing_blob = blob_directory.join(format!("{existing_sha}.bin"));
    let new_blob = blob_directory.join(format!("{new_sha}.bin"));
    fs::write(&existing_blob, existing_bytes).unwrap();
    database
        .connection
        .execute_batch(
            "CREATE TRIGGER fail_browser_blob_reference
             BEFORE INSERT ON browser_import_files
             BEGIN SELECT RAISE(ABORT, 'forced failure after blob writes'); END;",
        )
        .unwrap();

    let error = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap_err();
    assert!(
        error.contains("forced failure after blob writes"),
        "{error}"
    );
    assert_eq!(fs::read(&existing_blob).unwrap(), existing_bytes);
    assert!(
        !new_blob.exists(),
        "the non-preexisting content-addressed file must be removed after rollback"
    );
    assert_eq!(
        database
            .connection
            .query_row::<i64, _, _>("SELECT COUNT(*) FROM browser_storage_entries", [], |row| {
                row.get(0)
            })
            .unwrap(),
        0,
        "SQLite entries must roll back with the media references"
    );
    assert_eq!(
        database
            .connection
            .query_row::<i64, _, _>("SELECT COUNT(*) FROM browser_import_files", [], |row| row
                .get(0))
            .unwrap(),
        0
    );
    assert_eq!(
        database
            .connection
            .query_row::<i64, _, _>(
                "SELECT COUNT(*) FROM import_receipts WHERE source_kind='browser'",
                [],
                |row| row.get(0)
            )
            .unwrap(),
        0
    );
    assert_eq!(
        Sha256::digest(fs::read(&source).unwrap())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        source_hash,
        "the browser archive remains unchanged"
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_import_backfills_indexed_schema_for_legacy_receipts_without_replaying_data() {
    let root = temporary_root("browser-schema-backfill");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();
    let preview = database.preview_browser_import(&source).unwrap();
    let legacy_report = serde_json::json!({
        "schema_version":1,
        "source_fingerprint":preview.source_fingerprint,
        "storage_entries_imported":3,
        "tool_runs_imported":1,
        "tool_runs_replayed":0,
        "tool_run_conflicts_preserved":0,
        "blocked_tool_runs":0,
        "projects_imported":1,
        "project_revisions_added":0,
        "conflicts_preserved":0,
        "links_added":1,
        "blocked_links":0,
        "binary_files_imported":1,
        "binary_bytes_imported":4,
        "idempotent_replay":false
    });
    database.connection.execute(
        "INSERT INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'browser',?2,?3,?4,1)",
        rusqlite::params![
            format!("browser-{}", preview.source_fingerprint),
            preview.source_fingerprint,
            source.display().to_string(),
            legacy_report.to_string(),
        ],
    ).unwrap();

    let backfill = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(backfill.indexed_databases_imported, 2);
    assert_eq!(backfill.indexed_stores_imported, 3);
    assert_eq!(backfill.storage_entries_imported, 0);
    assert_eq!(backfill.tool_runs_imported, 0);
    assert_eq!(backfill.projects_imported, 0);
    assert_eq!(backfill.binary_files_imported, 0);
    assert!(!backfill.idempotent_replay);
    let storage_entry_count: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM browser_storage_entries", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(storage_entry_count, 0);
    let imported_projects: i64 = database
        .connection
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .unwrap();
    assert_eq!(imported_projects, 0);

    let receipt_json: String = database.connection.query_row(
        "SELECT report_json FROM import_receipts WHERE source_kind='browser' AND source_fingerprint=?1",
        [&preview.source_fingerprint], |row| row.get(0),
    ).unwrap();
    let receipt: Value = serde_json::from_str(&receipt_json).unwrap();
    assert_eq!(receipt["storage_entries_imported"], 3);
    assert_eq!(receipt["indexed_databases_imported"], 2);
    assert_eq!(receipt["indexed_stores_imported"], 3);

    let replay = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.indexed_databases_imported, 0);
    assert_eq!(replay.indexed_stores_imported, 0);
    let receipt_after_replay: String = database.connection.query_row(
        "SELECT report_json FROM import_receipts WHERE source_kind='browser' AND source_fingerprint=?1",
        [&preview.source_fingerprint], |row| row.get(0),
    ).unwrap();
    let receipt_after_replay: Value = serde_json::from_str(&receipt_after_replay).unwrap();
    assert_eq!(receipt_after_replay["indexed_databases_imported"], 2);
    assert_eq!(receipt_after_replay["indexed_stores_imported"], 3);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_import_preserves_project_history_as_non_current_revisions_and_replays_idempotently() {
    let root = temporary_root("d1-history-import");
    fs::create_dir_all(&root).unwrap();
    let source = d1_history_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();

    let preview = database.preview_d1_import(&source).unwrap();
    assert_eq!(preview.history_revisions_found, 2);
    let report = database
        .apply_d1_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.history_revisions_added, 2);
    assert_eq!(report.revisions_added, 2);

    let current: (i64, String) = database
        .connection
        .query_row(
            "SELECT current_revision,source FROM projects WHERE project_id='history-project'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(current, (1, "d1".to_owned()));
    let revisions: Vec<(i64, String, String, String, i64)> = {
        let mut statement = database.connection.prepare(
            "SELECT revision,title,content_json,source,created_at_ms FROM project_revisions WHERE project_id='history-project' ORDER BY revision",
        ).unwrap();
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .unwrap();
        rows.map(|row| row.unwrap()).collect()
    };
    assert_eq!(revisions.len(), 3);
    assert_eq!(revisions[0].1, "Current title");
    assert_eq!(revisions[0].3, "d1");
    assert_eq!(revisions[1].1, "Earlier title");
    assert_eq!(revisions[1].3, "d1-history");
    assert_eq!(
        serde_json::from_str::<Value>(&revisions[1].2).unwrap()["snapshotMarker"],
        "history-2"
    );
    assert_eq!(revisions[1].4, 1_790_589_600_000);
    assert_eq!(revisions[2].1, "Previous title");
    assert_eq!(revisions[2].3, "d1-history");
    assert_eq!(
        serde_json::from_str::<Value>(&revisions[2].2).unwrap()["snapshotMarker"],
        "history-3"
    );

    let replay = database
        .apply_d1_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert!(replay.idempotent_replay);
    assert_eq!(replay.history_revisions_added, 0);
    let history_count: i64 = database.connection.query_row(
        "SELECT COUNT(*) FROM project_revisions WHERE project_id='history-project' AND source='d1-history'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(history_count, 2);

    let source_connection = rusqlite::Connection::open(&source).unwrap();
    source_connection.execute(
        "UPDATE production_document_history SET created_at='2026-09-28T10:00:01.000Z' WHERE owner_user_id='owner-a' AND kind='project' AND document_id='history-project' AND revision=2",
        [],
    ).unwrap();
    drop(source_connection);
    let updated_preview = database.preview_d1_import(&source).unwrap();
    assert_ne!(
        updated_preview.source_fingerprint,
        preview.source_fingerprint
    );
    let updated_report = database
        .apply_d1_import(&source, &updated_preview.source_fingerprint)
        .unwrap();
    assert_eq!(updated_report.history_revisions_added, 1);
    let current_after_update: (i64, String) = database
        .connection
        .query_row(
            "SELECT current_revision,source FROM projects WHERE project_id='history-project'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(current_after_update, (1, "d1".to_owned()));
    let history_count_after_update: i64 = database.connection.query_row(
        "SELECT COUNT(*) FROM project_revisions WHERE project_id='history-project' AND source='d1-history'", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(history_count_after_update, 3);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_import_blocks_conflicting_existing_capcut_link_and_reports_it() {
    let root = temporary_root("d1-capcut-link-conflict");
    fs::create_dir_all(&root).unwrap();
    let source = d1_history_fixture(&root);
    set_d1_current_link(&source, Some("draft-from-d1"));
    let mut database = Database::open_at(&root).unwrap();
    seed_local_project_link(&database, "history-project", "Local title", "draft-local");

    let preview = database.preview_d1_import(&source).unwrap();
    assert_eq!(preview.safe_links, 0);
    assert_eq!(preview.blocked_links, 1);
    assert!(preview.projects[0].link_status.contains("autre draftId"));

    let report = database
        .apply_d1_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.links_added, 0);
    assert_eq!(report.blocked_links, 1);
    let saved_link: (String, String, String) = database.connection.query_row(
        "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id='history-project'",
        [],
        |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)),
    ).unwrap();
    assert_eq!(
        saved_link,
        (
            "draft-local".to_owned(),
            "Local title".to_owned(),
            "Local title".to_owned()
        )
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_import_blocks_same_capcut_draft_when_its_title_differs() {
    let root = temporary_root("d1-capcut-same-draft-title-conflict");
    fs::create_dir_all(&root).unwrap();
    let source = d1_history_fixture(&root);
    set_d1_current_link(&source, Some("draft-local"));
    let mut database = Database::open_at(&root).unwrap();
    seed_local_project_link(&database, "history-project", "Local title", "draft-local");

    let preview = database.preview_d1_import(&source).unwrap();
    assert_eq!(preview.safe_links, 0);
    assert_eq!(preview.blocked_links, 1);
    assert!(
        preview.projects[0]
            .link_status
            .contains("titres de la liaison locale")
    );

    let report = database
        .apply_d1_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.links_added, 0);
    assert_eq!(report.blocked_links, 1);
    let saved_link: (String, String, String) = database.connection.query_row(
        "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id='history-project'",
        [],
        |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)),
    ).unwrap();
    assert_eq!(
        saved_link,
        (
            "draft-local".to_owned(),
            "Local title".to_owned(),
            "Local title".to_owned()
        )
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_import_reports_when_new_title_would_invalidate_local_capcut_link() {
    let root = temporary_root("d1-capcut-title-conflict");
    fs::create_dir_all(&root).unwrap();
    let source = d1_history_fixture(&root);
    let database = Database::open_at(&root).unwrap();
    seed_local_project_link(&database, "history-project", "Local title", "draft-local");

    let preview = database.preview_d1_import(&source).unwrap();
    assert_eq!(preview.blocked_links, 1);
    assert!(
        preview.projects[0]
            .link_status
            .contains("invaliderait la liaison")
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_import_blocks_every_project_when_the_source_reuses_a_draft_id() {
    let root = temporary_root("d1-shared-source-draft");
    fs::create_dir_all(&root).unwrap();
    let source = d1_history_fixture(&root);
    set_d1_current_link(&source, Some("draft-shared"));
    let source_connection = rusqlite::Connection::open(&source).unwrap();
    let second_project = serde_json::json!({
        "projectId":"second-history-project",
        "title":"Other title",
        "revision":1,
        "capcutDrafts":[{"draftId":"draft-shared","label":"Other title"}],
        "media":[]
    });
    source_connection.execute(
        "INSERT INTO content_production_projects VALUES('owner-a','second-history-project','Other title',?1)",
        [second_project.to_string()],
    ).unwrap();
    drop(source_connection);
    let mut database = Database::open_at(&root).unwrap();

    let preview = database.preview_d1_import(&source).unwrap();
    assert_eq!(preview.project_count, 2);
    assert_eq!(preview.safe_links, 0);
    assert_eq!(preview.blocked_links, 2);

    let report = database
        .apply_d1_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.blocked_links, 2);
    assert_eq!(report.links_added, 0);
    let linked_projects: i64 = database
        .connection
        .query_row(
            "SELECT COUNT(*) FROM capcut_links WHERE draft_id='draft-shared'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked_projects, 0);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn d1_fingerprint_covers_history_rows_and_owner_columns() {
    let root = temporary_root("d1-history-fingerprint");
    fs::create_dir_all(&root).unwrap();
    let source_path = d1_history_fixture(&root);
    let database = Database::open_at(&root).unwrap();
    let first = database.preview_d1_import(&source_path).unwrap();

    let source = rusqlite::Connection::open(&source_path).unwrap();
    source.execute(
        "UPDATE production_document_history SET created_at='2026-09-28T10:00:01.000Z' WHERE owner_user_id='owner-a' AND kind='project' AND document_id='history-project' AND revision=2",
        [],
    ).unwrap();
    let changed_history = database.preview_d1_import(&source_path).unwrap();
    assert_ne!(changed_history.source_fingerprint, first.source_fingerprint);

    source.execute(
        "UPDATE content_production_projects SET owner_user_id='owner-b' WHERE project_id='history-project'",
        [],
    ).unwrap();
    source.execute(
        "UPDATE production_document_history SET owner_user_id='owner-b' WHERE owner_user_id='owner-a' AND kind='project' AND document_id='history-project'",
        [],
    ).unwrap();
    let changed_owner = database.preview_d1_import(&source_path).unwrap();
    assert_ne!(
        changed_owner.source_fingerprint,
        changed_history.source_fingerprint
    );

    drop(source);
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_import_recognizes_identical_run_across_distinct_archives_as_replay() {
    let root = temporary_root("browser-run-replay");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();
    let first_preview = database.preview_browser_import(&source).unwrap();
    database
        .apply_browser_import(&source, &first_preview.source_fingerprint)
        .unwrap();

    replace_browser_archive_run(
        &source,
        "2026-09-30T13:00:00.000Z",
        browser_tool_run("completed", "capture-1", "2026-09-30T12:00:02.000Z"),
    );
    let second_preview = database.preview_browser_import(&source).unwrap();
    assert_ne!(
        second_preview.source_fingerprint,
        first_preview.source_fingerprint
    );
    let replay = database
        .apply_browser_import(&source, &second_preview.source_fingerprint)
        .unwrap();
    assert_eq!(replay.tool_runs_imported, 0);
    assert_eq!(replay.tool_runs_replayed, 1);
    assert_eq!(replay.tool_run_conflicts_preserved, 0);
    assert_eq!(replay.blocked_tool_runs, 0);

    let operations = database.list_operations("browser-project-1").unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(
        operations[0].outputs["_browser_import"]["previous_versions"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        operations[0].outputs["_browser_import"]["current_run"],
        browser_tool_run("completed", "capture-1", "2026-09-30T12:00:02.000Z")
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_import_keeps_updated_run_as_current_and_preserves_prior_version() {
    let root = temporary_root("browser-run-version");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();
    let first_preview = database.preview_browser_import(&source).unwrap();
    database
        .apply_browser_import(&source, &first_preview.source_fingerprint)
        .unwrap();
    let previous_run = browser_tool_run("completed", "capture-1", "2026-09-30T12:00:02.000Z");
    let latest_run = browser_tool_run("failed", "capture-2", "2026-09-30T12:00:05.000Z");

    replace_browser_archive_run(&source, "2026-09-30T13:00:00.000Z", latest_run.clone());
    let latest_preview = database.preview_browser_import(&source).unwrap();
    assert_ne!(
        latest_preview.source_fingerprint,
        first_preview.source_fingerprint
    );
    let updated = database
        .apply_browser_import(&source, &latest_preview.source_fingerprint)
        .unwrap();
    assert_eq!(updated.tool_runs_imported, 1);
    assert_eq!(updated.tool_runs_replayed, 0);
    assert_eq!(updated.tool_run_conflicts_preserved, 1);
    assert_eq!(updated.blocked_tool_runs, 0);

    let operations = database.list_operations("browser-project-1").unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].status, "failed");
    assert_eq!(operations[0].outputs["output_ids"][0], "capture-2");
    assert_eq!(
        operations[0].outputs["_browser_import"]["current_run"],
        latest_run
    );
    let previous_versions = operations[0].outputs["_browser_import"]["previous_versions"]
        .as_array()
        .unwrap();
    assert_eq!(previous_versions.len(), 1);
    assert_eq!(previous_versions[0]["run"], previous_run);

    replace_browser_archive_run(
        &source,
        "2026-09-30T14:00:00.000Z",
        browser_tool_run("completed", "capture-1", "2026-09-30T12:00:02.000Z"),
    );
    let old_version_preview = database.preview_browser_import(&source).unwrap();
    let old_version_replay = database
        .apply_browser_import(&source, &old_version_preview.source_fingerprint)
        .unwrap();
    assert_eq!(old_version_replay.tool_runs_imported, 0);
    assert_eq!(old_version_replay.tool_runs_replayed, 1);
    assert_eq!(old_version_replay.tool_run_conflicts_preserved, 0);
    let still_current = database.list_operations("browser-project-1").unwrap();
    assert_eq!(still_current[0].status, "failed");
    assert_eq!(
        still_current[0].outputs["_browser_import"]["current_run"],
        latest_run
    );
    assert_eq!(
        still_current[0].outputs["_browser_import"]["previous_versions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let unseen_older_run =
        browser_tool_run("completed", "capture-stale", "2026-09-30T12:00:04.000Z");
    replace_browser_archive_run(
        &source,
        "2026-09-30T15:00:00.000Z",
        unseen_older_run.clone(),
    );
    let stale_preview = database.preview_browser_import(&source).unwrap();
    let stale_conflict = database
        .apply_browser_import(&source, &stale_preview.source_fingerprint)
        .unwrap();
    assert_eq!(stale_conflict.tool_runs_imported, 1);
    assert_eq!(stale_conflict.tool_run_conflicts_preserved, 1);
    assert_eq!(stale_conflict.blocked_tool_runs, 0);
    let after_stale_conflict = database.list_operations("browser-project-1").unwrap();
    assert_eq!(after_stale_conflict[0].status, "failed");
    assert_eq!(
        after_stale_conflict[0].outputs["output_ids"][0],
        "capture-2"
    );
    assert_eq!(
        after_stale_conflict[0].outputs["_browser_import"]["current_run"],
        latest_run
    );
    let previous_versions = after_stale_conflict[0].outputs["_browser_import"]["previous_versions"]
        .as_array()
        .unwrap();
    assert_eq!(previous_versions.len(), 2);
    assert_eq!(previous_versions[1]["run"], unseen_older_run);
    assert_eq!(
        previous_versions[1]["resolution"],
        "older-or-ambiguous-updatedAt"
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn browser_import_keeps_current_run_when_its_updated_at_is_ambiguous() {
    let root = temporary_root("browser-run-ambiguous-date");
    fs::create_dir_all(&root).unwrap();
    let source = archive_fixture(&root);
    let mut database = Database::open_at(&root).unwrap();
    let ambiguous_current =
        browser_tool_run("completed", "capture-current", "2026-09-30T12:00:02+00:00");
    replace_browser_archive_run(
        &source,
        "2026-09-30T12:30:00.000Z",
        ambiguous_current.clone(),
    );
    let first_preview = database.preview_browser_import(&source).unwrap();
    let first_import = database
        .apply_browser_import(&source, &first_preview.source_fingerprint)
        .unwrap();
    assert_eq!(first_import.tool_runs_imported, 1);

    let valid_incoming = browser_tool_run("failed", "capture-newer", "2026-09-30T12:00:05.000Z");
    replace_browser_archive_run(&source, "2026-09-30T13:00:00.000Z", valid_incoming.clone());
    let second_preview = database.preview_browser_import(&source).unwrap();
    let conflict = database
        .apply_browser_import(&source, &second_preview.source_fingerprint)
        .unwrap();
    assert_eq!(conflict.tool_runs_imported, 1);
    assert_eq!(conflict.tool_run_conflicts_preserved, 1);
    assert_eq!(conflict.blocked_tool_runs, 0);

    let operations = database.list_operations("browser-project-1").unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].status, "completed");
    assert_eq!(operations[0].outputs["output_ids"][0], "capture-current");
    assert_eq!(
        operations[0].outputs["_browser_import"]["current_run"],
        ambiguous_current
    );
    let versions = operations[0].outputs["_browser_import"]["previous_versions"]
        .as_array()
        .unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["run"], valid_incoming);
    assert_eq!(versions[0]["resolution"], "older-or-ambiguous-updatedAt");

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
    let report = database
        .apply_browser_import(&source, &preview.source_fingerprint)
        .unwrap();
    assert_eq!(report.conflicts_preserved, 1);
    assert_eq!(report.project_revisions_added, 1);
    let current: (i64, String) = database
        .connection
        .query_row(
            "SELECT current_revision,source FROM projects WHERE project_id='browser-project-1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(current, (1, "d1".to_owned()));
    let browser_revision: String = database.connection.query_row(
        "SELECT source FROM project_revisions WHERE project_id='browser-project-1' AND revision=2", [], |row| row.get(0),
    ).unwrap();
    assert_eq!(browser_revision, "browser");

    drop(database);
    fs::remove_dir_all(root).unwrap();
}
