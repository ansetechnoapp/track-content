//! Lecture et import explicite des projets depuis la base D1 locale
//! et depuis les exports de stockage navigateur (localStorage / IndexedDB).
//!
//! La base source est toujours ouverte en lecture seule. L'aperçu est un
//! instantané versionné; appliquer un import exige la même empreinte que celle
//! montrée à l'utilisateur.

mod browser_import;
mod d1_import;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct D1ProjectPreview {
    pub project_id: String,
    pub title: String,
    pub archived: bool,
    pub draft_id: Option<String>,
    pub link_status: String,
    pub import_action: String,
    pub issue: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct D1ImportPreview {
    pub schema_version: u32,
    pub source: String,
    pub source_fingerprint: String,
    pub project_count: usize,
    pub active_projects: usize,
    pub archived_projects: usize,
    pub history_revisions_found: usize,
    pub new_projects: usize,
    pub unchanged_projects: usize,
    pub new_d1_revisions: usize,
    pub local_conflicts: usize,
    pub safe_links: usize,
    pub blocked_links: usize,
    pub projects: Vec<D1ProjectPreview>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct D1ImportReport {
    pub schema_version: u32,
    pub source_fingerprint: String,
    pub projects_imported: usize,
    pub revisions_added: usize,
    pub history_revisions_added: usize,
    pub links_added: usize,
    pub conflicts_preserved: usize,
    pub blocked_links: usize,
    pub archive_states_updated: usize,
    pub idempotent_replay: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BrowserImportPreview {
    pub schema_version: u32,
    pub source: String,
    pub source_fingerprint: String,
    pub local_storage_key_count: usize,
    pub indexed_database_count: usize,
    pub indexed_store_count: usize,
    pub indexed_record_count: usize,
    pub tool_runs_found: usize,
    pub embedded_binary_bytes: u64,
    pub project_versions_found: usize,
    pub new_projects: usize,
    pub local_conflicts: usize,
    pub safe_links: usize,
    pub blocked_links: usize,
}

#[cfg(test)]
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BrowserImportReport {
    pub schema_version: u32,
    pub source_fingerprint: String,
    pub storage_entries_imported: usize,
    pub indexed_databases_imported: usize,
    pub indexed_stores_imported: usize,
    pub tool_runs_imported: usize,
    pub tool_runs_replayed: usize,
    pub tool_run_conflicts_preserved: usize,
    pub blocked_tool_runs: usize,
    pub projects_imported: usize,
    pub project_revisions_added: usize,
    pub conflicts_preserved: usize,
    pub links_added: usize,
    pub blocked_links: usize,
    pub binary_files_imported: usize,
    pub binary_bytes_imported: u64,
    pub idempotent_replay: bool,
}

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn current_time_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn parse_iso_timestamp_ms(text: &str) -> Option<i64> {
    let (date, time) = text.split_once('T')?;
    if date.len() != 10 || !time.ends_with('Z') {
        return None;
    }
    let date_bytes = date.as_bytes();
    let year: i64 = date.get(0..4)?.parse().ok()?;
    let month: i64 = date.get(5..7)?.parse().ok()?;
    let day: i64 = date.get(8..10)?.parse().ok()?;
    if !date_bytes[0..4].iter().all(|byte| byte.is_ascii_digit())
        || !date_bytes[5..7].iter().all(|byte| byte.is_ascii_digit())
        || !date_bytes[8..10].iter().all(|byte| byte.is_ascii_digit())
        || date_bytes.get(4) != Some(&b'-')
        || date_bytes.get(7) != Some(&b'-')
        || !(1..=12).contains(&month)
    {
        return None;
    }
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        2 if leap_year => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=days_in_month).contains(&day) {
        return None;
    }
    let clock = time.strip_suffix('Z')?;
    let (whole_seconds, fraction) = match clock.split_once('.') {
        Some((whole_seconds, fraction)) if !fraction.is_empty() => (whole_seconds, fraction),
        Some(_) => return None,
        None => (clock, ""),
    };
    let clock_bytes = whole_seconds.as_bytes();
    if whole_seconds.len() != 8
        || !clock_bytes[0..2].iter().all(|byte| byte.is_ascii_digit())
        || !clock_bytes[3..5].iter().all(|byte| byte.is_ascii_digit())
        || !clock_bytes[6..8].iter().all(|byte| byte.is_ascii_digit())
        || clock_bytes.get(2) != Some(&b':')
        || clock_bytes.get(5) != Some(&b':')
        || fraction.len() > 9
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let hour: i64 = whole_seconds.get(0..2)?.parse().ok()?;
    let minute: i64 = whole_seconds.get(3..5)?.parse().ok()?;
    let second: i64 = whole_seconds.get(6..8)?.parse().ok()?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let fraction_ms = if fraction.is_empty() {
        0
    } else {
        format!("{:0<3}", &fraction[..fraction.len().min(3)])
            .parse::<i64>()
            .ok()?
    };
    let adjusted_year = year - i64::from(month <= 2);
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days_since_epoch = era * 146_097 + day_of_era - 719_468;
    Some((((days_since_epoch * 24 + hour) * 60 + minute) * 60 + second) * 1000 + fraction_ms)
}

#[cfg(test)]
mod tests {
    use super::browser_import::BrowserBinaryCleanup;
    use super::d1_import::read_snapshot;
    use super::{current_time_ms, parse_iso_timestamp_ms, sha256};
    use crate::storage::Database;
    use rusqlite::{Connection, OpenFlags, params};
    use serde_json::Value;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn fixture(root: &Path) -> PathBuf {
        let source_path = root.join("d1.sqlite");
        let source = Connection::open(&source_path).unwrap();
        source.execute_batch("CREATE TABLE content_production_projects(owner_user_id TEXT, project_id TEXT, title TEXT, project_json TEXT);").unwrap();
        let project = serde_json::json!({
            "projectId":"p-1", "title":"Exact title", "capcutDrafts":[{"draftId":"d-1","label":"Exact title"}],
            "revision": 4, "description":"preserve all source content"
        });
        source
            .execute(
                "INSERT INTO content_production_projects VALUES('owner','p-1','Exact title',?1)",
                [serde_json::to_string(&project).unwrap()],
            )
            .unwrap();
        drop(source);
        source_path
    }

    #[test]
    fn iso_timestamp_parser_rejects_impossible_calendar_dates() {
        assert!(parse_iso_timestamp_ms("2026-02-31T10:00:00.000Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-04-31T10:00:00.000Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-02-29T10:00:00.000Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-+1-01T10:00:00Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-02-28T+1:00:00Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-02-28T10:00:00.Z").is_none());
        assert!(parse_iso_timestamp_ms("2026-02-28T10:00:00.000Z").is_some());
        assert!(parse_iso_timestamp_ms("2024-02-29T10:00:00.000Z").is_some());
        assert!(parse_iso_timestamp_ms("2024-04-30T10:00:00.000Z").is_some());
    }

    #[test]
    fn failed_blob_cleanup_is_reported_without_masking_import_error() {
        let root = std::env::temp_dir().join(format!(
            "track-content-browser-cleanup-error-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let created_blob = root.join("created-by-run.bin");
        let preexisting_blob = root.join("preexisting.bin");
        fs::write(&created_blob, b"created").unwrap();
        fs::write(&preexisting_blob, b"preexisting").unwrap();

        let mut cleanup = BrowserBinaryCleanup::default();
        cleanup.track_created_file(created_blob.clone());
        let mut removal_attempts = Vec::new();
        let diagnostic =
            cleanup.preserve_primary_error_with("SQLite insert failed".to_owned(), |path| {
                removal_attempts.push(path.to_path_buf());
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "injected Windows sharing violation",
                ))
            });

        assert!(diagnostic.contains("SQLite insert failed"), "{diagnostic}");
        assert!(
            diagnostic.contains("Le nettoyage des blobs créés a échoué"),
            "{diagnostic}"
        );
        assert!(
            diagnostic.contains(&created_blob.display().to_string()),
            "{diagnostic}"
        );
        assert_eq!(removal_attempts, vec![created_blob.clone()]);
        assert_eq!(fs::read(&created_blob).unwrap(), b"created");
        assert_eq!(fs::read(&preexisting_blob).unwrap(), b"preexisting");

        drop(cleanup);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preview_and_import_are_read_only_idempotent_and_preserve_exact_link() {
        let root =
            std::env::temp_dir().join(format!("track-content-d1-import-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let source_path = fixture(&root);
        let source_before = fs::read(&source_path).unwrap();
        let mut database = Database::open_at(&root).unwrap();
        let preview = database.preview_d1_import(&source_path).unwrap();
        assert_eq!(preview.project_count, 1);
        assert_eq!(preview.safe_links, 1);
        assert_eq!(preview.new_projects, 1);
        let report = database
            .apply_d1_import(&source_path, &preview.source_fingerprint)
            .unwrap();
        assert_eq!(report.projects_imported, 1);
        assert_eq!(report.links_added, 1);
        let replay = database
            .apply_d1_import(&source_path, &preview.source_fingerprint)
            .unwrap();
        assert!(replay.idempotent_replay);
        assert_eq!(fs::read(&source_path).unwrap(), source_before);
        let revision_json: String = database
            .connection
            .query_row(
                "SELECT content_json FROM project_revisions WHERE project_id='p-1' AND revision=1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&revision_json).unwrap()["revision"],
            4
        );
        let linked: String = database
            .connection
            .query_row(
                "SELECT draft_id FROM capcut_links WHERE project_id='p-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(linked, "d-1");
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_import_if_source_changed_after_preview() {
        let root =
            std::env::temp_dir().join(format!("track-content-d1-changed-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let source_path = fixture(&root);
        let database = Database::open_at(&root).unwrap();
        let preview = database.preview_d1_import(&source_path).unwrap();
        let source = Connection::open(&source_path).unwrap();
        let mut content: Value = serde_json::from_str(
            &source
                .query_row(
                    "SELECT project_json FROM content_production_projects WHERE project_id='p-1'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
        )
        .unwrap();
        content["title"] = Value::String("changed".to_owned());
        source
            .execute(
                "UPDATE content_production_projects SET title='changed',project_json=?1",
                [serde_json::to_string(&content).unwrap()],
            )
            .unwrap();
        drop(source);
        let mut database = database;
        let error = database
            .apply_d1_import(&source_path, &preview.source_fingerprint)
            .unwrap_err();
        assert!(error.contains("a changé"), "{error}");
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "importe uniquement une sauvegarde du D1 local; définir TRACK_CONTENT_TEST_D1_SOURCE"]
    fn imports_real_local_d1_snapshot_into_temp_profile_preserving_conflicts() {
        let source_path = std::env::var_os("TRACK_CONTENT_TEST_D1_SOURCE")
            .map(PathBuf::from)
            .expect("définir TRACK_CONTENT_TEST_D1_SOURCE vers le fichier SQLite D1 local");
        let source_path = source_path.canonicalize().unwrap();
        let source_hash_before = sha256(&fs::read(&source_path).unwrap());
        let root = std::env::temp_dir().join(format!(
            "track-content-real-d1-copy-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let snapshot_path = root.join("d1-source-copy.sqlite");

        let source =
            Connection::open_with_flags(&source_path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        source
            .backup(rusqlite::MAIN_DB, &snapshot_path, None)
            .unwrap();
        drop(source);
        assert_eq!(
            sha256(&fs::read(&source_path).unwrap()),
            source_hash_before,
            "la base D1 locale reste inchangée après la sauvegarde"
        );
        let snapshot_hash_before = sha256(&fs::read(&snapshot_path).unwrap());
        let snapshot = read_snapshot(&snapshot_path).unwrap();
        let expected_ids = snapshot
            .projects
            .iter()
            .map(|project| project.project_id.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            expected_ids.len(),
            7,
            "le jeu D1 local observé contient sept projets"
        );

        let mut database = Database::open_at(&root).unwrap();
        let conflict_project = snapshot
            .projects
            .first()
            .expect("le jeu D1 contient des projets");
        let now = current_time_ms();
        let local_content = serde_json::json!({
            "projectId": conflict_project.project_id,
            "title": conflict_project.title,
            "description": "version locale divergente conservée pour comparaison"
        });
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)",
            params![conflict_project.project_id, conflict_project.title, now],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,?4)",
            params![conflict_project.project_id, conflict_project.title, local_content.to_string(), now],
        ).unwrap();

        let preview = database.preview_d1_import(&snapshot_path).unwrap();
        assert_eq!(preview.project_count, 7);
        assert_eq!(preview.new_projects, 6);
        assert_eq!(preview.local_conflicts, 1);
        assert_eq!(preview.safe_links, 7);
        assert_eq!(preview.blocked_links, 0);
        let conflict_preview = preview
            .projects
            .iter()
            .find(|project| project.project_id == conflict_project.project_id)
            .unwrap();
        assert_eq!(
            conflict_preview.import_action,
            "conflit conservé comme révision"
        );
        assert!(
            conflict_preview
                .issue
                .as_deref()
                .is_some_and(|issue| issue.contains("version locale divergente"))
        );

        let report = database
            .apply_d1_import(&snapshot_path, &preview.source_fingerprint)
            .unwrap();
        assert_eq!(report.projects_imported, 6);
        assert_eq!(report.revisions_added, 1);
        assert_eq!(report.links_added, 7);
        assert_eq!(report.conflicts_preserved, 1);
        assert_eq!(report.blocked_links, 0);

        let imported_ids = {
            let mut statement = database
                .connection
                .prepare("SELECT project_id FROM projects ORDER BY project_id")
                .unwrap();
            statement
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        };
        assert_eq!(
            imported_ids, expected_ids,
            "tous les projectId D1 sont conservés exactement"
        );
        let project_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
            .unwrap();
        let revision_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM project_revisions", [], |row| {
                row.get(0)
            })
            .unwrap();
        let link_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM capcut_links", [], |row| row.get(0))
            .unwrap();
        assert_eq!((project_count, revision_count, link_count), (7, 8, 7));

        let preserved_local: String = database
            .connection
            .query_row(
                "SELECT content_json FROM project_revisions WHERE project_id=?1 AND revision=1",
                [&conflict_project.project_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&preserved_local).unwrap()["description"],
            "version locale divergente conservée pour comparaison"
        );
        let imported_d1: String = database
            .connection
            .query_row(
                "SELECT content_json FROM project_revisions WHERE project_id=?1 AND revision=2",
                [&conflict_project.project_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&imported_d1).unwrap(),
            serde_json::from_str::<Value>(&conflict_project.project_json).unwrap()
        );

        for project in &snapshot.projects {
            let expected_draft = project
                .draft_id
                .as_deref()
                .expect("les sept liaisons sûres ont un draftId");
            let (draft, studio_title, capcut_title): (String, String, String) = database
                .connection
                .query_row(
                    "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id=?1",
                    [&project.project_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert_eq!(draft, expected_draft);
            assert_eq!(studio_title, project.title);
            assert_eq!(capcut_title, project.title);
        }

        let replay = database
            .apply_d1_import(&snapshot_path, &preview.source_fingerprint)
            .unwrap();
        assert!(replay.idempotent_replay);
        assert_eq!(
            database
                .connection
                .query_row::<i64, _, _>("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
                .unwrap(),
            7
        );
        assert_eq!(
            database
                .connection
                .query_row::<i64, _, _>("SELECT COUNT(*) FROM project_revisions", [], |row| row
                    .get(0))
                .unwrap(),
            8
        );
        assert_eq!(
            database
                .connection
                .query_row::<i64, _, _>("SELECT COUNT(*) FROM capcut_links", [], |row| row.get(0))
                .unwrap(),
            7
        );
        assert_eq!(
            sha256(&fs::read(&source_path).unwrap()),
            source_hash_before,
            "la source D1 originale reste inchangée après l'import de la copie"
        );
        assert_eq!(
            sha256(&fs::read(&snapshot_path).unwrap()),
            snapshot_hash_before,
            "la copie source reste en lecture seule pendant l'import"
        );

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_browser_archive_files_and_keeps_d1_as_current_version() {
        let root = std::env::temp_dir().join(format!(
            "track-content-browser-import-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let d1_path = fixture(&root);
        let mut database = Database::open_at(&root).unwrap();
        let d1_preview = database.preview_d1_import(&d1_path).unwrap();
        database
            .apply_d1_import(&d1_path, &d1_preview.source_fingerprint)
            .unwrap();

        let source_project = serde_json::json!({
            "projectId":"p-1", "title":"Exact title", "capcutDrafts":[{"draftId":"d-1","label":"Exact title"}],
            "revision": 4, "description":"browser-only notes"
        });
        let archive = serde_json::json!({
            "schema_version":1,
            "kind":"track-content-browser-storage-export",
            "exported_at":"2026-09-30T12:00:00.000Z",
            "origin":"http://localhost:3000",
            "local_storage":{"track-content-projects":serde_json::to_string(&serde_json::json!([source_project])).unwrap()},
            "indexed_db":[{
                "name":"track-production-drafts-v2", "version":2,
                "stores":[{
                    "name":"files", "keyPath":null, "autoIncrement":false, "count":1,
                    "entries":[{"key":"source.bin","value":{"$type":"blob","mimeType":"application/octet-stream","size":5,"base64":"aGVsbG8="}}]
                }]
            }]
        });
        let archive_path = root.join("browser-export.json");
        let archive_bytes = serde_json::to_vec(&archive).unwrap();
        fs::write(&archive_path, &archive_bytes).unwrap();
        let preview = database.preview_browser_import(&archive_path).unwrap();
        assert_eq!(preview.local_storage_key_count, 1);
        assert_eq!(preview.indexed_record_count, 1);
        assert_eq!(preview.project_versions_found, 1);
        assert_eq!(preview.local_conflicts, 1);
        assert_eq!(preview.safe_links, 1);

        let report = database
            .apply_browser_import(&archive_path, &preview.source_fingerprint)
            .unwrap();
        assert_eq!(report.storage_entries_imported, 2);
        assert_eq!(report.projects_imported, 0);
        assert_eq!(report.project_revisions_added, 1);
        assert_eq!(report.conflicts_preserved, 1);
        assert_eq!(report.links_added, 0);
        assert_eq!(report.binary_files_imported, 1);
        assert_eq!(report.binary_bytes_imported, 5);
        assert_eq!(
            fs::read(&archive_path).unwrap(),
            archive_bytes,
            "l'archive source reste inchangée"
        );

        let (source, revision, title): (String, i64, String) = database
            .connection
            .query_row(
                "SELECT source,current_revision,title FROM projects WHERE project_id='p-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (source.as_str(), revision, title.as_str()),
            ("d1", 1, "Exact title")
        );
        let browser_version: String = database
            .connection
            .query_row(
                "SELECT content_json FROM project_revisions WHERE project_id='p-1' AND revision=2",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&browser_version).unwrap()["description"],
            "browser-only notes"
        );
        let storage_ref: String = database
            .connection
            .query_row(
                "SELECT storage_ref FROM browser_import_files WHERE source_fingerprint=?1",
                [&preview.source_fingerprint],
                |row| row.get(0),
            )
            .unwrap();
        let binary_path = root.join("TrackContent").join("Desktop").join(storage_ref);
        assert_eq!(fs::read(binary_path).unwrap(), b"hello");
        let replay = database
            .apply_browser_import(&archive_path, &preview.source_fingerprint)
            .unwrap();
        assert!(replay.idempotent_replay);
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }
}
