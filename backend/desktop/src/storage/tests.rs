use super::*;

#[test]
fn opening_database_rejects_a_future_schema_without_mutating_it() {
    let root = std::env::temp_dir().join(format!(
        "track-content-schema-version-test-{}",
        uuid::Uuid::new_v4()
    ));
    let data_dir = root.join("TrackContent").join("Desktop");
    fs::create_dir_all(&data_dir).unwrap();
    let database_path = data_dir.join("track-content.db");
    let connection = Connection::open(&database_path).unwrap();
    connection
        .pragma_update(None, "journal_mode", "DELETE")
        .unwrap();
    connection
        .execute_batch(
            "CREATE TABLE future_schema_sentinel(value TEXT NOT NULL);
             INSERT INTO future_schema_sentinel(value) VALUES ('preserve me');",
        )
        .unwrap();
    let future_version = CURRENT_SCHEMA_VERSION + 1;
    connection
        .pragma_update(None, "user_version", future_version)
        .unwrap();
    drop(connection);

    let error = Database::open_at(&root)
        .err()
        .expect("future schema must be rejected");
    assert!(error.contains(&format!("version du schéma local ({future_version})")));

    let connection = Connection::open(&database_path).unwrap();
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let journal_mode: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    let sentinel: String = connection
        .query_row("SELECT value FROM future_schema_sentinel", [], |row| {
            row.get(0)
        })
        .unwrap();
    let runs_table_count: i64 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='runs'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, future_version);
    assert_eq!(journal_mode, "delete");
    assert_eq!(sentinel, "preserve me");
    assert_eq!(runs_table_count, 0);
    drop(connection);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn design_frame_duration_migration_preserves_legacy_rows_as_unassigned() {
    let root = std::env::temp_dir().join(format!(
        "track-content-design-duration-migration-{}",
        uuid::Uuid::new_v4()
    ));
    let data_dir = root.join("TrackContent").join("Desktop");
    fs::create_dir_all(&data_dir).unwrap();
    let database_path = data_dir.join("track-content.db");
    {
        let connection = Connection::open(&database_path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE studio_design_frames (
                   frame_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   scene_id TEXT NOT NULL,
                   sequence INTEGER NOT NULL CHECK(sequence > 0),
                   created_at_ms INTEGER NOT NULL,
                   UNIQUE(scene_id,sequence)
                 );
                 CREATE TABLE studio_compositions (
                   composition_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE studio_script_visual_transfers (
                   operation_id TEXT NOT NULL,
                   project_id TEXT NOT NULL,
                   document_id TEXT NOT NULL,
                   committed_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE studio_script_visual_transfer_operations (
                   operation_id TEXT NOT NULL,
                   project_id TEXT NOT NULL,
                   document_id TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL
                 );
                 INSERT INTO studio_design_frames(frame_id,project_id,scene_id,sequence,created_at_ms)
                   VALUES('legacy-frame','legacy-project','legacy-scene',1,1);
                 PRAGMA user_version = 12;",
            )
            .unwrap();
    }

    let database = Database::open_at(&root).unwrap();
    let version: i64 = database
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let legacy_duration: Option<i64> = database
        .connection
        .query_row(
            "SELECT duration_us FROM studio_design_frames WHERE frame_id='legacy-frame'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    assert_eq!(legacy_duration, None);
    let legacy_clip_id: Option<String> = database
        .connection
        .query_row(
            "SELECT clip_id FROM studio_design_frames WHERE frame_id='legacy-frame'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(legacy_clip_id, None);

    database
        .connection
        .execute(
            "UPDATE studio_design_frames SET duration_us=?1 WHERE frame_id='legacy-frame'",
            [10_000_i64],
        )
        .unwrap();
    for invalid_duration in [9_999_i64, 21_600_000_001_i64] {
        assert!(database
            .connection
            .execute(
                "UPDATE studio_design_frames SET duration_us=?1 WHERE frame_id='legacy-frame'",
                [invalid_duration],
            )
            .is_err());
    }
    database
        .connection
        .execute(
            "UPDATE studio_design_frames SET duration_us=NULL WHERE frame_id='legacy-frame'",
            [],
        )
        .unwrap();
    drop(database);
}

#[test]
fn quiz_fixture_project_record_keeps_the_canonical_title() {
    let root = std::env::temp_dir().join(format!(
        "track-content-project-record-title-test-{}",
        uuid::Uuid::new_v4()
    ));
    let database = Database::open_at(&root).unwrap();
    database
        .ensure_project_record_with_title("quiz-fixture-project", "Cas pratique Quiz Ghana")
        .unwrap();
    database
        .ensure_project_record_with_title("quiz-fixture-project", "Autre titre")
        .unwrap();
    let title = database
        .connection
        .query_row(
            "SELECT title FROM projects WHERE project_id='quiz-fixture-project'",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap();
    assert_eq!(title, "Cas pratique Quiz Ghana");
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_quiz_test_project_stays_blocked_and_unverified_in_the_cache() {
    let root = std::env::temp_dir().join(format!(
        "track-content-quiz-project-cache-test-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    let project = ProjectRegistryProjection {
        folder_id: "00000001".to_owned(),
        project_id: "quiz-fixture-project".to_owned(),
        title: "Cas pratique Quiz Ghana".to_owned(),
        draft_id: None,
        archived: false,
        link_status: "unverified".to_owned(),
        observed_capcut_title: None,
        link_issue: None,
    };
    let fingerprint = "a".repeat(64);
    database
        .ensure_local_quiz_test_project_registry(&project, &fingerprint)
        .unwrap();

    let cached = database.list_project_registry(false).unwrap();
    assert_eq!(cached.len(), 1);
    assert_eq!(cached[0].project_id, project.project_id);
    assert_eq!(cached[0].link_status, "blocked");
    assert!(
        cached[0]
            .link_issue
            .as_deref()
            .unwrap()
            .contains("Profil de test local temporaire")
    );
    assert_eq!(database.list_projects().unwrap()[0].title, project.title);
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn studio_script_visual_agent_imports_migration_creates_table_and_index() {
    let root = std::env::temp_dir().join(format!(
        "track-content-script-visual-agent-import-schema-{}",
        uuid::Uuid::new_v4()
    ));
    let database_path = root
        .join("TrackContent")
        .join("Desktop")
        .join("track-content.db");

    drop(Database::open_at(&root).unwrap());
    let connection = Connection::open(&database_path).unwrap();
    connection
        .execute_batch(
            "DROP INDEX IF EXISTS studio_script_visual_agent_imports_document;
             DROP TABLE studio_script_visual_agent_imports;
             PRAGMA user_version = 14;",
        )
        .unwrap();
    drop(connection);

    let database = Database::open_at(&root).unwrap();
    let version: i64 = database
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let columns = {
        let mut statement = database
            .connection
            .prepare("PRAGMA table_info(studio_script_visual_agent_imports)")
            .unwrap();
        statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    let document_index_count: i64 = database
        .connection
        .query_row(
            "SELECT count(*) FROM sqlite_master
             WHERE type='index' AND name='studio_script_visual_agent_imports_document'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let cursor_index_count: i64 = database
        .connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='index' AND name IN (
               'studio_compositions_created_cursor',
               'studio_script_visual_transfers_cursor',
               'studio_script_visual_operations_cursor'
             )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    assert_eq!(
        columns,
        vec![
            "project_id".to_owned(),
            "request_id".to_owned(),
            "request_sha256".to_owned(),
            "document_id".to_owned(),
            "resulting_revision".to_owned(),
            "committed_at_ms".to_owned(),
        ]
    );
    assert_eq!(document_index_count, 1);
    assert_eq!(cursor_index_count, 3);
    drop(database);

    let reopened = Database::open_at(&root).unwrap();
    let reopened_version: i64 = reopened
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(reopened_version, CURRENT_SCHEMA_VERSION);
    drop(reopened);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_media_probe_cache_migration_creates_table_and_preserves_existing_rows() {
    let root = std::env::temp_dir().join(format!(
        "track-content-local-media-cache-schema-{}",
        uuid::Uuid::new_v4()
    ));
    let database_path = root
        .join("TrackContent")
        .join("Desktop")
        .join("track-content.db");

    drop(Database::open_at(&root).unwrap());
    let connection = Connection::open(&database_path).unwrap();
    connection
        .execute_batch(
            "DROP TABLE local_media_probe_cache;
             PRAGMA user_version = 16;
             CREATE TABLE migration_sentinel(value TEXT NOT NULL);
             INSERT INTO migration_sentinel(value) VALUES ('preserve me');",
        )
        .unwrap();
    drop(connection);

    let database = Database::open_at(&root).unwrap();
    let version: i64 = database
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let columns = {
        let mut statement = database
            .connection
            .prepare("PRAGMA table_info(local_media_probe_cache)")
            .unwrap();
        statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    let sentinel: String = database
        .connection
        .query_row("SELECT value FROM migration_sentinel", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(version, CURRENT_SCHEMA_VERSION);
    assert_eq!(
        columns,
        vec![
            "canonical_path".to_owned(),
            "byte_len".to_owned(),
            "modified_key".to_owned(),
            "extension".to_owned(),
            "kind".to_owned(),
            "media_sha256".to_owned(),
            "duration_us".to_owned(),
            "width".to_owned(),
            "height".to_owned(),
            "fps_num".to_owned(),
            "fps_den".to_owned(),
            "updated_at_ms".to_owned(),
        ]
    );
    assert_eq!(sentinel, "preserve me");
    drop(database);

    let reopened = Database::open_at(&root).unwrap();
    let reopened_version: i64 = reopened
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(reopened_version, CURRENT_SCHEMA_VERSION);
    drop(reopened);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_media_probe_cache_hits_only_the_same_size_and_modification_key() {
    let root = std::env::temp_dir().join(format!(
        "track-content-local-media-cache-probe-{}",
        uuid::Uuid::new_v4()
    ));
    let database = Database::open_at(&root).unwrap();
    let path = "c:\\medias\\12\\01_sources\\b-roll\\clip.mp4";
    let entry = CachedLocalMediaProbe {
        canonical_path: path.to_owned(),
        byte_len: 42,
        modified_key: "1700000000:5".to_owned(),
        extension: "mp4".to_owned(),
        kind: "video".to_owned(),
        media_sha256: "a".repeat(64),
        duration_us: 1_500_000,
        width: 1920,
        height: 1080,
        fps_num: 30,
        fps_den: 1,
    };

    assert_eq!(
        database
            .get_local_media_probe_cache(path, 42, "1700000000:5")
            .unwrap(),
        None
    );
    database.upsert_local_media_probe_cache(&entry, 1).unwrap();
    assert_eq!(
        database
            .get_local_media_probe_cache(path, 42, "1700000000:5")
            .unwrap(),
        Some(entry.clone())
    );
    assert_eq!(
        database
            .get_local_media_probe_cache(path, 43, "1700000000:5")
            .unwrap(),
        None
    );
    assert_eq!(
        database
            .get_local_media_probe_cache(path, 42, "1700000000:6")
            .unwrap(),
        None
    );

    let updated = CachedLocalMediaProbe {
        byte_len: 43,
        modified_key: "1700000009:1".to_owned(),
        ..entry.clone()
    };
    database
        .upsert_local_media_probe_cache(&updated, 2)
        .unwrap();
    assert_eq!(
        database
            .get_local_media_probe_cache(path, 42, "1700000000:5")
            .unwrap(),
        None
    );
    assert_eq!(
        database
            .get_local_media_probe_cache(path, 43, "1700000009:1")
            .unwrap(),
        Some(updated)
    );
    let rows: i64 = database
        .connection
        .query_row("SELECT count(*) FROM local_media_probe_cache", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 1);
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn registry_only_site_results_are_saved_in_the_durable_job_receipt() {
    let root = std::env::temp_dir().join(format!(
        "track-content-site-registry-receipt-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
         VALUES('00000009','canonical-only-project','Fixture',NULL,0,'verified','fixture',1)",
        [],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,created_at_ms,updated_at_ms)
         VALUES('site-job','site-request','canonical-only-project','pixabay','media.download','{}','running',1,1)",
        [],
    ).unwrap();

    let operation = OperationRecord {
        operation_id: "site-operation".to_owned(),
        project_id: "canonical-only-project".to_owned(),
        draft_id: None,
        tool_id: "sites".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"provider":"pixabay"}),
        inputs: serde_json::json!({"media_id":"video-1"}),
        outputs: serde_json::json!({"path":"C:/fixture/video.mp4"}),
        error: None,
        created_at_ms: 1,
        started_at_ms: Some(2),
        completed_at_ms: Some(3),
        duration_ms: Some(1),
    };
    let artifact = ArtifactRecord {
        artifact_id: "site-artifact".to_owned(),
        project_id: "canonical-only-project".to_owned(),
        tool_id: "sites".to_owned(),
        kind: "video".to_owned(),
        name: "pixabay-video-1.mp4".to_owned(),
        mime_type: "video/mp4".to_owned(),
        storage_ref: "C:/fixture/video.mp4".to_owned(),
        sha256: "abc123".to_owned(),
        prompt: None,
        metadata: serde_json::json!({"provider":"pixabay"}),
        created_at_ms: 3,
        updated_at_ms: 3,
    };
    let outputs = serde_json::json!({
        "request_id":"site-request",
        "path":"C:/fixture/video.mp4",
        "sha256":"abc123"
    });

    database
        .finish_site_job(
            "site-job",
            &operation,
            &[artifact],
            &outputs,
            "completed",
            "Fichier original vérifié.",
            None,
        )
        .unwrap();

    let (status, message, saved_outputs): (String, String, String) = database
        .connection
        .query_row(
            "SELECT status,status_message,outputs_json FROM site_jobs WHERE job_id='site-job'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    let saved_outputs: Value = serde_json::from_str(&saved_outputs).unwrap();
    assert_eq!(status, "completed");
    assert!(message.contains("reçu durable"));
    assert_eq!(saved_outputs["path"], "C:/fixture/video.mp4");
    assert_eq!(
        saved_outputs["site_artifacts"][0]["artifact_id"],
        "site-artifact"
    );
    assert_eq!(saved_outputs["site_artifacts"][0]["sha256"], "abc123");
    assert_eq!(
        database
            .connection
            .query_row("SELECT COUNT(*) FROM operations", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        database
            .connection
            .query_row("SELECT COUNT(*) FROM artifacts", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

fn create_migration_fixture(path: &Path, marker: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE migration_marker(value TEXT NOT NULL); INSERT INTO migration_marker VALUES ('fixture');",
        )
        .unwrap();
    connection
        .execute("UPDATE migration_marker SET value = ?1", [marker])
        .unwrap();
}

fn migration_fixture_marker(path: &Path) -> String {
    Connection::open(path)
        .unwrap()
        .query_row("SELECT value FROM migration_marker", [], |row| row.get(0))
        .unwrap()
}

fn assert_no_migration_temporaries(directory: &Path) {
    assert!(
        fs::read_dir(directory).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("migration-")),
        "la copie temporaire de migration doit être nettoyée"
    );
}

#[test]
fn migration_keeps_primary_error_and_reports_failed_temporary_cleanup() {
    let temporary = Path::new("migration-copy.db");
    let error = migrate_with_temporary_cleanup(
        temporary,
        || Err("erreur primaire de migration".to_owned()),
        |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "accès refusé",
            ))
        },
        |_| {},
    )
    .unwrap_err();

    assert!(error.contains("erreur primaire de migration"));
    assert!(error.contains("migration-copy.db"));
    assert!(error.contains("accès refusé"));
}

#[test]
fn successful_migration_reports_when_temporary_cleanup_fails() {
    let temporary = Path::new("migration-copy.db");
    let mut migration_succeeded = false;
    let mut warning = None;
    let result = migrate_with_temporary_cleanup(
        temporary,
        || {
            migration_succeeded = true;
            Ok(())
        },
        |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "copie verrouillée",
            ))
        },
        |message| warning = Some(message.to_owned()),
    );

    assert!(migration_succeeded);
    assert_eq!(result, Ok(()));
    let warning = warning.expect("cleanup warning must be reported");
    assert!(warning.contains("base de destination est publiée ou déjà présente"));
    assert!(warning.contains("migration-copy.db reste présente"));
    assert!(warning.contains("copie verrouillée"));
}

#[test]
fn missing_temporary_file_counts_as_successful_cleanup() {
    let temporary = Path::new("migration-copy.db");
    let result = migrate_with_temporary_cleanup(
        temporary,
        || Ok(()),
        |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "déjà supprimé",
            ))
        },
        |_| panic!("NotFound must not produce a cleanup warning"),
    );

    assert_eq!(result, Ok(()));
}

#[test]
fn recovery_leaves_a_run_untouched_when_process_state_is_unknown() {
    let root = std::env::temp_dir().join(format!(
        "track-content-recovery-probe-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database
        .connection
        .execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)",
            [],
        )
        .unwrap();
    for (run_id, pid) in [("worker-run-a", 4242), ("worker-run-b", 4343)] {
        let mut plan = test_run_plan(run_id, Some("project-a"), "Projet A");
        plan.status = "running_checks".to_owned();
        plan.worker_pid = Some(pid);
        database.save_plan(&plan).unwrap();
    }

    let error = database
        .recover_interrupted_with(|pid| match pid {
            4242 => Ok(false),
            4343 => Err("injected process probe failure".to_owned()),
            other => panic!("unexpected process id {other}"),
        })
        .unwrap_err();

    assert!(error.contains("injected process probe failure"));
    let states = {
        let mut statement = database
            .connection
            .prepare("SELECT status,worker_pid FROM runs ORDER BY run_id")
            .unwrap();
        statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?))
            })
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    };
    assert_eq!(
        states,
        [
            ("running_checks".to_owned(), Some(4242)),
            ("running_checks".to_owned(), Some(4343)),
        ]
    );

    drop(database);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn recovery_fails_closed_for_a_running_run_without_worker_pid() {
    let root = std::env::temp_dir().join(format!(
        "track-content-recovery-missing-pid-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database
        .connection
        .execute(
            "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)",
            [],
        )
        .unwrap();
    let mut plan = test_run_plan("worker-run", Some("project-a"), "Projet A");
    plan.status = "running_checks".to_owned();
    database.save_plan(&plan).unwrap();

    let error = database
        .recover_interrupted_with(|_| Err("probe must not run without a PID".to_owned()))
        .unwrap_err();

    assert!(error.contains("worker-run"));
    assert!(error.contains("aucun PID"));
    let (status, worker_pid): (String, Option<i64>) = database
        .connection
        .query_row(
            "SELECT status,worker_pid FROM runs WHERE run_id='worker-run'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(status, "running_checks");
    assert_eq!(worker_pid, None);

    drop(database);
    let _ = fs::remove_dir_all(root);
}

#[cfg(windows)]
#[test]
fn windows_process_probe_distinguishes_running_and_missing_pids() {
    assert_eq!(process_is_running(std::process::id()), Ok(true));
    assert_eq!(process_is_running(u32::MAX), Ok(false));
    assert!(process_is_running(0).is_err());
}

#[cfg(windows)]
#[test]
fn windows_process_open_errors_fail_closed_except_for_missing_pids() {
    assert_eq!(
        windows_process::process_open_failure(
            4242,
            std::io::Error::from_raw_os_error(windows_process::ERROR_INVALID_PARAMETER),
        ),
        Ok(false)
    );

    let denied =
        windows_process::process_open_failure(4242, std::io::Error::from_raw_os_error(5))
            .unwrap_err();
    assert!(denied.contains("4242"));
    assert!(denied.contains("5"));
}

#[cfg(windows)]
#[test]
fn windows_process_wait_reports_active_finished_and_unknown_states() {
    assert_eq!(
        windows_process::process_wait_result(4242, Ok(windows_process::WAIT_OBJECT_0)),
        Ok(false)
    );
    assert_eq!(
        windows_process::process_wait_result(4242, Ok(windows_process::WAIT_TIMEOUT)),
        Ok(true)
    );
    assert!(
        windows_process::process_wait_result(
            4242,
            Err(std::io::Error::other("injected wait failure")),
        )
        .unwrap_err()
        .contains("injected wait failure")
    );
    assert!(windows_process::process_wait_result(4242, Ok(0x55)).is_err());
}

fn test_run_plan(run_id: &str, project_id: Option<&str>, project_title: &str) -> RunPlan {
    RunPlan {
        run_id: run_id.to_owned(),
        project_id: project_id.map(str::to_owned),
        project_title: project_title.to_owned(),
        recipe_id: "test-recipe".to_owned(),
        recipe_version: 1,
        content_family: "test".to_owned(),
        production_approach: "test".to_owned(),
        media_mode: Default::default(),
        brief: "test".to_owned(),
        inputs: std::collections::BTreeMap::new(),
        tasks: Vec::new(),
        status: "plan_ready".to_owned(),
        created_at_ms: 1,
        worker_pid: None,
    }
}

#[test]
fn project_bound_plans_migrate_without_guessing_legacy_project_ids() {
    let root = std::env::temp_dir().join(format!(
        "track-content-run-project-migration-{}",
        uuid::Uuid::new_v4()
    ));
    let database_path = root
        .join("TrackContent")
        .join("Desktop")
        .join("track-content.db");
    fs::create_dir_all(database_path.parent().unwrap()).unwrap();
    let legacy = Connection::open(&database_path).unwrap();
    legacy
        .execute_batch(
            "CREATE TABLE runs (
               run_id TEXT PRIMARY KEY,
               project_title TEXT NOT NULL,
               recipe_id TEXT NOT NULL,
               recipe_version INTEGER NOT NULL,
               status TEXT NOT NULL,
               created_at_ms INTEGER NOT NULL,
               worker_pid INTEGER,
               plan_json TEXT NOT NULL
             );",
        )
        .unwrap();
    let mut legacy_plan = test_run_plan("legacy-run", None, "Projet A");
    legacy_plan.status = "running_checks".to_owned();
    let legacy_json = serde_json::to_string(&legacy_plan).unwrap();
    legacy.execute(
        "INSERT INTO runs(run_id,project_title,recipe_id,recipe_version,status,created_at_ms,worker_pid,plan_json)
         VALUES(?1,?2,?3,?4,?5,?6,NULL,?7)",
        params![legacy_plan.run_id, legacy_plan.project_title, legacy_plan.recipe_id, legacy_plan.recipe_version, legacy_plan.status, legacy_plan.created_at_ms, legacy_json],
    ).unwrap();
    let mut legacy_ready_plan = test_run_plan("legacy-ready-run", None, "Projet A");
    legacy_ready_plan.created_at_ms = 2;
    let legacy_ready_json = serde_json::to_string(&legacy_ready_plan).unwrap();
    legacy.execute(
        "INSERT INTO runs(run_id,project_title,recipe_id,recipe_version,status,created_at_ms,worker_pid,plan_json)
         VALUES(?1,?2,?3,?4,?5,?6,NULL,?7)",
        params![legacy_ready_plan.run_id, legacy_ready_plan.project_title, legacy_ready_plan.recipe_id, legacy_ready_plan.recipe_version, legacy_ready_plan.status, legacy_ready_plan.created_at_ms, legacy_ready_json],
    ).unwrap();
    drop(legacy);

    let mut database = Database::open_at(&root).unwrap();
    let version: i64 = database
        .connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap();
    assert!(
        version >= 5,
        "La migration de liaison projet (v5) doit être appliquée."
    );
    let historical = database.load_plan("legacy-run").unwrap();
    assert_eq!(historical.project_id, None);
    assert!(
        database
            .claim_run("legacy-run", std::process::id())
            .unwrap_err()
            .contains("déjà en cours")
    );
    let legacy_ready = database.load_plan("legacy-ready-run").unwrap();
    assert_eq!(legacy_ready.project_id, None);
    assert!(
        database
            .claim_run("legacy-ready-run", std::process::id())
            .unwrap_err()
            .contains("sans projectId")
    );
    assert_eq!(
        database.load_plan("legacy-ready-run").unwrap().status,
        "plan_ready"
    );
    let history = database.recent_runs().unwrap();
    assert_eq!(history.len(), 2);
    assert!(history.iter().all(|run| run.project_id.is_none()));
    assert_eq!(database.recover_interrupted().unwrap(), 0);
    assert_eq!(
        database.load_plan("legacy-run").unwrap().status,
        "running_checks"
    );
    let new_unbound_plan = test_run_plan("new-unbound-run", None, "Projet A");
    assert!(
        database
            .save_plan(&new_unbound_plan)
            .unwrap_err()
            .contains("project_id est obligatoire")
    );

    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)",
        [],
    ).unwrap();
    let invalid_title = test_run_plan("invalid-title-run", Some("project-a"), "Projet A bis");
    assert!(
        database
            .save_plan(&invalid_title)
            .unwrap_err()
            .contains("exactement")
    );
    let mut bound_plan = test_run_plan("bound-run", Some("project-a"), "Projet A");
    bound_plan.created_at_ms = 3;
    database.save_plan(&bound_plan).unwrap();
    database.validate_plan_project(&bound_plan).unwrap();
    let saved = database.load_plan("bound-run").unwrap();
    assert_eq!(saved.project_id.as_deref(), Some("project-a"));
    assert_eq!(
        database.recent_runs().unwrap()[0].project_id.as_deref(),
        Some("project-a")
    );

    let mut reassigned = bound_plan;
    reassigned.project_id = Some("another-project".to_owned());
    assert!(
        database
            .save_progress(&reassigned)
            .unwrap_err()
            .contains("ne correspond pas")
    );
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn copies_prototype_database_to_desktop_and_keeps_source() {
    let root =
        std::env::temp_dir().join(format!("track-content-migration-{}", uuid::Uuid::new_v4()));
    let legacy_dir = root.join("TrackContent").join("NativePrototype");
    fs::create_dir_all(&legacy_dir).unwrap();
    let legacy_path = legacy_dir.join("track-content.db");
    let source = Connection::open(&legacy_path).unwrap();
    source.execute_batch("CREATE TABLE migration_marker(value TEXT NOT NULL); INSERT INTO migration_marker VALUES ('copied');").unwrap();
    drop(source);

    let database = Database::open_at(&root).unwrap();
    let marker: String = database
        .connection
        .query_row("SELECT value FROM migration_marker", [], |row| row.get(0))
        .unwrap();
    assert_eq!(marker, "copied");
    assert!(
        root.join("TrackContent")
            .join("Desktop")
            .join("track-content.db")
            .is_file()
    );
    let desktop_dir = root.join("TrackContent").join("Desktop");
    assert!(
        fs::read_dir(&desktop_dir).unwrap().all(|entry| !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("migration-")),
        "la copie temporaire de migration doit être nettoyée après publication"
    );
    assert!(
        legacy_path.is_file(),
        "la base source doit rester présente après l’import"
    );
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn migrates_local_app_data_prototype_to_an_injected_profile_root() {
    let root = std::env::temp_dir().join(format!(
        "track-content-prototype-profile-migration-{}",
        uuid::Uuid::new_v4()
    ));
    let local_app_data = root.join("LocalAppData");
    let destination =
        root.join("UserProfile/.track-content/TrackContent/Desktop/track-content.db");
    let prototype = local_app_data.join("TrackContent/NativePrototype/track-content.db");
    create_migration_fixture(&prototype, "prototype");

    migrate_legacy_local_app_data_database(&destination, Some(&local_app_data)).unwrap();

    assert_eq!(migration_fixture_marker(&destination), "prototype");
    assert!(prototype.is_file(), "la base source doit rester présente");
    assert_no_migration_temporaries(destination.parent().unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn prefers_the_existing_desktop_database_over_the_older_prototype() {
    let root = std::env::temp_dir().join(format!(
        "track-content-profile-migration-priority-{}",
        uuid::Uuid::new_v4()
    ));
    let local_app_data = root.join("LocalAppData");
    let destination =
        root.join("UserProfile/.track-content/TrackContent/Desktop/track-content.db");
    let desktop = local_app_data.join("TrackContent/Desktop/track-content.db");
    let prototype = local_app_data.join("TrackContent/NativePrototype/track-content.db");
    create_migration_fixture(&desktop, "desktop");
    create_migration_fixture(&prototype, "prototype");

    migrate_legacy_local_app_data_database(&destination, Some(&local_app_data)).unwrap();

    assert_eq!(migration_fixture_marker(&destination), "desktop");
    assert!(desktop.is_file());
    assert!(prototype.is_file());
    assert_no_migration_temporaries(destination.parent().unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn keeps_the_current_database_and_does_not_touch_legacy_sources() {
    let root = std::env::temp_dir().join(format!(
        "track-content-profile-migration-current-{}",
        uuid::Uuid::new_v4()
    ));
    let local_app_data = root.join("LocalAppData");
    let destination =
        root.join("UserProfile/.track-content/TrackContent/Desktop/track-content.db");
    let desktop = local_app_data.join("TrackContent/Desktop/track-content.db");
    let prototype = local_app_data.join("TrackContent/NativePrototype/track-content.db");
    create_migration_fixture(&destination, "current");
    create_migration_fixture(&desktop, "desktop");
    create_migration_fixture(&prototype, "prototype");

    migrate_legacy_local_app_data_database(&destination, Some(&local_app_data)).unwrap();

    assert_eq!(migration_fixture_marker(&destination), "current");
    assert_eq!(migration_fixture_marker(&desktop), "desktop");
    assert_eq!(migration_fixture_marker(&prototype), "prototype");
    assert_no_migration_temporaries(destination.parent().unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_desktop_database_does_not_silently_fall_back_to_prototype() {
    let root = std::env::temp_dir().join(format!(
        "track-content-profile-migration-invalid-{}",
        uuid::Uuid::new_v4()
    ));
    let local_app_data = root.join("LocalAppData");
    let destination =
        root.join("UserProfile/.track-content/TrackContent/Desktop/track-content.db");
    let desktop = local_app_data.join("TrackContent/Desktop/track-content.db");
    let prototype = local_app_data.join("TrackContent/NativePrototype/track-content.db");
    fs::create_dir_all(desktop.parent().unwrap()).unwrap();
    fs::write(&desktop, b"not a SQLite database").unwrap();
    create_migration_fixture(&prototype, "prototype");

    let error = migrate_legacy_local_app_data_database(&destination, Some(&local_app_data))
        .unwrap_err();

    assert!(error.contains("Migration Desktop"), "{error}");
    assert!(!destination.exists());
    assert!(desktop.is_file());
    assert_eq!(migration_fixture_marker(&prototype), "prototype");
    assert_no_migration_temporaries(destination.parent().unwrap());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn lists_operations_and_artifacts_by_project_with_structured_json() {
    let root =
        std::env::temp_dir().join(format!("track-content-results-{}", uuid::Uuid::new_v4()));
    let database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms)
         VALUES('op-1','project-a',NULL,'captures','completed','{\"quality\":\"preview\"}','{\"source\":\"clip.mp4\"}','{\"report\":\"report.json\"}',NULL,10)", [],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
         VALUES('artifact-1','project-a','captures','report','Rapport','application/json','C:/output/report.json','abc123','Prompt test','{\"width\":3}',10,11)", [],
    ).unwrap();

    let operations = database.list_operations("project-a").unwrap();
    assert_eq!(operations.len(), 1);
    assert_eq!(operations[0].outputs["report"], "report.json");
    assert_eq!(database.list_operations("other-project").unwrap().len(), 0);
    let artifacts = database.list_artifacts("project-a").unwrap();
    assert_eq!(artifacts.len(), 1);
    assert_eq!(artifacts[0].storage_ref, "C:/output/report.json");
    assert_eq!(artifacts[0].metadata["width"], 3);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saves_project_artifacts_idempotently_and_refuses_content_replacement() {
    let root = std::env::temp_dir().join(format!(
        "track-content-artifact-save-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
    ).unwrap();
    let artifact = ArtifactRecord {
        artifact_id: "captures-abc".to_owned(),
        project_id: "project-a".to_owned(),
        tool_id: "captures".to_owned(),
        kind: "report".to_owned(),
        name: "captures.json".to_owned(),
        mime_type: "application/json".to_owned(),
        storage_ref: "C:/TrackContent/captures/report.json".to_owned(),
        sha256: "sha-report".to_owned(),
        prompt: Some("Brief éditorial".to_owned()),
        metadata: serde_json::json!({"sheets": 2}),
        created_at_ms: 10,
        updated_at_ms: 10,
    };
    database.save_artifact(&artifact).unwrap();
    database.save_artifact(&artifact).unwrap();
    assert_eq!(database.list_artifacts("project-a").unwrap().len(), 1);

    let mut replacement = artifact.clone();
    replacement.sha256 = "different-content".to_owned();
    assert!(
        database
            .save_artifact(&replacement)
            .unwrap_err()
            .contains("contenu différent")
    );
    assert_eq!(
        database.list_artifacts("project-a").unwrap()[0].sha256,
        "sha-report"
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saves_operation_and_artifact_as_one_project_scoped_transaction() {
    let root = std::env::temp_dir().join(format!(
        "track-content-operation-save-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
    ).unwrap();
    let operation = OperationRecord {
        operation_id: "capture-run-1".to_owned(),
        project_id: "project-a".to_owned(),
        draft_id: None,
        tool_id: "captures".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"mode":"interval"}),
        inputs: serde_json::json!({"fingerprint":"source-hash"}),
        outputs: serde_json::json!({"captureCount":3}),
        error: None,
        created_at_ms: 10,
        started_at_ms: Some(11),
        completed_at_ms: Some(25),
        duration_ms: Some(14),
    };
    let artifact = ArtifactRecord {
        artifact_id: "captures-report-1".to_owned(),
        project_id: "project-a".to_owned(),
        tool_id: "captures".to_owned(),
        kind: "report".to_owned(),
        name: "captures.json".to_owned(),
        mime_type: "application/json".to_owned(),
        storage_ref: "C:/TrackContent/captures/report.json".to_owned(),
        sha256: "sha-report".to_owned(),
        prompt: Some("Brief éditorial".to_owned()),
        metadata: serde_json::json!({"sheets": 1}),
        created_at_ms: 25,
        updated_at_ms: 25,
    };
    database
        .save_operation_and_artifact(&operation, &artifact)
        .unwrap();
    database
        .save_operation_and_artifact(&operation, &artifact)
        .unwrap();
    assert!(
        database
            .has_operation("capture-run-1", "project-a", "captures")
            .unwrap()
    );
    assert!(
        !database
            .has_operation("capture-run-1", "project-b", "captures")
            .unwrap()
    );
    assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
    assert_eq!(database.list_artifacts("project-a").unwrap().len(), 1);

    let mut conflicting_artifact = artifact.clone();
    conflicting_artifact.sha256 = "replacement".to_owned();
    let mut changed_operation = operation.clone();
    changed_operation.outputs = serde_json::json!({"captureCount":200});
    assert!(
        database
            .save_operation_and_artifact(&changed_operation, &conflicting_artifact)
            .is_err()
    );
    let persisted = database.list_operations("project-a").unwrap();
    assert_eq!(
        persisted[0].outputs["captureCount"], 3,
        "l’échec artefact doit annuler aussi la nouvelle sortie opération"
    );
    assert_eq!(
        database.list_artifacts("project-a").unwrap()[0].sha256,
        "sha-report"
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn revision_guard_rejects_stale_result_before_writing_any_rows() {
    let root = std::env::temp_dir().join(format!(
        "track-content-operation-revision-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
    ).unwrap();
    let operation = OperationRecord {
        operation_id: "motion-render-revision-1".to_owned(),
        project_id: "project-a".to_owned(),
        draft_id: None,
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"action":"render-webm"}),
        inputs: serde_json::json!({"expectedRevision":2}),
        outputs: serde_json::json!({"artifactId":"motion-render-revision-1-webm"}),
        error: None,
        created_at_ms: 10,
        started_at_ms: Some(10),
        completed_at_ms: Some(20),
        duration_ms: Some(10),
    };
    let artifact = ArtifactRecord {
        artifact_id: "motion-render-revision-1-webm".to_owned(),
        project_id: "project-a".to_owned(),
        tool_id: "motion".to_owned(),
        kind: "render".to_owned(),
        name: "motion-studio-intro.webm".to_owned(),
        mime_type: "video/webm".to_owned(),
        storage_ref: "C:/TrackContent/artifacts/motion-studio-intro.webm".to_owned(),
        sha256: "a".repeat(64),
        prompt: None,
        metadata: serde_json::json!({"expectedRevision":2}),
        created_at_ms: 20,
        updated_at_ms: 20,
    };

    let error = database
        .save_operation_and_artifact_at_revision(&operation, &artifact, 2)
        .unwrap_err();
    assert!(error.contains("Révision du projet périmée"));
    assert!(database.list_operations("project-a").unwrap().is_empty());
    assert!(database.list_artifacts("project-a").unwrap().is_empty());

    database
        .connection
        .execute(
            "UPDATE projects SET current_revision=2 WHERE project_id='project-a'",
            [],
        )
        .unwrap();
    database
        .save_operation_and_artifact_at_revision(&operation, &artifact, 2)
        .unwrap();
    assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
    assert_eq!(database.list_artifacts("project-a").unwrap().len(), 1);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saves_multiple_outputs_atomically_with_their_operation() {
    let root = std::env::temp_dir().join(format!(
        "track-content-batch-results-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1)", [],
    ).unwrap();
    let operation = OperationRecord {
        operation_id: "dynamic-text-run-1".to_owned(),
        project_id: "project-a".to_owned(),
        draft_id: None,
        tool_id: "dynamic-text".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"templateId":"clean-captions"}),
        inputs: serde_json::json!({"text":"Bonjour"}),
        outputs: serde_json::json!({"artifacts":2}),
        error: None,
        created_at_ms: 10,
        started_at_ms: Some(10),
        completed_at_ms: Some(10),
        duration_ms: Some(0),
    };
    let artifact = |artifact_id: &str, kind: &str, sha256: &str| ArtifactRecord {
        artifact_id: artifact_id.to_owned(),
        project_id: "project-a".to_owned(),
        tool_id: "dynamic-text".to_owned(),
        kind: kind.to_owned(),
        name: format!("{kind}.txt"),
        mime_type: "text/plain".to_owned(),
        storage_ref: format!("C:/TrackContent/{kind}.txt"),
        sha256: sha256.to_owned(),
        prompt: None,
        metadata: serde_json::json!({"operationId":"dynamic-text-run-1"}),
        created_at_ms: 10,
        updated_at_ms: 10,
    };
    let outputs = [
        artifact("dynamic-text-srt", "srt", "hash-srt"),
        artifact("dynamic-text-manifest", "manifest", "hash-manifest"),
    ];
    database
        .save_operation_and_artifacts(&operation, &outputs)
        .unwrap();
    database
        .save_operation_and_artifacts(&operation, &outputs)
        .unwrap();
    assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
    assert_eq!(database.list_artifacts("project-a").unwrap().len(), 2);

    database
        .save_artifact(&artifact("occupied-id", "manifest", "original-hash"))
        .unwrap();
    let failed_operation = OperationRecord {
        operation_id: "must-rollback".to_owned(),
        ..operation.clone()
    };
    let conflicting_outputs = [
        artifact("must-rollback-output", "srt", "new-hash"),
        artifact("occupied-id", "manifest", "replacement-hash"),
    ];
    assert!(
        database
            .save_operation_and_artifacts(&failed_operation, &conflicting_outputs)
            .is_err()
    );
    assert_eq!(
        database.list_operations("project-a").unwrap().len(),
        1,
        "l’opération doit être annulée avec le second artefact en conflit"
    );
    assert_eq!(
        database.list_artifacts("project-a").unwrap().len(),
        3,
        "le premier artefact du lot doit aussi être annulé"
    );

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn capcut_copy_link_and_human_decision_are_atomic_and_keep_one_to_one_titles() {
    let root = std::env::temp_dir().join(format!(
        "track-content-variation-link-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,1),('project-b','Projet B',1,1)", [],
    ).unwrap();
    database.connection.execute(
        "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES('project-a','draft-original','Projet A','Projet A',1),('project-b','draft-taken','Projet B','Projet B',1)", [],
    ).unwrap();
    let decision = |operation_id: &str, draft_id: &str| OperationRecord {
        operation_id: operation_id.to_owned(),
        project_id: "project-a".to_owned(),
        draft_id: Some(draft_id.to_owned()),
        tool_id: "visual-variation".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"explicitDesktopConfirmation": true}),
        inputs: serde_json::json!({"expectedDraftId":"draft-original","newDraftId":draft_id,"exactTitle":"Projet A"}),
        outputs: serde_json::json!({"linkedDraftId":draft_id}),
        error: None,
        created_at_ms: 10,
        started_at_ms: Some(10),
        completed_at_ms: Some(10),
        duration_ms: Some(0),
    };

    assert!(
        database
            .replace_capcut_link_with_decision(
                "project-a",
                "draft-original",
                "draft-taken",
                "Projet A",
                &decision("decision-taken", "draft-taken")
            )
            .is_err()
    );
    assert!(
        database
            .replace_capcut_link_with_decision(
                "project-a",
                "draft-original",
                "draft-copy",
                "Projet A différent",
                &decision("decision-title", "draft-copy")
            )
            .is_err()
    );
    assert!(
        database
            .replace_capcut_link_with_decision(
                "project-a",
                "draft-stale",
                "draft-copy",
                "Projet A",
                &decision("decision-stale", "draft-copy")
            )
            .is_err()
    );
    let links_before = database.list_projects().unwrap();
    assert_eq!(
        links_before
            .iter()
            .find(|project| project.project_id == "project-a")
            .unwrap()
            .draft_id
            .as_deref(),
        Some("draft-original")
    );
    assert_eq!(database.list_operations("project-a").unwrap().len(), 0);

    database
        .replace_capcut_link_with_decision(
            "project-a",
            "draft-original",
            "draft-copy",
            "Projet A",
            &decision("decision-good", "draft-copy"),
        )
        .unwrap();
    let linked = database.list_projects().unwrap();
    assert_eq!(
        linked
            .iter()
            .find(|project| project.project_id == "project-a")
            .unwrap()
            .draft_id
            .as_deref(),
        Some("draft-copy")
    );
    let decisions = database.list_operations("project-a").unwrap();
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].inputs["newDraftId"], "draft-copy");

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn project_media_edits_create_immutable_revisions_and_reject_stale_saves() {
    let root = std::env::temp_dir().join(format!(
        "track-content-media-revision-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    database.connection.execute(
        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,'d1',1,1)", [],
    ).unwrap();
    let original = serde_json::json!({"schemaVersion":5,"revision":7,"updatedAt":"2026-09-30T00:00:00.000Z","projectId":"project-a","title":"Projet A","media":[]});
    database.connection.execute(
        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('project-a',1,'Projet A',?1,'d1',1)",
        [serde_json::to_string(&original).unwrap()],
    ).unwrap();

    let (revision, mut content) = database.load_project_revision("project-a").unwrap();
    assert_eq!(revision, 1);
    content["media"] = serde_json::json!([{"mediaId":"asset:one","sourceRef":"C:/one.png","label":"one.png","kind":"image","surface":"asset","classification":"unclassified","segments":[],"treatments":[],"addedAt":"now","updatedAt":"now"}]);
    let operation = OperationRecord {
        operation_id: "media-save-1".to_owned(),
        project_id: "project-a".to_owned(),
        draft_id: None,
        tool_id: "media".to_owned(),
        status: "completed".to_owned(),
        settings: serde_json::json!({"catalogVersion":4}),
        inputs: serde_json::json!({"expectedRevision":1}),
        outputs: serde_json::json!({"revision":2}),
        error: None,
        created_at_ms: 20,
        started_at_ms: Some(20),
        completed_at_ms: Some(20),
        duration_ms: Some(0),
    };
    assert_eq!(
        database
            .save_project_revision_and_operation("project-a", revision, &content, &operation)
            .unwrap(),
        2
    );
    let (current_revision, current_content) =
        database.load_project_revision("project-a").unwrap();
    assert_eq!(
        database
            .save_project_revision("project-a", current_revision, &current_content)
            .unwrap(),
        2,
        "une sauvegarde identique ne crée pas une révision vide"
    );
    let mut conflicting_content = content.clone();
    conflicting_content["media"][0]["label"] = serde_json::json!("remplacement.png");
    assert!(
        database
            .save_project_revision_and_operation(
                "project-a",
                2,
                &conflicting_content,
                &operation
            )
            .is_err(),
        "un conflit de journal doit échouer"
    );
    assert_eq!(
        database.load_project_revision("project-a").unwrap().0,
        2,
        "la révision et l’opération doivent être annulées ensemble"
    );
    assert!(
        database
            .save_project_revision("project-a", 1, &content)
            .unwrap_err()
            .contains("révision a changé")
    );
    assert_eq!(database.load_project_revision("project-a").unwrap().0, 2);
    assert_eq!(
        database
            .list_operations("project-a")
            .unwrap()
            .iter()
            .filter(|item| item.tool_id == "media")
            .count(),
        1
    );
    let (_, stored) = database.load_project_revision("project-a").unwrap();
    assert_eq!(
        stored.pointer("/media/0/mediaId").and_then(Value::as_str),
        Some("asset:one")
    );
    assert_eq!(
        stored
            .pointer("/classificationSummary/classification")
            .and_then(Value::as_str),
        Some("unclassified")
    );
    assert_eq!(
        stored
            .pointer("/classificationSummary/mediaCount")
            .and_then(Value::as_u64),
        Some(1)
    );
    assert_eq!(stored.get("revision").and_then(Value::as_i64), Some(8));
    assert!(
        stored
            .get("updatedAt")
            .and_then(Value::as_str)
            .is_some_and(|value| value.len() >= 20
                && value.contains('T')
                && value.ends_with('Z'))
    );
    let count: i64 = database
        .connection
        .query_row(
            "SELECT COUNT(*) FROM project_revisions WHERE project_id='project-a'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);

    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_project_creation_links_capcut_atomically_and_resumes_without_replacing_revision() {
    let root = std::env::temp_dir().join(format!(
        "track-content-project-create-{}",
        uuid::Uuid::new_v4()
    ));
    let mut database = Database::open_at(&root).unwrap();
    let content = serde_json::json!({
        "schemaVersion": 5, "revision": 1, "projectId": "desktop-0123456789abcdef0123456789abcdef",
        "title": "Projet exact", "capcutDrafts": [{"draftId":"draft-exact","label":"Projet exact","relation":"created"}],
        "media": [], "classificationSummary": {"classification":"unclassified","mediaCount":0}
    });
    let saved = database
        .create_native_project_with_capcut(
            "desktop-0123456789abcdef0123456789abcdef",
            "Projet exact",
            "draft-exact",
            "Projet exact",
            &content,
            r"C:\CapCut\Projet exact",
            "approval-1",
        )
        .unwrap();
    assert_eq!(saved.title, "Projet exact");
    assert_eq!(saved.draft_id.as_deref(), Some("draft-exact"));
    assert_eq!(database.list_projects().unwrap().len(), 1);
    assert_eq!(
        database.list_operations(&saved.project_id).unwrap().len(),
        1
    );

    let mut replay = content.clone();
    replay["updatedAt"] = serde_json::json!("later");
    let same = database
        .create_native_project_with_capcut(
            "desktop-0123456789abcdef0123456789abcdef",
            "Projet exact",
            "draft-exact",
            "Projet exact",
            &replay,
            r"C:\CapCut\Projet exact",
            "approval-2",
        )
        .unwrap();
    assert_eq!(same.current_revision, 1);
    assert_eq!(
        database.list_projects().unwrap().len(),
        1,
        "la reprise ne crée ni projet ni révision en double"
    );

    let duplicate_title = database.create_native_project_with_capcut("desktop-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "Projet exact", "draft-other",
        "Projet exact", &serde_json::json!({"projectId":"desktop-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","title":"Projet exact","capcutDrafts":[{"draftId":"draft-other","label":"Projet exact"}]}),
        r"C:\CapCut\Autre", "approval-3");
    assert!(
        duplicate_title
            .unwrap_err()
            .contains("titre exact existe déjà")
    );
    let duplicate_draft = database.create_native_project_with_capcut("desktop-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "Autre titre", "draft-exact",
        "Autre titre", &serde_json::json!({"projectId":"desktop-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","title":"Autre titre","capcutDrafts":[{"draftId":"draft-exact","label":"Autre titre"}]}),
        r"C:\CapCut\Autre", "approval-4");
    assert!(duplicate_draft.unwrap_err().contains("déjà lié"));
    drop(database);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn add_column_tolerates_a_concurrent_migration_only() {
    let connection = rusqlite::Connection::open_in_memory().expect("base en mémoire");
    connection
        .execute_batch("CREATE TABLE t (id INTEGER);")
        .expect("table");
    let statement = "ALTER TABLE t ADD COLUMN extra TEXT NOT NULL DEFAULT ''";
    super::add_column(&connection, statement).expect("premier ajout");
    super::add_column(&connection, statement).expect("ajout déjà fait par une autre ouverture");
    assert!(super::add_column(&connection, "ALTER TABLE absente ADD COLUMN extra TEXT").is_err());
}
