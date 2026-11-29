use crate::domain::{AgentOutputContract, ExecutorKind, RunPlan, RunSummary};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

mod browser_media;
mod project_revisions;

const CURRENT_SCHEMA_VERSION: i64 = 18;

pub struct Database {
    pub(crate) connection: Connection,
}

/// Fingerprint and probe values cached for one local media file. The cache is
/// keyed by the normalized path plus `(byte_len, modified_key)`, so a reopen
/// neither re-reads the bytes nor re-runs FFprobe while the source is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedLocalMediaProbe {
    pub canonical_path: String,
    pub byte_len: u64,
    pub modified_key: String,
    pub extension: String,
    pub kind: String,
    pub media_sha256: String,
    pub duration_us: i64,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

fn migrate_with_temporary_cleanup(
    temporary: &Path,
    migrate: impl FnOnce() -> Result<(), String>,
    remove_temporary: impl FnOnce(&Path) -> std::io::Result<()>,
    report_cleanup_warning: impl FnOnce(&str),
) -> Result<(), String> {
    let migration_result = migrate();
    let cleanup_result = remove_temporary(temporary).or_else(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            Ok(())
        } else {
            Err(error)
        }
    });

    match (migration_result, cleanup_result) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(primary), Ok(())) => Err(primary),
        (Err(primary), Err(cleanup)) => Err(format!(
            "{primary}; le nettoyage de la copie temporaire {} a aussi échoué : {cleanup}",
            temporary.display()
        )),
        (Ok(()), Err(cleanup)) => {
            report_cleanup_warning(&format!(
                "Migration SQLite réussie; la base de destination est publiée ou déjà présente, mais la copie temporaire {} reste présente après l’échec du nettoyage : {cleanup}",
                temporary.display()
            ));
            Ok(())
        }
    }
}

fn copy_legacy_database(
    legacy_path: &Path,
    destination: &Path,
    migration_name: &str,
) -> Result<(), String> {
    let destination_parent = destination.parent().ok_or("Profil Desktop invalide.")?;
    fs::create_dir_all(destination_parent).map_err(|error| {
        format!(
            "Impossible de préparer le dossier de migration {} : {error}",
            destination_parent.display()
        )
    })?;
    let legacy = Connection::open_with_flags(legacy_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|error| {
            format!(
                "{migration_name} depuis {} : {error}",
                legacy_path.display()
            )
        })?;
    // Publish a complete backup atomically; simultaneous GUI/CLI starts cannot
    // overwrite a database created by the other.
    let temporary = destination.with_file_name(format!("migration-{}.db", uuid::Uuid::new_v4()));
    migrate_with_temporary_cleanup(
        &temporary,
        || {
            legacy
                .backup(rusqlite::MAIN_DB, &temporary, None)
                .map_err(|error| {
                    format!(
                        "{migration_name} depuis {} interrompue; la source reste conservée et la destination {} n’a pas été publiée : {error}",
                        legacy_path.display(),
                        destination.display()
                    )
                })?;
            match fs::hard_link(&temporary, destination) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
                Err(error) => Err(format!(
                    "Publication de {migration_name} vers {} interrompue : {error}",
                    destination.display()
                )),
            }
        },
        |path| fs::remove_file(path),
        |warning| eprintln!("Avertissement : {warning}"),
    )
}

fn migrate_legacy_local_app_data_database(
    destination: &Path,
    local_app_data: Option<&Path>,
) -> Result<(), String> {
    if destination.exists() {
        return Ok(());
    }
    let Some(local_app_data) = local_app_data else {
        return Ok(());
    };

    let legacy_desktop = local_app_data.join("TrackContent/Desktop/track-content.db");
    if legacy_desktop.is_file() && legacy_desktop != destination {
        return copy_legacy_database(&legacy_desktop, destination, "Migration Desktop");
    }

    let legacy_prototype = local_app_data.join("TrackContent/NativePrototype/track-content.db");
    if legacy_prototype.is_file() && legacy_prototype != destination {
        return copy_legacy_database(&legacy_prototype, destination, "Migration NativePrototype");
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct NativeProjectSummary {
    pub project_id: String,
    pub title: String,
    pub current_revision: i64,
    pub draft_id: Option<String>,
    pub capcut_title: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ProjectRegistryProjection {
    pub folder_id: String,
    pub project_id: String,
    pub title: String,
    pub draft_id: Option<String>,
    pub archived: bool,
    pub link_status: String,
    pub observed_capcut_title: Option<String>,
    pub link_issue: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ProjectRegistrySyncReceipt {
    pub schema_version: u32,
    pub source_fingerprint: String,
    pub canonical_project_root: String,
    pub checked_at_ms: i64,
    pub project_count: usize,
    pub active_projects: usize,
    pub archived_projects: usize,
    pub blocked_links: usize,
    pub rows_inserted: usize,
    pub rows_updated: usize,
    pub idempotent_replay: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OperationRecord {
    pub operation_id: String,
    pub project_id: String,
    pub draft_id: Option<String>,
    pub tool_id: String,
    pub status: String,
    pub settings: Value,
    pub inputs: Value,
    pub outputs: Value,
    pub error: Option<String>,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ArtifactRecord {
    pub artifact_id: String,
    pub project_id: String,
    pub tool_id: String,
    pub kind: String,
    pub name: String,
    pub mime_type: String,
    pub storage_ref: String,
    pub sha256: String,
    pub prompt: Option<String>,
    pub metadata: Value,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct OperationSummary {
    pub operation_id: String,
    pub draft_id: Option<String>,
    pub tool_id: String,
    pub status: String,
    pub has_error: bool,
    pub created_at_ms: i64,
    pub duration_ms: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArtifactSummary {
    pub artifact_id: String,
    pub tool_id: String,
    pub kind: String,
    pub name: String,
    pub mime_type: String,
    pub sha256: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentTaskClaim {
    pub run_id: String,
    pub task_id: String,
    pub agent_id: String,
    pub claimed_at_ms: i64,
    pub lease_expires_at_ms: i64,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let local_app_data = crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .ok_or_else(|| "Le profil Desktop partagé est introuvable; vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR.".to_owned())?;
        let destination = crate::desktop_data::root()?.join("track-content.db");
        let legacy_local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        migrate_legacy_local_app_data_database(&destination, legacy_local_app_data.as_deref())?;
        Self::open_at(&local_app_data)
    }

    pub(crate) fn open_at(local_app_data: &std::path::Path) -> Result<Self, String> {
        let app_data_dir = local_app_data.join("TrackContent");
        let data_dir = app_data_dir.join("Desktop");
        fs::create_dir_all(&data_dir).map_err(|error| {
            format!("Impossible de créer le dossier de données Desktop : {error}")
        })?;

        let database_path = data_dir.join("track-content.db");
        let legacy_path = app_data_dir
            .join("NativePrototype")
            .join("track-content.db");
        if !database_path.exists() && legacy_path.is_file() {
            copy_legacy_database(&legacy_path, &database_path, "Migration NativePrototype")?;
        }
        let mut connection = Connection::open(&database_path)
            .map_err(|error| format!("Impossible d’ouvrir la base locale Desktop : {error}"))?;
        connection
            .busy_timeout(std::time::Duration::from_secs(10))
            .map_err(|error| format!("Impossible de configurer l’attente SQLite : {error}"))?;
        let current_schema_version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| format!("Impossible de lire la version du schéma local : {error}"))?;
        if current_schema_version > CURRENT_SCHEMA_VERSION {
            return Err(format!(
                "La version du schéma local ({current_schema_version}) est plus récente que celle prise en charge ({CURRENT_SCHEMA_VERSION}); mettez Desktop à jour avant d’ouvrir cette base."
            ));
        }
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|error| format!("Impossible d’activer le journal SQLite : {error}"))?;
        connection
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 CREATE TABLE IF NOT EXISTS runs (
                   run_id TEXT PRIMARY KEY,
                   project_id TEXT,
                   project_title TEXT NOT NULL,
                   recipe_id TEXT NOT NULL,
                   recipe_version INTEGER NOT NULL,
                   status TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   worker_pid INTEGER,
                   plan_json TEXT NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS tasks (
                   run_id TEXT NOT NULL REFERENCES runs(run_id) ON DELETE CASCADE,
                   task_id TEXT NOT NULL,
                   sequence INTEGER NOT NULL,
                   status TEXT NOT NULL,
                   task_json TEXT NOT NULL,
                   PRIMARY KEY (run_id, task_id)
                 );
                 CREATE TABLE IF NOT EXISTS agent_task_claims (
                   run_id TEXT NOT NULL,
                   task_id TEXT NOT NULL,
                   agent_id TEXT NOT NULL,
                   claimed_at_ms INTEGER NOT NULL,
                   lease_expires_at_ms INTEGER NOT NULL,
                   PRIMARY KEY (run_id, task_id),
                   FOREIGN KEY (run_id, task_id) REFERENCES tasks(run_id, task_id) ON DELETE CASCADE
                 );
                 CREATE INDEX IF NOT EXISTS agent_task_claims_expiry ON agent_task_claims(lease_expires_at_ms);
                 CREATE TABLE IF NOT EXISTS app_settings (
                   setting_key TEXT PRIMARY KEY,
                   value_json TEXT NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS projects (
                   project_id TEXT PRIMARY KEY,
                   title TEXT NOT NULL,
                   current_revision INTEGER NOT NULL DEFAULT 1,
                   source TEXT NOT NULL DEFAULT 'native',
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL,
                   archived_at_ms INTEGER
                 );
                 CREATE TABLE IF NOT EXISTS project_revisions (
                   project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
                   revision INTEGER NOT NULL,
                   title TEXT NOT NULL,
                   content_json TEXT NOT NULL,
                   source TEXT NOT NULL,
                   source_fingerprint TEXT,
                   created_at_ms INTEGER NOT NULL,
                   PRIMARY KEY (project_id, revision)
                 );
                 CREATE TABLE IF NOT EXISTS capcut_links (
                   project_id TEXT PRIMARY KEY REFERENCES projects(project_id) ON DELETE CASCADE,
                   draft_id TEXT UNIQUE,
                   studio_title TEXT NOT NULL,
                   capcut_title TEXT NOT NULL,
                   linked_at_ms INTEGER NOT NULL,
                   CHECK (studio_title = capcut_title)
                 );
                 CREATE TABLE IF NOT EXISTS audacity_links (
                   project_id TEXT PRIMARY KEY REFERENCES projects(project_id) ON DELETE CASCADE,
                   draft_id TEXT NOT NULL,
                   project_title TEXT NOT NULL,
                   project_path TEXT NOT NULL,
                   path_key TEXT NOT NULL UNIQUE,
                   fingerprint TEXT NOT NULL,
                   app_version TEXT NOT NULL,
                   selected_track_id TEXT NOT NULL,
                   selected_track_name TEXT NOT NULL,
                   watcher_enabled INTEGER NOT NULL DEFAULT 0,
                   linked_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS media_assets (
                   asset_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
                   name TEXT NOT NULL,
                   kind TEXT NOT NULL,
                   fingerprint TEXT NOT NULL,
                   storage_ref TEXT NOT NULL,
                   metadata_json TEXT NOT NULL,
                   derived_asset_ids_json TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL,
                   UNIQUE (project_id, fingerprint)
                 );
                 CREATE TABLE IF NOT EXISTS operations (
                   operation_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
                   draft_id TEXT,
                   tool_id TEXT NOT NULL,
                   status TEXT NOT NULL,
                   settings_json TEXT NOT NULL,
                   inputs_json TEXT NOT NULL,
                   outputs_json TEXT NOT NULL,
                   error TEXT,
                   created_at_ms INTEGER NOT NULL,
                   started_at_ms INTEGER,
                   completed_at_ms INTEGER,
                   duration_ms INTEGER
                 );
                 CREATE TABLE IF NOT EXISTS visual_variation_watchers (
                   project_id TEXT PRIMARY KEY REFERENCES projects(project_id) ON DELETE CASCADE,
                   watcher_id TEXT NOT NULL UNIQUE,
                   draft_id TEXT NOT NULL,
                   project_title TEXT NOT NULL,
                   media_ids_json TEXT NOT NULL,
                   enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0,1)),
                   status TEXT NOT NULL DEFAULT 'stopped',
                   last_source_fingerprint TEXT NOT NULL DEFAULT '',
                   pending_fingerprint TEXT NOT NULL DEFAULT '',
                   stable_count INTEGER NOT NULL DEFAULT 0,
                   last_operation_id TEXT,
                   last_result_json TEXT,
                   approval_id TEXT,
                   approved_at_ms INTEGER,
                   error TEXT NOT NULL DEFAULT '',
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS visual_variation_watchers_enabled
                   ON visual_variation_watchers(enabled, updated_at_ms);
                 CREATE TABLE IF NOT EXISTS visual_variation_watcher_service (
                   singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
                   owner_token TEXT NOT NULL,
                   worker_pid INTEGER NOT NULL,
                   heartbeat_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS artifacts (
                   artifact_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES projects(project_id) ON DELETE CASCADE,
                   tool_id TEXT NOT NULL,
                   kind TEXT NOT NULL,
                   name TEXT NOT NULL,
                   mime_type TEXT NOT NULL,
                   storage_ref TEXT NOT NULL,
                   sha256 TEXT NOT NULL,
                   prompt TEXT,
                   metadata_json TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS artifacts_project_updated ON artifacts(project_id, updated_at_ms DESC);
                 CREATE INDEX IF NOT EXISTS operations_project_created ON operations(project_id, created_at_ms DESC);
                 CREATE TABLE IF NOT EXISTS import_receipts (
                   import_id TEXT PRIMARY KEY,
                   source_kind TEXT NOT NULL,
                   source_fingerprint TEXT NOT NULL,
                   source_ref TEXT NOT NULL,
                   report_json TEXT NOT NULL,
                   imported_at_ms INTEGER NOT NULL,
                   UNIQUE (source_kind, source_fingerprint)
                 );
                 CREATE TABLE IF NOT EXISTS project_registry (
                   folder_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL UNIQUE,
                   title TEXT NOT NULL,
                   draft_id TEXT UNIQUE,
                   archived INTEGER NOT NULL CHECK (archived IN (0,1)),
                   link_status TEXT NOT NULL CHECK (link_status IN ('verified','blocked','missing','archived_unavailable')),
                   observed_capcut_title TEXT,
                   link_issue TEXT,
                   source_fingerprint TEXT NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS project_registry_sync_receipts (
                   source_fingerprint TEXT PRIMARY KEY,
                   receipt_json TEXT NOT NULL,
                   applied_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS browser_storage_entries (
                   entry_id TEXT PRIMARY KEY,
                   source_fingerprint TEXT NOT NULL,
                   storage_kind TEXT NOT NULL,
                   database_name TEXT NOT NULL,
                   store_name TEXT NOT NULL,
                   key_fingerprint TEXT NOT NULL,
                   key_json TEXT NOT NULL,
                   value_json TEXT NOT NULL,
                   imported_at_ms INTEGER NOT NULL,
                   UNIQUE(source_fingerprint,storage_kind,database_name,store_name,key_fingerprint)
                 );
                 CREATE INDEX IF NOT EXISTS browser_storage_import ON browser_storage_entries(source_fingerprint,storage_kind);
                 CREATE TABLE IF NOT EXISTS browser_storage_databases (
                   source_fingerprint TEXT NOT NULL,
                   database_name TEXT NOT NULL,
                   version INTEGER NOT NULL CHECK (version > 0),
                   imported_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(source_fingerprint,database_name)
                 );
                 CREATE TABLE IF NOT EXISTS browser_storage_stores (
                   source_fingerprint TEXT NOT NULL,
                   database_name TEXT NOT NULL,
                   store_name TEXT NOT NULL,
                   key_path_json TEXT NOT NULL,
                   auto_increment INTEGER NOT NULL CHECK (auto_increment IN (0,1)),
                   imported_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(source_fingerprint,database_name,store_name),
                   FOREIGN KEY(source_fingerprint,database_name)
                     REFERENCES browser_storage_databases(source_fingerprint,database_name) ON DELETE CASCADE
                 );
                 CREATE INDEX IF NOT EXISTS browser_storage_stores_import ON browser_storage_stores(source_fingerprint);
                 CREATE TABLE IF NOT EXISTS browser_import_files (
                   source_fingerprint TEXT NOT NULL,
                   sha256 TEXT NOT NULL,
                   mime_type TEXT NOT NULL,
                   size_bytes INTEGER NOT NULL,
                   storage_ref TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(source_fingerprint,sha256)
                 );
                 CREATE TABLE IF NOT EXISTS site_jobs (
                   job_id TEXT PRIMARY KEY,
                   request_id TEXT NOT NULL UNIQUE,
                   project_id TEXT NOT NULL,
                   provider TEXT NOT NULL,
                   action TEXT NOT NULL,
                   request_json TEXT NOT NULL,
                   status TEXT NOT NULL,
                   status_message TEXT NOT NULL DEFAULT '',
                   failure_code TEXT,
                   outputs_json TEXT,
                   submission_uncertain INTEGER NOT NULL DEFAULT 0,
                   pause_requested INTEGER NOT NULL DEFAULT 0,
                   cancel_requested INTEGER NOT NULL DEFAULT 0,
                   created_at_ms INTEGER NOT NULL,
                   started_at_ms INTEGER,
                   completed_at_ms INTEGER,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS site_jobs_queue ON site_jobs(status,created_at_ms,job_id);
                 CREATE INDEX IF NOT EXISTS site_jobs_project ON site_jobs(project_id,created_at_ms DESC);
                 CREATE TABLE IF NOT EXISTS site_ui_requests (
                   request_id TEXT PRIMARY KEY,
                   provider TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   consumed_at_ms INTEGER
                 );
                  CREATE TABLE IF NOT EXISTS browser_media_operations (
                    operation_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                    draft_id TEXT,
                    tool_id TEXT NOT NULL CHECK(tool_id = 'sites-browser'),
                    operation_json TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                  );
                  CREATE INDEX IF NOT EXISTS browser_media_operations_project_created
                    ON browser_media_operations(project_id, created_at_ms DESC, operation_id);
                  CREATE TABLE IF NOT EXISTS browser_media_artifacts (
                    artifact_id TEXT PRIMARY KEY,
                    operation_id TEXT NOT NULL REFERENCES browser_media_operations(operation_id) ON DELETE CASCADE,
                    project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                    tool_id TEXT NOT NULL CHECK(tool_id = 'sites-browser'),
                    kind TEXT NOT NULL,
                    sha256 TEXT NOT NULL,
                    artifact_json TEXT NOT NULL,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                  );
                  CREATE INDEX IF NOT EXISTS browser_media_artifacts_project_updated
                    ON browser_media_artifacts(project_id, updated_at_ms DESC, artifact_id);
                 ",
            )
            .map_err(|error| format!("Impossible de préparer la base locale : {error}"))?;
        ensure_worker_pid_column(&connection)?;
        ensure_project_id_column(&connection)?;
        ensure_nullable_project_registry_draft_id(&connection)?;
        connection
            .execute("CREATE INDEX IF NOT EXISTS runs_project_created ON runs(project_id, created_at_ms DESC)", [])
            .map_err(|error| format!("Impossible d’indexer les plans par projet : {error}"))?;
        if current_schema_version < 4 {
            connection
                .pragma_update(None, "user_version", 4)
                .map_err(|error| {
                    format!("Impossible de mettre à jour la version du schéma local : {error}")
                })?;
        }
        if current_schema_version < 5 {
            connection.execute_batch(
            "BEGIN IMMEDIATE;
             CREATE TABLE IF NOT EXISTS studio_renders (
               render_id TEXT PRIMARY KEY,
               project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
               name TEXT NOT NULL,
               created_at_ms INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS studio_renders_project ON studio_renders(project_id,created_at_ms DESC);
             CREATE TABLE IF NOT EXISTS studio_versions (
               version_id TEXT PRIMARY KEY,
               render_id TEXT NOT NULL REFERENCES studio_renders(render_id) ON DELETE RESTRICT,
               version_number INTEGER NOT NULL CHECK(version_number > 0),
               previous_version_id TEXT REFERENCES studio_versions(version_id) ON DELETE RESTRICT,
               storage_path TEXT NOT NULL UNIQUE,
               sha256 TEXT NOT NULL CHECK(length(sha256)=64),
               duration_us INTEGER NOT NULL CHECK(duration_us >= 0),
               width INTEGER NOT NULL CHECK(width > 0),
               height INTEGER NOT NULL CHECK(height > 0),
               frame_count INTEGER NOT NULL CHECK(frame_count > 0),
               fps_num INTEGER NOT NULL CHECK(fps_num > 0),
               fps_den INTEGER NOT NULL CHECK(fps_den > 0),
               time_base_num INTEGER NOT NULL CHECK(time_base_num > 0),
               time_base_den INTEGER NOT NULL CHECK(time_base_den > 0),
               codec TEXT NOT NULL,
               origin TEXT NOT NULL,
               artifact_id TEXT,
               request_id TEXT NOT NULL UNIQUE,
               correction_batch_id TEXT,
               created_at_ms INTEGER NOT NULL,
               UNIQUE(render_id,version_number)
             );
             CREATE INDEX IF NOT EXISTS studio_versions_render ON studio_versions(render_id,version_number DESC);
             CREATE TABLE IF NOT EXISTS studio_comments (
               comment_id TEXT PRIMARY KEY,
               version_id TEXT NOT NULL REFERENCES studio_versions(version_id) ON DELETE RESTRICT,
               frame_index INTEGER NOT NULL CHECK(frame_index >= 0),
               pts INTEGER NOT NULL,
               time_base_num INTEGER NOT NULL CHECK(time_base_num > 0),
               time_base_den INTEGER NOT NULL CHECK(time_base_den > 0),
               timestamp_us INTEGER NOT NULL CHECK(timestamp_us >= 0),
               proof_path TEXT NOT NULL,
               proof_sha256 TEXT NOT NULL CHECK(length(proof_sha256)=64),
               body TEXT NOT NULL,
               status TEXT NOT NULL CHECK(status IN ('needs_correction','sent','in_progress','to_verify','resolved','blocked','withdrawn')),
               revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0),
               selected_for_batch INTEGER NOT NULL DEFAULT 0 CHECK(selected_for_batch IN (0,1)),
               created_at_ms INTEGER NOT NULL,
               updated_at_ms INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS studio_comments_version ON studio_comments(version_id,timestamp_us,created_at_ms);
             CREATE TABLE IF NOT EXISTS studio_comment_revisions (
               comment_id TEXT NOT NULL REFERENCES studio_comments(comment_id) ON DELETE RESTRICT,
               revision INTEGER NOT NULL,
               body TEXT NOT NULL,
               actor TEXT NOT NULL,
               created_at_ms INTEGER NOT NULL,
               PRIMARY KEY(comment_id,revision)
             );
             CREATE TABLE IF NOT EXISTS studio_correction_batches (
               batch_id TEXT PRIMARY KEY,
               request_id TEXT NOT NULL UNIQUE,
               project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
               base_version_id TEXT NOT NULL REFERENCES studio_versions(version_id) ON DELETE RESTRICT,
               general_instruction TEXT NOT NULL,
               status TEXT NOT NULL CHECK(status IN ('pending','claimed','submitted','partial','released')),
               agent_id TEXT,
               lease_expires_at_ms INTEGER,
               created_at_ms INTEGER NOT NULL,
               updated_at_ms INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS studio_batches_queue ON studio_correction_batches(project_id,status,created_at_ms,batch_id);
             CREATE TABLE IF NOT EXISTS studio_correction_items (
               batch_id TEXT NOT NULL REFERENCES studio_correction_batches(batch_id) ON DELETE RESTRICT,
               comment_id TEXT NOT NULL REFERENCES studio_comments(comment_id) ON DELETE RESTRICT,
               comment_revision INTEGER NOT NULL,
               frozen_comment_json TEXT NOT NULL,
               result_status TEXT,
               explanation TEXT,
               verification_frame_index INTEGER,
               verification_pts INTEGER,
               verification_time_us INTEGER,
               blocked_reason TEXT,
               updated_at_ms INTEGER NOT NULL,
               PRIMARY KEY(batch_id,comment_id)
             );
             CREATE TABLE IF NOT EXISTS studio_drafts (
               project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE CASCADE,
               version_id TEXT NOT NULL REFERENCES studio_versions(version_id) ON DELETE CASCADE,
               frame_index INTEGER NOT NULL CHECK(frame_index >= 0),
               pts INTEGER NOT NULL,
               time_base_num INTEGER NOT NULL CHECK(time_base_num > 0),
               time_base_den INTEGER NOT NULL CHECK(time_base_den > 0),
               timestamp_us INTEGER NOT NULL CHECK(timestamp_us >= 0),
               proof_path TEXT NOT NULL,
               proof_sha256 TEXT NOT NULL,
               body TEXT NOT NULL,
               updated_at_ms INTEGER NOT NULL,
               PRIMARY KEY(project_id,version_id)
             );
             CREATE TABLE IF NOT EXISTS studio_events (
               event_id INTEGER PRIMARY KEY AUTOINCREMENT,
               project_id TEXT NOT NULL,
               entity_type TEXT NOT NULL,
               entity_id TEXT NOT NULL,
               actor TEXT NOT NULL,
               event_type TEXT NOT NULL,
               payload_json TEXT NOT NULL,
               created_at_ms INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS studio_events_project ON studio_events(project_id,event_id);
             PRAGMA user_version = 5;
             COMMIT;",
            )
            .map_err(|error| format!("Impossible de migrer la base de revue du Studio : {error}"))?;
        }
        if current_schema_version < 6 {
            connection.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE IF NOT EXISTS studio_design_boards (
                   project_id TEXT PRIMARY KEY REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0),
                   approved_revision INTEGER,
                   approved_at_ms INTEGER,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS studio_design_scenes (
                   scene_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   sequence INTEGER NOT NULL CHECK(sequence > 0),
                   title TEXT NOT NULL,
                   state TEXT NOT NULL CHECK(state IN ('preparing','proposal')),
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL,
                   UNIQUE(project_id,sequence)
                 );
                 CREATE INDEX IF NOT EXISTS studio_design_scenes_order ON studio_design_scenes(project_id,sequence);
                 CREATE TABLE IF NOT EXISTS studio_design_frames (
                   frame_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   scene_id TEXT NOT NULL REFERENCES studio_design_scenes(scene_id) ON DELETE RESTRICT,
                   sequence INTEGER NOT NULL CHECK(sequence > 0),
                   created_at_ms INTEGER NOT NULL,
                   UNIQUE(scene_id,sequence)
                 );
                 CREATE INDEX IF NOT EXISTS studio_design_frames_order ON studio_design_frames(scene_id,sequence);
                 CREATE TABLE IF NOT EXISTS studio_design_revisions (
                   revision_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   frame_id TEXT NOT NULL REFERENCES studio_design_frames(frame_id) ON DELETE RESTRICT,
                   revision_number INTEGER NOT NULL CHECK(revision_number > 0),
                   previous_revision_id TEXT REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT,
                   storage_path TEXT NOT NULL,
                   sha256 TEXT NOT NULL CHECK(length(sha256)=64),
                   mime_type TEXT NOT NULL CHECK(mime_type IN ('image/png','image/jpeg','image/webp')),
                   width INTEGER NOT NULL CHECK(width > 0),
                   height INTEGER NOT NULL CHECK(height > 0),
                   intent TEXT NOT NULL,
                   visual_rationale TEXT NOT NULL,
                   motion_plan TEXT NOT NULL,
                   decision_status TEXT NOT NULL CHECK(decision_status IN ('proposed','accepted')),
                   origin TEXT NOT NULL CHECK(origin IN ('agent','user')),
                   agent_id TEXT,
                   request_id TEXT NOT NULL,
                   request_sha256 TEXT NOT NULL CHECK(length(request_sha256)=64),
                   claim_id TEXT,
                   response_explanation TEXT,
                   created_at_ms INTEGER NOT NULL,
                   UNIQUE(frame_id,revision_number),
                   UNIQUE(project_id,request_id)
                 );
                 CREATE INDEX IF NOT EXISTS studio_design_revisions_frame ON studio_design_revisions(frame_id,revision_number DESC);
                 CREATE TABLE IF NOT EXISTS studio_design_comments (
                   comment_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   revision_id TEXT NOT NULL REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT,
                   kind TEXT NOT NULL CHECK(kind IN ('correct','redo','note')),
                   anchor_type TEXT NOT NULL CHECK(anchor_type IN ('general','point','region')),
                   anchor_json TEXT NOT NULL,
                   body TEXT NOT NULL,
                   status TEXT NOT NULL CHECK(status IN ('pending','in_progress','to_verify','resolved','blocked','open')),
                   revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0),
                   corrected_revision_id TEXT REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT,
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS studio_design_comments_revision ON studio_design_comments(revision_id,created_at_ms);
                 CREATE INDEX IF NOT EXISTS studio_design_comments_queue ON studio_design_comments(project_id,status,created_at_ms);
                 CREATE TABLE IF NOT EXISTS studio_design_comment_revisions (
                   comment_id TEXT NOT NULL REFERENCES studio_design_comments(comment_id) ON DELETE RESTRICT,
                   revision INTEGER NOT NULL,
                   body TEXT NOT NULL,
                   anchor_json TEXT NOT NULL,
                   actor TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(comment_id,revision)
                 );
                 CREATE TABLE IF NOT EXISTS studio_design_claims (
                   claim_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   comment_id TEXT NOT NULL REFERENCES studio_design_comments(comment_id) ON DELETE RESTRICT,
                   comment_revision INTEGER NOT NULL,
                   agent_id TEXT NOT NULL,
                   status TEXT NOT NULL CHECK(status IN ('claimed','working','submitted','released','expired')),
                   lease_expires_at_ms INTEGER NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL,
                   submitted_revision_id TEXT REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT
                 );
                 CREATE INDEX IF NOT EXISTS studio_design_claim_queue ON studio_design_claims(project_id,status,created_at_ms);
                 CREATE UNIQUE INDEX IF NOT EXISTS studio_design_one_live_claim ON studio_design_claims(comment_id) WHERE status IN ('claimed','working');
                 CREATE TABLE IF NOT EXISTS studio_design_drafts (
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE CASCADE,
                   revision_id TEXT NOT NULL REFERENCES studio_design_revisions(revision_id) ON DELETE CASCADE,
                   body TEXT NOT NULL,
                   kind TEXT NOT NULL CHECK(kind IN ('correct','redo','note')),
                   anchor_type TEXT NOT NULL CHECK(anchor_type IN ('general','point','region')),
                   anchor_json TEXT NOT NULL,
                   updated_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(project_id,revision_id)
                 );
                 CREATE TABLE IF NOT EXISTS studio_design_requests (
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   request_id TEXT NOT NULL,
                   request_sha256 TEXT NOT NULL CHECK(length(request_sha256)=64),
                   response_json TEXT NOT NULL,
                   created_at_ms INTEGER NOT NULL,
                   PRIMARY KEY(project_id,request_id)
                 );
                 PRAGMA user_version = 6;
                 COMMIT;",
            )
            .map_err(|error| format!("Impossible de migrer la planche de conception du Studio : {error}"))?;
        }
        if current_schema_version < 7 {
            connection.execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE TABLE IF NOT EXISTS studio_compositions (
                   composition_id TEXT PRIMARY KEY,
                   project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                   revision INTEGER NOT NULL CHECK(revision > 0),
                   payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
                   created_at_ms INTEGER NOT NULL,
                   updated_at_ms INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS studio_compositions_project
                   ON studio_compositions(project_id,updated_at_ms DESC,composition_id);
                 PRAGMA user_version = 7;
                 COMMIT;",
            )
            .map_err(|error| format!("Impossible de migrer les compositions du Studio : {error}"))?;
        }
        if current_schema_version < 8 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE IF NOT EXISTS studio_script_visual_documents (
                       project_id TEXT PRIMARY KEY REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL UNIQUE,
                       revision INTEGER NOT NULL CHECK(revision > 0),
                       payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
                       created_at_ms INTEGER NOT NULL,
                       updated_at_ms INTEGER NOT NULL
                     );
                     CREATE TABLE IF NOT EXISTS studio_script_visual_transfers (
                       placement_id TEXT PRIMARY KEY,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE CASCADE,
                       target_composition_id TEXT NOT NULL REFERENCES studio_compositions(composition_id) ON DELETE RESTRICT,
                       target_composition_revision INTEGER NOT NULL CHECK(target_composition_revision > 0),
                       receipt_json TEXT NOT NULL CHECK(json_valid(receipt_json)),
                       committed_at_ms INTEGER NOT NULL,
                       UNIQUE(document_id, placement_id)
                     );
                     CREATE INDEX IF NOT EXISTS studio_script_visual_transfers_project
                       ON studio_script_visual_transfers(project_id, committed_at_ms DESC);
                     PRAGMA user_version = 8;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de migrer Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 9 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE studio_script_visual_transfers_v9 (
                       placement_id TEXT PRIMARY KEY,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE RESTRICT,
                       target_composition_id TEXT NOT NULL REFERENCES studio_compositions(composition_id) ON DELETE RESTRICT,
                       target_composition_revision INTEGER NOT NULL CHECK(target_composition_revision > 0),
                       receipt_json TEXT NOT NULL CHECK(json_valid(receipt_json)),
                       committed_at_ms INTEGER NOT NULL,
                       UNIQUE(document_id, placement_id)
                     );
                     INSERT INTO studio_script_visual_transfers_v9
                       (placement_id, project_id, document_id, target_composition_id,
                        target_composition_revision, receipt_json, committed_at_ms)
                     SELECT placement_id, project_id, document_id, target_composition_id,
                            target_composition_revision, receipt_json, committed_at_ms
                     FROM studio_script_visual_transfers;
                     DROP TABLE studio_script_visual_transfers;
                     ALTER TABLE studio_script_visual_transfers_v9
                       RENAME TO studio_script_visual_transfers;
                     CREATE INDEX IF NOT EXISTS studio_script_visual_transfers_project
                       ON studio_script_visual_transfers(project_id, committed_at_ms DESC);
                     PRAGMA user_version = 9;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de sécuriser l’historique des transferts Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 10 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE IF NOT EXISTS studio_script_visual_transfer_operations (
                       placement_id TEXT PRIMARY KEY,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE RESTRICT,
                       target_composition_id TEXT NOT NULL REFERENCES studio_compositions(composition_id) ON DELETE RESTRICT,
                       request_json TEXT NOT NULL CHECK(json_valid(request_json)),
                       operation_json TEXT NOT NULL CHECK(json_valid(operation_json)),
                       reserved_clip_id TEXT NOT NULL UNIQUE,
                       status TEXT NOT NULL CHECK(status IN ('prepared','in_progress','committed','cancelled','undone','reconcile')),
                       worker_pid INTEGER,
                       worker_token TEXT,
                       created_at_ms INTEGER NOT NULL,
                       updated_at_ms INTEGER NOT NULL,
                       UNIQUE(document_id, placement_id)
                     );
                     CREATE INDEX IF NOT EXISTS studio_script_visual_operations_project
                       ON studio_script_visual_transfer_operations(project_id, updated_at_ms DESC);
                     PRAGMA user_version = 10;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de préparer la reprise durable des transferts Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 11 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE studio_script_visual_transfer_operations_v11 (
                       operation_id TEXT PRIMARY KEY,
                       placement_id TEXT NOT NULL,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE RESTRICT,
                       target_composition_id TEXT NOT NULL REFERENCES studio_compositions(composition_id) ON DELETE RESTRICT,
                       request_json TEXT NOT NULL CHECK(json_valid(request_json)),
                       request_sha256 TEXT NOT NULL DEFAULT '',
                       reserved_asset_id TEXT NOT NULL,
                       operation_json TEXT NOT NULL CHECK(json_valid(operation_json)),
                       reserved_clip_id TEXT NOT NULL UNIQUE,
                       status TEXT NOT NULL CHECK(status IN ('prepared','committed','cancelled','undone','reconcile')),
                       created_at_ms INTEGER NOT NULL,
                       updated_at_ms INTEGER NOT NULL,
                       UNIQUE(document_id, operation_id)
                     );
                     INSERT INTO studio_script_visual_transfer_operations_v11
                       (operation_id, placement_id, project_id, document_id, target_composition_id,
                        request_json, request_sha256, reserved_asset_id, operation_json,
                        reserved_clip_id, status, created_at_ms, updated_at_ms)
                     SELECT placement_id, placement_id, project_id, document_id, target_composition_id,
                            request_json, '', placement_id, operation_json, reserved_clip_id,
                            CASE WHEN status IN ('prepared','in_progress') THEN 'reconcile' ELSE status END,
                            created_at_ms, updated_at_ms
                     FROM studio_script_visual_transfer_operations;
                     DROP TABLE studio_script_visual_transfer_operations;
                     ALTER TABLE studio_script_visual_transfer_operations_v11
                       RENAME TO studio_script_visual_transfer_operations;
                     CREATE INDEX IF NOT EXISTS studio_script_visual_operations_project
                       ON studio_script_visual_transfer_operations(project_id, updated_at_ms DESC);
                     CREATE INDEX IF NOT EXISTS studio_script_visual_operations_placement
                       ON studio_script_visual_transfer_operations(project_id, document_id, placement_id, updated_at_ms DESC);
                     CREATE UNIQUE INDEX IF NOT EXISTS studio_script_visual_one_prepared_operation
                       ON studio_script_visual_transfer_operations(project_id, document_id, placement_id)
                       WHERE status = 'prepared';

                     CREATE TABLE studio_script_visual_transfers_v11 (
                       operation_id TEXT PRIMARY KEY,
                       placement_id TEXT NOT NULL,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE RESTRICT,
                       target_composition_id TEXT NOT NULL REFERENCES studio_compositions(composition_id) ON DELETE RESTRICT,
                       target_composition_revision INTEGER NOT NULL CHECK(target_composition_revision > 0),
                       receipt_json TEXT NOT NULL CHECK(json_valid(receipt_json)),
                       committed_at_ms INTEGER NOT NULL,
                       UNIQUE(document_id, operation_id)
                     );
                     INSERT INTO studio_script_visual_transfers_v11
                       (operation_id, placement_id, project_id, document_id, target_composition_id,
                        target_composition_revision, receipt_json, committed_at_ms)
                     SELECT placement_id, placement_id, project_id, document_id, target_composition_id,
                            target_composition_revision, receipt_json, committed_at_ms
                     FROM studio_script_visual_transfers;
                     DROP TABLE studio_script_visual_transfers;
                     ALTER TABLE studio_script_visual_transfers_v11
                       RENAME TO studio_script_visual_transfers;
                     CREATE INDEX IF NOT EXISTS studio_script_visual_transfers_project
                       ON studio_script_visual_transfers(project_id, committed_at_ms DESC);
                     CREATE INDEX IF NOT EXISTS studio_script_visual_transfers_placement
                       ON studio_script_visual_transfers(project_id, document_id, placement_id, committed_at_ms DESC);
                     PRAGMA user_version = 11;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de migrer les opérations de transfert Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 12 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     ALTER TABLE studio_script_visual_transfer_operations ADD COLUMN worker_pid INTEGER;
                     ALTER TABLE studio_script_visual_transfer_operations ADD COLUMN worker_token TEXT;
                     PRAGMA user_version = 12;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de préparer les transferts actifs de Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 13 {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| {
                    format!("Impossible de préparer la migration des durées de frames : {error}")
                })?;
            let duration_column_exists: bool = transaction
                .query_row(
                    "SELECT EXISTS (
                       SELECT 1 FROM pragma_table_info('studio_design_frames')
                       WHERE name = 'duration_us'
                     )",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de vérifier la colonne de durée des frames : {error}")
                })?;
            if !duration_column_exists {
                transaction
                    .execute_batch(
                        "ALTER TABLE studio_design_frames
                           ADD COLUMN duration_us INTEGER
                           CHECK (duration_us IS NULL OR (duration_us >= 10000 AND duration_us <= 21600000000));",
                    )
                    .map_err(|error| {
                        format!("Impossible d’ajouter les durées aux frames de conception : {error}")
                    })?;
            }
            transaction
                .pragma_update(None, "user_version", 13)
                .map_err(|error| {
                    format!("Impossible de versionner le schéma des durées de frames : {error}")
                })?;
            transaction.commit().map_err(|error| {
                format!("Impossible de terminer la migration des durées de frames : {error}")
            })?;
        }
        if current_schema_version < 14 {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| {
                    format!("Impossible de préparer la liaison des frames aux clips : {error}")
                })?;
            let clip_id_column_exists: bool = transaction
                .query_row(
                    "SELECT EXISTS (
                       SELECT 1 FROM pragma_table_info('studio_design_frames')
                       WHERE name = 'clip_id'
                     )",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de vérifier la colonne de liaison des frames : {error}")
                })?;
            if !clip_id_column_exists {
                transaction
                    .execute_batch(
                        "ALTER TABLE studio_design_frames
                           ADD COLUMN clip_id TEXT
                           CHECK (clip_id IS NULL OR length(trim(clip_id)) > 0);",
                    )
                    .map_err(|error| {
                        format!("Impossible d’ajouter la liaison clip aux frames : {error}")
                    })?;
            }
            transaction
                .pragma_update(None, "user_version", 14)
                .map_err(|error| {
                    format!("Impossible de versionner la liaison des frames aux clips : {error}")
                })?;
            transaction.commit().map_err(|error| {
                format!("Impossible de terminer la migration des liaisons de frames : {error}")
            })?;
        }
        if current_schema_version < 15 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE IF NOT EXISTS studio_script_visual_agent_imports (
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       request_id TEXT NOT NULL,
                       request_sha256 TEXT NOT NULL CHECK(length(request_sha256) = 64),
                       document_id TEXT NOT NULL REFERENCES studio_script_visual_documents(document_id) ON DELETE RESTRICT,
                       resulting_revision INTEGER NOT NULL CHECK(resulting_revision > 0),
                       committed_at_ms INTEGER NOT NULL,
                       PRIMARY KEY(project_id, request_id)
                     );
                     CREATE INDEX IF NOT EXISTS studio_script_visual_agent_imports_document
                       ON studio_script_visual_agent_imports(project_id, document_id, committed_at_ms DESC);
                     PRAGMA user_version = 15;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de préparer l’idempotence des recommandations Visuels du script : {error}")
                })?;
        }
        if current_schema_version < 16 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE INDEX IF NOT EXISTS studio_compositions_created_cursor
                       ON studio_compositions(project_id, created_at_ms, composition_id);
                     CREATE INDEX IF NOT EXISTS studio_script_visual_transfers_cursor
                       ON studio_script_visual_transfers(project_id, document_id, committed_at_ms DESC, operation_id DESC);
                     CREATE INDEX IF NOT EXISTS studio_script_visual_operations_cursor
                       ON studio_script_visual_transfer_operations(project_id, document_id, created_at_ms DESC, operation_id DESC);
                     PRAGMA user_version = 16;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de préparer les curseurs stables du Studio : {error}")
                })?;
        }
        if current_schema_version < 17 {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE IF NOT EXISTS local_media_probe_cache (
                       canonical_path TEXT PRIMARY KEY,
                       byte_len INTEGER NOT NULL CHECK(byte_len > 0),
                       modified_key TEXT NOT NULL,
                       extension TEXT NOT NULL,
                       kind TEXT NOT NULL CHECK(kind IN ('image', 'video', 'reference')),
                       media_sha256 TEXT NOT NULL CHECK(length(media_sha256) = 64),
                       duration_us INTEGER NOT NULL CHECK(duration_us >= 0),
                       width INTEGER NOT NULL CHECK(width >= 0),
                       height INTEGER NOT NULL CHECK(height >= 0),
                       fps_num INTEGER NOT NULL CHECK(fps_num >= 0),
                       fps_den INTEGER NOT NULL CHECK(fps_den > 0),
                       updated_at_ms INTEGER NOT NULL
                     );
                     PRAGMA user_version = 17;
                     COMMIT;",
                )
                .map_err(|error| {
                    format!("Impossible de préparer le cache local des sondes médias : {error}")
                })?;
        }
        if current_schema_version < 18 {
            migrate_script_visual_documents_per_chronology(&mut connection)?;
        }

        Ok(Self { connection })
    }

    pub fn save_plan(&mut self, plan: &RunPlan) -> Result<(), String> {
        let project_id = plan.project_id.as_deref().ok_or_else(|| {
            "project_id est obligatoire pour enregistrer un nouveau plan.".to_owned()
        })?;
        validate_project_binding(&self.connection, project_id, &plan.project_title)?;
        let plan_json = serde_json::to_string_pretty(plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| format!("Impossible de démarrer la transaction SQLite : {error}"))?;

        transaction.execute(
            "INSERT INTO runs (run_id, project_id, project_title, recipe_id, recipe_version, status, created_at_ms, worker_pid, plan_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![plan.run_id, plan.project_id, plan.project_title, plan.recipe_id, plan.recipe_version, plan.status, plan.created_at_ms, plan.worker_pid.map(i64::from), plan_json],
        ).map_err(|error| format!("Impossible d’enregistrer le plan : {error}"))?;
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task).map_err(|error| {
                format!("Impossible de sérialiser la tâche {} : {error}", task.id)
            })?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible d’enregistrer la tâche {} : {error}", task.id))?;
        }
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider le plan enregistré : {error}"))
    }

    /// Atomically claim a run so the desktop app and agent CLI cannot execute it twice.
    pub fn claim_run(&mut self, run_id: &str, worker_pid: u32) -> Result<RunPlan, String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver l’exécution : {error}"))?;
        let (current_status, stored_project_id, current_plan_json): (
            String,
            Option<String>,
            String,
        ) = transaction
            .query_row(
                "SELECT status, project_id, plan_json FROM runs WHERE run_id = ?1",
                [run_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if current_status == "running_checks" {
            return Err(format!("Le plan {run_id} est déjà en cours d’exécution."));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        ensure_run_project_consistency(&plan, stored_project_id.as_deref())?;
        ensure_plan_project_is_active(&transaction, &plan)?;
        plan.status = "running_checks".to_owned();
        plan.worker_pid = Some(worker_pid);
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = ?3, plan_json = ?4 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan.worker_pid.map(i64::from), plan_json],
        ).map_err(|error| format!("Impossible de réserver l’exécution : {error}"))?;
        if changed != 1 {
            return Err(format!("Le plan {run_id} est déjà en cours d’exécution."));
        }
        transaction
            .commit()
            .map_err(|error| format!("Impossible de confirmer la réservation : {error}"))
            .map(|()| plan)
    }

    pub fn save_progress(&mut self, plan: &RunPlan) -> Result<(), String> {
        let plan_json = serde_json::to_string_pretty(plan)
            .map_err(|error| format!("Impossible de sérialiser le plan : {error}"))?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|error| format!("Impossible de démarrer la transaction SQLite : {error}"))?;
        let stored_project_id: Option<String> = transaction
            .query_row(
                "SELECT project_id FROM runs WHERE run_id = ?1",
                [&plan.run_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier le projet du plan : {error}"))?;
        ensure_run_project_consistency(plan, stored_project_id.as_deref())?;
        let changed = transaction
            .execute(
                "UPDATE runs SET status = ?2, worker_pid = ?3, plan_json = ?4 WHERE run_id = ?1 AND project_id IS ?5",
                params![
                    plan.run_id,
                    plan.status,
                    plan.worker_pid.map(i64::from),
                    plan_json,
                    plan.project_id
                ],
            )
            .map_err(|error| format!("Impossible de mettre à jour le plan : {error}"))?;
        if changed != 1 {
            return Err(format!(
                "Le plan {} n’existe plus dans SQLite.",
                plan.run_id
            ));
        }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task).map_err(|error| {
                format!("Impossible de sérialiser la tâche {} : {error}", task.id)
            })?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id, task_id) DO UPDATE SET sequence = excluded.sequence, status = excluded.status, task_json = excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible de mettre à jour la tâche {} : {error}", task.id))?;
        }
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider la progression : {error}"))
    }

    /// Atomically accept one validated agent result and refresh dependency states.
    pub fn submit_agent_result(
        &mut self,
        run_id: &str,
        task_id: &str,
        contract: AgentOutputContract,
        result_json: &str,
        agent_id: Option<&str>,
    ) -> Result<RunPlan, String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver l’enregistrement du résultat : {error}")
            })?;
        let (run_status, stored_project_id, current_plan_json): (String, Option<String>, String) =
            transaction
                .query_row(
                    "SELECT status, project_id, plan_json FROM runs WHERE run_id = ?1",
                    [run_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if run_status == "running_checks" {
            return Err(format!(
                "Le plan {run_id} exécute encore ses contrôles locaux."
            ));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        ensure_run_project_consistency(&plan, stored_project_id.as_deref())?;
        ensure_plan_project_is_active(&transaction, &plan)?;
        if plan.run_id != run_id {
            return Err("L’identifiant interne du plan ne correspond pas à la demande.".to_owned());
        }
        let index = plan
            .tasks
            .iter()
            .position(|task| task.id == task_id)
            .ok_or_else(|| format!("Tâche inconnue dans le plan : {task_id}."))?;
        if plan.tasks[index].executor != ExecutorKind::AgentPlan {
            return Err(format!("La tâche {task_id} n’est pas une tâche agent."));
        }
        if plan.tasks[index].output_contract != Some(contract) {
            return Err(format!(
                "Le contrat de sortie ne correspond pas à la tâche {task_id}."
            ));
        }
        let now_ms = unix_time_ms();
        let active_claim: Option<(String, i64)> = transaction
            .query_row(
                "SELECT agent_id, lease_expires_at_ms FROM agent_task_claims WHERE run_id = ?1 AND task_id = ?2",
                params![run_id, task_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier la réservation de la tâche : {error}"))?;
        if let Some((owner, expires_at_ms)) = active_claim
            && expires_at_ms > now_ms
            && agent_id != Some(owner.as_str())
        {
            return Err(format!(
                "AGENT_TASK_ALREADY_CLAIMED: la tâche est réservée par un autre agent jusqu’à {expires_at_ms}."
            ));
        }
        if matches!(
            plan.tasks[index].status.as_str(),
            "completed" | "failed" | "blocked_dependency"
        ) {
            return Err(format!(
                "La tâche {task_id} est terminée ou bloquée; le résultat ne peut pas être accepté."
            ));
        }
        let unmet: Vec<String> = plan.tasks[index]
            .depends_on
            .iter()
            .filter(|dependency| {
                !plan
                    .tasks
                    .iter()
                    .any(|task| task.id == **dependency && task.status == "completed")
            })
            .cloned()
            .collect();
        if !unmet.is_empty() {
            return Err(format!(
                "La tâche {task_id} attend encore ses dépendances : {}.",
                unmet.join(", ")
            ));
        }

        plan.tasks[index].status = "completed".to_owned();
        plan.tasks[index].result = Some(result_json.to_owned());
        plan.tasks[index].error = None;
        plan.tasks[index].finished_at_ms = Some(now_ms);
        plan.tasks[index].duration_ms = None;

        refresh_agent_dependency_states(&mut plan);
        plan.worker_pid = None;
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan mis à jour : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = NULL, plan_json = ?3 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan_json],
        ).map_err(|error| format!("Impossible de mettre à jour le plan après le résultat : {error}"))?;
        if changed != 1 {
            return Err(format!(
                "Le plan {run_id} est en cours d’exécution ou n’existe plus."
            ));
        }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task).map_err(|error| {
                format!("Impossible de sérialiser la tâche {} : {error}", task.id)
            })?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id,task_id) DO UPDATE SET sequence=excluded.sequence,status=excluded.status,task_json=excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible d’enregistrer la tâche {} : {error}", task.id))?;
        }
        transaction
            .execute(
                "DELETE FROM agent_task_claims WHERE run_id = ?1 AND task_id = ?2",
                params![run_id, task_id],
            )
            .map_err(|error| {
                format!("Impossible de libérer la réservation après soumission : {error}")
            })?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider le résultat agent : {error}"))?;
        Ok(plan)
    }

    /// Atomically reserve one ready agent task. Repeating the claim as its owner extends the lease.
    pub fn claim_agent_task(
        &mut self,
        run_id: &str,
        task_id: &str,
        agent_id: &str,
        lease_seconds: u32,
    ) -> Result<AgentTaskClaim, String> {
        if agent_id.trim().is_empty() || agent_id.chars().count() > 120 {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: agent_id doit contenir de 1 à 120 caractères."
                    .to_owned(),
            );
        }
        if !(60..=3600).contains(&lease_seconds) {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: lease_seconds doit être compris entre 60 et 3600."
                    .to_owned(),
            );
        }
        let now_ms = unix_time_ms();
        let lease_expires_at_ms = now_ms.saturating_add(i64::from(lease_seconds) * 1000);
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver une tâche agent : {error}"))?;
        let (run_status, stored_project_id, plan_json): (String, Option<String>, String) =
            transaction
                .query_row(
                    "SELECT status, project_id, plan_json FROM runs WHERE run_id = ?1",
                    [run_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        let plan: RunPlan = serde_json::from_str(&plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        ensure_run_project_consistency(&plan, stored_project_id.as_deref())?;
        ensure_plan_project_is_active(&transaction, &plan)?;
        if run_status == "running_checks" {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: le plan exécute encore ses contrôles locaux.".to_owned(),
            );
        }
        let task = plan
            .tasks
            .iter()
            .find(|task| task.id == task_id)
            .ok_or_else(|| format!("AGENT_TASK_CLAIM_INVALID: tâche inconnue {task_id}."))?;
        if task.executor != ExecutorKind::AgentPlan
            || matches!(
                task.status.as_str(),
                "completed" | "failed" | "blocked_dependency"
            )
        {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: la tâche n’est pas ouverte à une réservation agent."
                    .to_owned(),
            );
        }
        if !task.depends_on.iter().all(|dependency| {
            plan.tasks
                .iter()
                .any(|candidate| candidate.id == *dependency && candidate.status == "completed")
        }) {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: les dépendances de cette tâche ne sont pas terminées."
                    .to_owned(),
            );
        }
        transaction
            .execute(
                "DELETE FROM agent_task_claims WHERE lease_expires_at_ms <= ?1",
                [now_ms],
            )
            .map_err(|error| {
                format!("Impossible de nettoyer les réservations expirées : {error}")
            })?;
        let existing: Option<(String, i64, i64)> = transaction
            .query_row(
                "SELECT agent_id, claimed_at_ms, lease_expires_at_ms FROM agent_task_claims WHERE run_id = ?1 AND task_id = ?2",
                params![run_id, task_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la réservation existante : {error}"))?;
        if let Some((owner, _, expires_at_ms)) = existing.as_ref()
            && *expires_at_ms > now_ms
            && owner.as_str() != agent_id
        {
            return Err(format!(
                "AGENT_TASK_ALREADY_CLAIMED: la tâche est réservée jusqu’à {expires_at_ms}."
            ));
        }
        let claimed_at_ms = existing
            .as_ref()
            .filter(|(owner, _, expires_at_ms)| {
                owner.as_str() == agent_id && *expires_at_ms > now_ms
            })
            .map(|(_, claimed_at_ms, _)| *claimed_at_ms)
            .unwrap_or(now_ms);
        transaction
            .execute(
                "INSERT INTO agent_task_claims(run_id,task_id,agent_id,claimed_at_ms,lease_expires_at_ms)
                 VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(run_id,task_id) DO UPDATE SET agent_id=excluded.agent_id,claimed_at_ms=excluded.claimed_at_ms,lease_expires_at_ms=excluded.lease_expires_at_ms",
                params![run_id, task_id, agent_id, claimed_at_ms, lease_expires_at_ms],
            )
            .map_err(|error| format!("Impossible d’enregistrer la réservation agent : {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider la réservation agent : {error}"))?;
        Ok(AgentTaskClaim {
            run_id: run_id.to_owned(),
            task_id: task_id.to_owned(),
            agent_id: agent_id.to_owned(),
            claimed_at_ms,
            lease_expires_at_ms,
        })
    }

    pub fn release_agent_task_claim(
        &mut self,
        run_id: &str,
        task_id: &str,
        agent_id: &str,
    ) -> Result<(), String> {
        let changed = self
            .connection
            .execute(
                "DELETE FROM agent_task_claims WHERE run_id = ?1 AND task_id = ?2 AND agent_id = ?3",
                params![run_id, task_id, agent_id],
            )
            .map_err(|error| format!("Impossible de libérer la réservation agent : {error}"))?;
        if changed != 1 {
            return Err(
                "AGENT_TASK_CLAIM_INVALID: la tâche n’est pas réservée par cet agent.".to_owned(),
            );
        }
        Ok(())
    }

    pub fn active_agent_task_claim(
        &self,
        run_id: &str,
        task_id: &str,
    ) -> Result<Option<AgentTaskClaim>, String> {
        let claim: Option<(String, i64, i64)> = self
            .connection
            .query_row(
                "SELECT agent_id, claimed_at_ms, lease_expires_at_ms FROM agent_task_claims WHERE run_id = ?1 AND task_id = ?2",
                params![run_id, task_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la réservation de la tâche : {error}"))?;
        Ok(
            claim.and_then(|(agent_id, claimed_at_ms, lease_expires_at_ms)| {
                (lease_expires_at_ms > unix_time_ms()).then(|| AgentTaskClaim {
                    run_id: run_id.to_owned(),
                    task_id: task_id.to_owned(),
                    agent_id,
                    claimed_at_ms,
                    lease_expires_at_ms,
                })
            }),
        )
    }

    /// Persist one explicit human decision for a review task after all of its dependencies complete.
    pub fn decide_human_review(
        &mut self,
        run_id: &str,
        task_id: &str,
        approved: bool,
        note: &str,
    ) -> Result<RunPlan, String> {
        let note = note.trim();
        if note.len() > 4_000 {
            return Err("La note de revue dépasse la limite de 4 000 caractères.".to_owned());
        }
        if !approved && note.is_empty() {
            return Err("Ajoute une note courte pour expliquer le refus du plan.".to_owned());
        }

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver la décision de revue : {error}"))?;
        let (run_status, stored_project_id, current_plan_json): (String, Option<String>, String) =
            transaction
                .query_row(
                    "SELECT status, project_id, plan_json FROM runs WHERE run_id = ?1",
                    [run_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        if run_status == "running_checks" {
            return Err(format!(
                "Le plan {run_id} exécute encore ses contrôles locaux."
            ));
        }
        let mut plan: RunPlan = serde_json::from_str(&current_plan_json)
            .map_err(|error| format!("Le plan {run_id} est illisible : {error}"))?;
        ensure_run_project_consistency(&plan, stored_project_id.as_deref())?;
        ensure_plan_project_is_active(&transaction, &plan)?;
        if plan.run_id != run_id {
            return Err("L’identifiant interne du plan ne correspond pas à la demande.".to_owned());
        }
        let index = plan
            .tasks
            .iter()
            .position(|task| task.id == task_id)
            .ok_or_else(|| format!("Tâche inconnue dans le plan : {task_id}."))?;
        if plan.tasks[index].executor != ExecutorKind::HumanReview {
            return Err(format!(
                "La tâche {task_id} n’est pas une tâche de revue humaine."
            ));
        }
        if plan.tasks[index].status != "awaiting_review" {
            return Err(format!(
                "La tâche {task_id} n’est pas prête pour une décision de revue."
            ));
        }
        let unmet: Vec<String> = plan.tasks[index]
            .depends_on
            .iter()
            .filter(|dependency| {
                !plan
                    .tasks
                    .iter()
                    .any(|task| task.id == **dependency && task.status == "completed")
            })
            .cloned()
            .collect();
        if !unmet.is_empty() {
            return Err(format!(
                "La revue {task_id} attend encore ses dépendances : {}.",
                unmet.join(", ")
            ));
        }

        plan.tasks[index].status = if approved { "completed" } else { "rejected" }.to_owned();
        plan.tasks[index].result = Some(
            serde_json::to_string_pretty(&serde_json::json!({
                "decision": if approved { "approved" } else { "rejected" },
                "note": note,
            }))
            .map_err(|error| format!("Impossible de sérialiser la décision de revue : {error}"))?,
        );
        plan.tasks[index].error = None;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        plan.tasks[index].finished_at_ms = Some(now_ms);
        refresh_agent_dependency_states(&mut plan);
        plan.worker_pid = None;
        let plan_json = serde_json::to_string_pretty(&plan)
            .map_err(|error| format!("Impossible de sérialiser le plan mis à jour : {error}"))?;
        let changed = transaction.execute(
            "UPDATE runs SET status = ?2, worker_pid = NULL, plan_json = ?3 WHERE run_id = ?1 AND status <> 'running_checks'",
            params![plan.run_id, plan.status, plan_json],
        ).map_err(|error| format!("Impossible d’enregistrer la décision de revue : {error}"))?;
        if changed != 1 {
            return Err(format!(
                "Le plan {run_id} est en cours d’exécution ou n’existe plus."
            ));
        }
        for task in &plan.tasks {
            let task_json = serde_json::to_string(task).map_err(|error| {
                format!("Impossible de sérialiser la tâche {} : {error}", task.id)
            })?;
            transaction.execute(
                "INSERT INTO tasks (run_id, task_id, sequence, status, task_json) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(run_id,task_id) DO UPDATE SET sequence=excluded.sequence,status=excluded.status,task_json=excluded.task_json",
                params![plan.run_id, task.id, task.sequence, task.status, task_json],
            ).map_err(|error| format!("Impossible de mettre à jour la tâche {} : {error}", task.id))?;
        }
        transaction
            .commit()
            .map_err(|error| format!("Impossible de confirmer la décision de revue : {error}"))?;
        Ok(plan)
    }

    pub fn load_plan(&self, run_id: &str) -> Result<RunPlan, String> {
        let (stored_project_id, plan_json): (Option<String>, String) = self
            .connection
            .query_row(
                "SELECT project_id, plan_json FROM runs WHERE run_id = ?1",
                [run_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| format!("Impossible de retrouver le plan {run_id} : {error}"))?;
        let plan: RunPlan = serde_json::from_str(&plan_json)
            .map_err(|error| format!("Le plan enregistré est illisible : {error}"))?;
        ensure_run_project_consistency(&plan, stored_project_id.as_deref())?;
        Ok(plan)
    }

    pub fn validate_plan_project(&self, plan: &RunPlan) -> Result<(), String> {
        let stored_project_id: Option<String> = self
            .connection
            .query_row(
                "SELECT project_id FROM runs WHERE run_id = ?1",
                [&plan.run_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier le projet du plan : {error}"))?;
        ensure_run_project_consistency(plan, stored_project_id.as_deref())?;
        ensure_plan_project_is_active(&self.connection, plan)
    }

    pub fn recover_interrupted(&mut self) -> Result<usize, String> {
        self.recover_interrupted_with(process_is_running)
    }

    fn recover_interrupted_with(
        &mut self,
        mut process_is_running: impl FnMut(u32) -> Result<bool, String>,
    ) -> Result<usize, String> {
        let running: Vec<(String, String, Option<i64>)> = {
            let mut statement = self.connection.prepare("SELECT run_id, plan_json, worker_pid FROM runs WHERE status = 'running_checks' AND project_id IS NOT NULL AND length(trim(project_id)) > 0 ORDER BY run_id")
                .map_err(|error| format!("Impossible de rechercher les opérations interrompues : {error}"))?;
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .map_err(|error| {
                    format!("Impossible de lire les opérations interrompues : {error}")
                })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| format!("Une opération interrompue est illisible : {error}"))?
        };
        let mut interrupted_plans = Vec::new();
        for (run_id, plan_json, worker_pid) in running {
            let pid = worker_pid.ok_or_else(|| {
                format!(
                    "Impossible de vérifier le worker du run {run_id} : aucun PID n’est enregistré."
                )
            })?;
            let pid = u32::try_from(pid)
                .map_err(|_| format!("Le PID enregistré pour {run_id} est invalide."))?;
            if process_is_running(pid)? {
                continue;
            }
            let mut plan: RunPlan = serde_json::from_str(&plan_json)
                .map_err(|error| format!("Le plan interrompu {run_id} est illisible : {error}"))?;
            for task in &mut plan.tasks {
                if task.status == "running" {
                    task.status = "interrupted".to_owned();
                }
            }
            plan.status = "interrupted".to_owned();
            plan.worker_pid = None;
            interrupted_plans.push(plan);
        }

        let mut recovered = 0;
        for plan in interrupted_plans {
            self.save_progress(&plan)?;
            recovered += 1;
        }
        Ok(recovered)
    }

    pub fn recent_runs(&self) -> Result<Vec<RunSummary>, String> {
        let mut statement = self.connection.prepare(
            "SELECT run_id, project_id, project_title, recipe_id, recipe_version, status, created_at_ms FROM runs ORDER BY created_at_ms DESC",
        ).map_err(|error| format!("Impossible de lire l’historique : {error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok(RunSummary {
                    run_id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_title: row.get(2)?,
                    recipe_id: row.get(3)?,
                    recipe_version: row.get(4)?,
                    status: row.get(5)?,
                    created_at_ms: row.get(6)?,
                })
            })
            .map_err(|error| format!("Impossible de parcourir l’historique : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une entrée de l’historique est illisible : {error}"))
    }

    pub fn recent_project_runs(
        &self,
        project_id: &str,
        limit: u32,
    ) -> Result<Vec<RunSummary>, String> {
        if !(1..=100).contains(&limit) {
            return Err("La limite d’historique doit être comprise entre 1 et 100.".to_owned());
        }
        let mut statement = self.connection.prepare(
            "SELECT run_id, project_id, project_title, recipe_id, recipe_version, status, created_at_ms
             FROM runs WHERE project_id = ?1 ORDER BY created_at_ms DESC, run_id LIMIT ?2",
        ).map_err(|error| format!("Impossible de lire l’historique du projet : {error}"))?;
        let rows = statement
            .query_map(params![project_id, i64::from(limit)], |row| {
                Ok(RunSummary {
                    run_id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_title: row.get(2)?,
                    recipe_id: row.get(3)?,
                    recipe_version: row.get(4)?,
                    status: row.get(5)?,
                    created_at_ms: row.get(6)?,
                })
            })
            .map_err(|error| format!("Impossible de parcourir l’historique du projet : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|error| {
            format!("Une entrée de l’historique du projet est illisible : {error}")
        })
    }

    pub fn project_result_counts(&self, project_id: &str) -> Result<(i64, i64), String> {
        self.connection
            .query_row(
                "SELECT
                   (SELECT COUNT(*) FROM operations WHERE project_id = ?1),
                   (SELECT COUNT(*) FROM artifacts WHERE project_id = ?1)",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| format!("Impossible de compter les résultats du projet : {error}"))
    }

    pub fn operation_summaries_page(
        &self,
        project_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<OperationSummary>, String> {
        let (offset, limit) = checked_page(offset, limit)?;
        let mut statement = self.connection.prepare(
            "SELECT operation_id,draft_id,tool_id,status,error IS NOT NULL,created_at_ms,duration_ms
             FROM operations WHERE project_id=?1 ORDER BY created_at_ms DESC,operation_id LIMIT ?2 OFFSET ?3",
        ).map_err(|error| format!("Impossible de préparer la page d’opérations : {error}"))?;
        let rows = statement
            .query_map(params![project_id, limit, offset], |row| {
                Ok(OperationSummary {
                    operation_id: row.get(0)?,
                    draft_id: row.get(1)?,
                    tool_id: row.get(2)?,
                    status: row.get(3)?,
                    has_error: row.get(4)?,
                    created_at_ms: row.get(5)?,
                    duration_ms: row.get(6)?,
                })
            })
            .map_err(|error| format!("Impossible de parcourir la page d’opérations : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une opération de la page est illisible : {error}"))
    }

    pub fn get_operation(
        &self,
        project_id: &str,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, String> {
        let row: Option<(
            String,
            String,
            Option<String>,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            i64,
            Option<i64>,
            Option<i64>,
            Option<i64>,
        )> = self
            .connection
            .query_row(
                "SELECT operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms
                 FROM operations WHERE project_id=?1 AND operation_id=?2",
                params![project_id, operation_id],
                |row| {
                    Ok((
                        row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?,
                        row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?,
                        row.get(10)?, row.get(11)?, row.get(12)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire l’opération {operation_id} : {error}"))?;
        row.map(|row| {
            Ok(OperationRecord {
                operation_id: row.0.clone(),
                project_id: row.1,
                draft_id: row.2,
                tool_id: row.3,
                status: row.4,
                settings: parse_record_json(&row.5, "settings", &row.0)?,
                inputs: parse_record_json(&row.6, "inputs", &row.0)?,
                outputs: parse_record_json(&row.7, "outputs", &row.0)?,
                error: row.8,
                created_at_ms: row.9,
                started_at_ms: row.10,
                completed_at_ms: row.11,
                duration_ms: row.12,
            })
        })
        .transpose()
    }

    pub fn artifact_summaries_page(
        &self,
        project_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<ArtifactSummary>, String> {
        let (offset, limit) = checked_page(offset, limit)?;
        let mut statement = self.connection.prepare(
            "SELECT artifact_id,tool_id,kind,name,mime_type,sha256,created_at_ms,updated_at_ms
             FROM artifacts WHERE project_id=?1 ORDER BY updated_at_ms DESC,artifact_id LIMIT ?2 OFFSET ?3",
        ).map_err(|error| format!("Impossible de préparer la page d’artefacts : {error}"))?;
        let rows = statement
            .query_map(params![project_id, limit, offset], |row| {
                Ok(ArtifactSummary {
                    artifact_id: row.get(0)?,
                    tool_id: row.get(1)?,
                    kind: row.get(2)?,
                    name: row.get(3)?,
                    mime_type: row.get(4)?,
                    sha256: row.get(5)?,
                    created_at_ms: row.get(6)?,
                    updated_at_ms: row.get(7)?,
                })
            })
            .map_err(|error| format!("Impossible de parcourir la page d’artefacts : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Un artefact de la page est illisible : {error}"))
    }

    pub fn get_artifact(
        &self,
        project_id: &str,
        artifact_id: &str,
    ) -> Result<Option<ArtifactRecord>, String> {
        let row: Option<(
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
            i64,
            i64,
        )> = self
            .connection
            .query_row(
                "SELECT artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms
                 FROM artifacts WHERE project_id=?1 AND artifact_id=?2",
                params![project_id, artifact_id],
                |row| {
                    Ok((
                        row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?,
                        row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?,
                        row.get(10)?, row.get(11)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire l’artefact {artifact_id} : {error}"))?;
        row.map(|row| {
            Ok(ArtifactRecord {
                artifact_id: row.0.clone(),
                project_id: row.1,
                tool_id: row.2,
                kind: row.3,
                name: row.4,
                mime_type: row.5,
                storage_ref: row.6,
                sha256: row.7,
                prompt: row.8,
                metadata: parse_record_json(&row.9, "metadata", &row.0)?,
                created_at_ms: row.10,
                updated_at_ms: row.11,
            })
        })
        .transpose()
    }

    pub fn list_operations(&self, project_id: &str) -> Result<Vec<OperationRecord>, String> {
        let mut statement = self.connection.prepare(
            "SELECT operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms
             FROM operations WHERE project_id=?1 ORDER BY created_at_ms DESC,operation_id",
        ).map_err(|error| format!("Impossible de préparer la liste des opérations : {error}"))?;
        let rows = statement
            .query_map([project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, i64>(9)?,
                    row.get::<_, Option<i64>>(10)?,
                    row.get::<_, Option<i64>>(11)?,
                    row.get::<_, Option<i64>>(12)?,
                ))
            })
            .map_err(|error| format!("Impossible de parcourir les opérations : {error}"))?;
        let rows = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une opération locale est illisible : {error}"))?;
        let mut operations = rows
            .into_iter()
            .map(|row| {
                let operation_id = row.0.clone();
                Ok(OperationRecord {
                    operation_id,
                    project_id: row.1,
                    draft_id: row.2,
                    tool_id: row.3,
                    status: row.4,
                    settings: parse_record_json(&row.5, "settings", &row.0)?,
                    inputs: parse_record_json(&row.6, "inputs", &row.0)?,
                    outputs: parse_record_json(&row.7, "outputs", &row.0)?,
                    error: row.8,
                    created_at_ms: row.9,
                    started_at_ms: row.10,
                    completed_at_ms: row.11,
                    duration_ms: row.12,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut browser_statement = self
            .connection
            .prepare(
                "SELECT operation_json FROM browser_media_operations
                 WHERE project_id=?1 ORDER BY created_at_ms DESC,operation_id",
            )
            .map_err(|error| {
                format!("Impossible de préparer les opérations média du navigateur : {error}")
            })?;
        let browser_rows = browser_statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(|error| {
                format!("Impossible de parcourir les opérations média du navigateur : {error}")
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| {
                format!("Une opération média du navigateur est illisible : {error}")
            })?;
        for json in browser_rows {
            let operation: OperationRecord = serde_json::from_str(&json).map_err(|error| {
                format!("Une opération média du navigateur est illisible : {error}")
            })?;
            if operations
                .iter()
                .any(|existing| existing.operation_id == operation.operation_id)
            {
                return Err(format!(
                    "L’identifiant d’opération {} existe dans deux catalogues locaux.",
                    operation.operation_id
                ));
            }
            operations.push(operation);
        }
        operations.sort_by(|left, right| {
            right
                .created_at_ms
                .cmp(&left.created_at_ms)
                .then_with(|| left.operation_id.cmp(&right.operation_id))
        });
        Ok(operations)
    }

    pub fn list_artifacts(&self, project_id: &str) -> Result<Vec<ArtifactRecord>, String> {
        let mut statement = self.connection.prepare(
            "SELECT artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms
             FROM artifacts WHERE project_id=?1 ORDER BY updated_at_ms DESC,artifact_id",
        ).map_err(|error| format!("Impossible de préparer la liste des artefacts : {error}"))?;
        let rows = statement
            .query_map([project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                ))
            })
            .map_err(|error| format!("Impossible de parcourir les artefacts : {error}"))?;
        let rows = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Un artefact local est illisible : {error}"))?;
        let mut artifacts = rows
            .into_iter()
            .map(|row| {
                let artifact_id = row.0.clone();
                Ok(ArtifactRecord {
                    artifact_id,
                    project_id: row.1,
                    tool_id: row.2,
                    kind: row.3,
                    name: row.4,
                    mime_type: row.5,
                    storage_ref: row.6,
                    sha256: row.7,
                    prompt: row.8,
                    metadata: parse_record_json(&row.9, "metadata", &row.0)?,
                    created_at_ms: row.10,
                    updated_at_ms: row.11,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut browser_statement = self
            .connection
            .prepare(
                "SELECT artifact_json FROM browser_media_artifacts
                 WHERE project_id=?1 ORDER BY updated_at_ms DESC,artifact_id",
            )
            .map_err(|error| {
                format!("Impossible de préparer les artefacts média du navigateur : {error}")
            })?;
        let browser_rows = browser_statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(|error| {
                format!("Impossible de parcourir les artefacts média du navigateur : {error}")
            })?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Un artefact média du navigateur est illisible : {error}"))?;
        for json in browser_rows {
            let artifact: ArtifactRecord = serde_json::from_str(&json).map_err(|error| {
                format!("Un artefact média du navigateur est illisible : {error}")
            })?;
            if artifacts
                .iter()
                .any(|existing| existing.artifact_id == artifact.artifact_id)
            {
                return Err(format!(
                    "L’identifiant d’artefact {} existe dans deux catalogues locaux.",
                    artifact.artifact_id
                ));
            }
            artifacts.push(artifact);
        }
        artifacts.sort_by(|left, right| {
            right
                .updated_at_ms
                .cmp(&left.updated_at_ms)
                .then_with(|| left.artifact_id.cmp(&right.artifact_id))
        });
        Ok(artifacts)
    }

    pub fn ensure_project_record(&self, project_id: &str) -> Result<(), String> {
        self.connection.execute(
            "INSERT INTO projects(project_id, title, current_revision, source, created_at_ms, updated_at_ms)
             SELECT project_id, title, 1, 'registry', updated_at_ms, updated_at_ms
             FROM project_registry WHERE project_id = ?1
             ON CONFLICT(project_id) DO NOTHING",
            [project_id],
        ).map_err(|error| format!("Impossible de propager le projet depuis le registre : {error}"))?;
        self.ensure_project_record_with_title(project_id, project_id)
    }

    pub fn ensure_project_record_with_title(
        &self,
        project_id: &str,
        title: &str,
    ) -> Result<(), String> {
        if project_id.trim().is_empty() || title.trim().is_empty() {
            return Err("Le projet local exige un identifiant et un titre canoniques.".to_owned());
        }
        let now = unix_time_ms();
        self.connection.execute(
            "INSERT INTO projects(project_id, title, current_revision, source, created_at_ms, updated_at_ms)
             VALUES(?1, ?2, 1, 'registry', ?3, ?3)
             ON CONFLICT(project_id) DO NOTHING",
            params![project_id, title, now],
        ).map_err(|error| format!("Impossible d'assurer le projet : {error}"))?;
        Ok(())
    }

    pub fn ensure_local_quiz_test_project_registry(
        &mut self,
        project: &ProjectRegistryProjection,
        source_fingerprint: &str,
    ) -> Result<(), String> {
        if project.folder_id.len() < 8
            || !project.folder_id.bytes().all(|byte| byte.is_ascii_digit())
            || project.project_id.trim().is_empty()
            || project.title.trim().is_empty()
            || project.archived
            || project.draft_id.is_some()
            || source_fingerprint.len() != 64
            || !source_fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Le projet Quiz de test doit venir d’un dossier actif, sans liaison CapCut, avec une empreinte SHA-256 valide.".to_owned());
        }

        const TEST_LINK_ISSUE: &str =
            "Profil de test local temporaire : aucune liaison Studio, D1 ou CapCut déclarée.";
        let now = unix_time_ms();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible d’ouvrir la transaction du projet Quiz de test : {error}")
            })?;
        transaction
            .execute(
                "INSERT INTO project_registry(
                folder_id,project_id,title,draft_id,archived,link_status,
                observed_capcut_title,link_issue,source_fingerprint,updated_at_ms
             ) VALUES(?1,?2,?3,NULL,0,'blocked',NULL,?4,?5,?6)
             ON CONFLICT(project_id) DO NOTHING",
                params![
                    project.folder_id,
                    project.project_id,
                    project.title,
                    TEST_LINK_ISSUE,
                    source_fingerprint,
                    now
                ],
            )
            .map_err(|error| {
                format!("Impossible de préparer le cache local du projet Quiz de test : {error}")
            })?;

        let cached: (String, String, Option<String>, i64) = transaction
            .query_row(
                "SELECT folder_id,title,draft_id,archived FROM project_registry WHERE project_id=?1",
                [&project.project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .map_err(|error| {
                format!("Impossible de relire le cache local du projet Quiz de test : {error}")
            })?;
        if cached.0 != project.folder_id
            || cached.1 != project.title
            || cached.2.is_some()
            || cached.3 != 0
        {
            return Err(
                "Le cache local contient déjà une identité différente pour le projet Quiz de test."
                    .to_owned(),
            );
        }

        transaction
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,1,'registry',?3,?3)
                 ON CONFLICT(project_id) DO NOTHING",
                params![project.project_id, project.title, now],
            )
            .map_err(|error| {
                format!("Impossible d’assurer la ligne locale du projet Quiz de test : {error}")
            })?;
        transaction.commit().map_err(|error| {
            format!("Impossible de valider le cache du projet Quiz de test : {error}")
        })
    }

    pub fn save_operation_record(&mut self, operation: &OperationRecord) -> Result<(), String> {
        self.save_operation_record_if_revision(operation, None)
    }

    #[allow(dead_code)] // API for revision-guarded operation-only persistence; current callers use batch writes.
    pub fn save_operation_record_at_revision(
        &mut self,
        operation: &OperationRecord,
        expected_revision: i64,
    ) -> Result<(), String> {
        self.save_operation_record_if_revision(operation, Some(expected_revision))
    }

    fn save_operation_record_if_revision(
        &mut self,
        operation: &OperationRecord,
        expected_revision: Option<i64>,
    ) -> Result<(), String> {
        if expected_revision.is_none() {
            let _ = self.ensure_project_record(&operation.project_id);
        }
        let settings_json = serde_json::to_string(&operation.settings).map_err(|error| {
            format!("Impossible de sérialiser les réglages de l’opération : {error}")
        })?;
        let inputs_json = serde_json::to_string(&operation.inputs).map_err(|error| {
            format!("Impossible de sérialiser les entrées de l’opération : {error}")
        })?;
        let outputs_json = serde_json::to_string(&operation.outputs).map_err(|error| {
            format!("Impossible de sérialiser les sorties de l’opération : {error}")
        })?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver l’enregistrement de l’opération : {error}")
            })?;
        if let Some(expected_revision) = expected_revision {
            let actual_revision = transaction
                .query_row(
                    "SELECT current_revision FROM projects WHERE project_id=?1 AND archived_at_ms IS NULL",
                    [&operation.project_id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier la révision du projet avant d’enregistrer l’opération : {error}"))?;
            if actual_revision != Some(expected_revision) {
                return Err(format!(
                    "Révision du projet périmée : attendue {}, actuelle {}.",
                    expected_revision,
                    actual_revision
                        .map(|revision| revision.to_string())
                        .unwrap_or_else(|| "projet absent ou archivé".to_owned())
                ));
            }
        }
        let changed = transaction.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(operation_id) DO UPDATE SET
               draft_id=excluded.draft_id,status=excluded.status,settings_json=excluded.settings_json,
               inputs_json=excluded.inputs_json,outputs_json=excluded.outputs_json,error=excluded.error,
               started_at_ms=excluded.started_at_ms,completed_at_ms=excluded.completed_at_ms,duration_ms=excluded.duration_ms
             WHERE operations.project_id=excluded.project_id AND operations.tool_id=excluded.tool_id",
            params![operation.operation_id, operation.project_id, operation.draft_id, operation.tool_id, operation.status,
                settings_json, inputs_json, outputs_json, operation.error, operation.created_at_ms,
                operation.started_at_ms, operation.completed_at_ms, operation.duration_ms],
        ).map_err(|error| format!("Impossible d’enregistrer l’opération {} : {error}", operation.operation_id))?;
        if changed != 1 {
            return Err(format!(
                "L’identifiant d’opération {} existe déjà pour un autre projet ou outil.",
                operation.operation_id
            ));
        }
        transaction.commit().map_err(|error| {
            format!(
                "Impossible de valider l’opération {} : {error}",
                operation.operation_id
            )
        })
    }

    pub fn has_operation(
        &self,
        operation_id: &str,
        project_id: &str,
        tool_id: &str,
    ) -> Result<bool, String> {
        let found: bool = self
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM operations WHERE operation_id=?1 AND project_id=?2 AND tool_id=?3
                 ) OR EXISTS(
                    SELECT 1 FROM browser_media_operations
                    WHERE operation_id=?1 AND project_id=?2 AND tool_id=?3
                 )",
                params![operation_id, project_id, tool_id],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!("Impossible de vérifier l’opération {operation_id} : {error}")
            })?;
        Ok(found)
    }

    /// Replace a CapCut link only after an explicit desktop decision, and persist that decision atomically.
    #[cfg(test)]
    pub fn replace_capcut_link_with_decision(
        &mut self,
        project_id: &str,
        expected_draft_id: &str,
        new_draft_id: &str,
        exact_title: &str,
        decision: &OperationRecord,
    ) -> Result<(), String> {
        self.replace_capcut_link_with_decision_and_artifacts(
            project_id,
            expected_draft_id,
            new_draft_id,
            exact_title,
            decision,
            &[],
        )
    }

    #[cfg(test)]
    pub fn replace_capcut_link_with_decision_and_artifacts(
        &mut self,
        project_id: &str,
        expected_draft_id: &str,
        new_draft_id: &str,
        exact_title: &str,
        decision: &OperationRecord,
        artifacts: &[ArtifactRecord],
    ) -> Result<(), String> {
        if project_id.trim().is_empty()
            || expected_draft_id.trim().is_empty()
            || new_draft_id.trim().is_empty()
        {
            return Err(
                "projectId et les deux draftId sont obligatoires pour remplacer la liaison."
                    .to_owned(),
            );
        }
        if expected_draft_id == new_draft_id {
            return Err("La copie doit posséder un draftId distinct de la source.".to_owned());
        }
        if exact_title.trim().is_empty() || exact_title != exact_title.trim() {
            return Err("Le titre exact de la liaison est invalide.".to_owned());
        }
        if decision.project_id != project_id
            || !matches!(decision.tool_id.as_str(), "visual-variation" | "speech")
            || decision.status != "completed"
        {
            return Err("La décision de liaison doit être une opération terminée du même projectId et module.".to_owned());
        }
        if artifacts.iter().any(|artifact| {
            artifact.project_id != project_id || artifact.tool_id != decision.tool_id
        }) {
            return Err(
                "La décision et ses artefacts doivent partager le même projet et le même module."
                    .to_owned(),
            );
        }
        if decision.draft_id.as_deref() != Some(new_draft_id)
            || decision
                .inputs
                .get("expectedDraftId")
                .and_then(serde_json::Value::as_str)
                != Some(expected_draft_id)
            || decision
                .inputs
                .get("newDraftId")
                .and_then(serde_json::Value::as_str)
                != Some(new_draft_id)
            || decision
                .inputs
                .get("exactTitle")
                .and_then(serde_json::Value::as_str)
                != Some(exact_title)
            || decision
                .settings
                .get("explicitDesktopConfirmation")
                .and_then(serde_json::Value::as_bool)
                != Some(true)
        {
            return Err("Le journal doit contenir la confirmation GUI, les deux draftId et le titre exact de cette liaison.".to_owned());
        }
        let settings_json = serde_json::to_string(&decision.settings).map_err(|error| {
            format!("Impossible de sérialiser les réglages de la décision : {error}")
        })?;
        let inputs_json = serde_json::to_string(&decision.inputs).map_err(|error| {
            format!("Impossible de sérialiser les entrées de la décision : {error}")
        })?;
        let outputs_json = serde_json::to_string(&decision.outputs).map_err(|error| {
            format!("Impossible de sérialiser les sorties de la décision : {error}")
        })?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver le remplacement de liaison : {error}")
            })?;
        let current: Option<(String, String, String, String)> = transaction.query_row(
            "SELECT p.title,l.draft_id,l.studio_title,l.capcut_title
             FROM projects p JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?1",
            [project_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).optional().map_err(|error| format!("Impossible de vérifier la liaison CapCut actuelle : {error}"))?;
        let Some((project_title, linked_draft, studio_title, capcut_title)) = current else {
            return Err("Le projet n’a pas de liaison CapCut active à remplacer.".to_owned());
        };
        if linked_draft != expected_draft_id {
            return Err("La liaison a changé depuis la création de la copie; aucun remplacement n’a été effectué.".to_owned());
        }
        if project_title != exact_title
            || studio_title != exact_title
            || capcut_title != exact_title
        {
            return Err("La copie ne porte pas le titre Studio/CapCut exact du projet.".to_owned());
        }
        let used_by_another_project: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM capcut_links WHERE draft_id=?1 AND project_id<>?2)",
                params![new_draft_id, project_id],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!("Impossible de vérifier l’unicité du draftId de copie : {error}")
            })?;
        if used_by_another_project {
            return Err("Ce draftId CapCut est déjà lié à un autre projet.".to_owned());
        }
        let linked_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let changed = transaction.execute(
            "UPDATE capcut_links SET draft_id=?2,linked_at_ms=?3 WHERE project_id=?1 AND draft_id=?4 AND studio_title=?5 AND capcut_title=?5",
            params![project_id, new_draft_id, linked_at_ms, expected_draft_id, exact_title],
        ).map_err(|error| format!("Impossible de lier la copie CapCut : {error}"))?;
        if changed != 1 {
            return Err(
                "La liaison CapCut n’a pas pu être remplacée de façon atomique.".to_owned(),
            );
        }
        let changed = transaction.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(operation_id) DO UPDATE SET draft_id=excluded.draft_id,status=excluded.status,
               settings_json=excluded.settings_json,inputs_json=excluded.inputs_json,outputs_json=excluded.outputs_json,
               error=excluded.error,started_at_ms=excluded.started_at_ms,completed_at_ms=excluded.completed_at_ms,duration_ms=excluded.duration_ms
             WHERE operations.project_id=excluded.project_id AND operations.tool_id=excluded.tool_id",
            params![decision.operation_id, decision.project_id, decision.draft_id, decision.tool_id, decision.status,
                settings_json, inputs_json, outputs_json, decision.error, decision.created_at_ms,
                decision.started_at_ms, decision.completed_at_ms, decision.duration_ms],
        ).map_err(|error| format!("La liaison a été préparée mais la décision ne peut pas être enregistrée : {error}"))?;
        if changed != 1 {
            return Err("L’identifiant de décision existe pour un autre projet ou outil; la liaison reste inchangée.".to_owned());
        }
        for artifact in artifacts {
            let metadata_json = serde_json::to_string(&artifact.metadata).map_err(|error| {
                format!(
                    "Impossible de sérialiser les métadonnées de l’artefact {} : {error}",
                    artifact.artifact_id
                )
            })?;
            let changed = transaction.execute(
                "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(artifact_id) DO UPDATE SET name=excluded.name,mime_type=excluded.mime_type,
                   storage_ref=excluded.storage_ref,prompt=excluded.prompt,metadata_json=excluded.metadata_json,
                   updated_at_ms=excluded.updated_at_ms
                 WHERE artifacts.project_id=excluded.project_id AND artifacts.tool_id=excluded.tool_id
                   AND artifacts.kind=excluded.kind AND artifacts.sha256=excluded.sha256",
                params![artifact.artifact_id, artifact.project_id, artifact.tool_id, artifact.kind, artifact.name,
                    artifact.mime_type, artifact.storage_ref, artifact.sha256, artifact.prompt, metadata_json,
                    artifact.created_at_ms, artifact.updated_at_ms],
            ).map_err(|error| format!("Impossible d’enregistrer l’artefact {} : {error}", artifact.artifact_id))?;
            if changed != 1 {
                return Err(format!(
                    "L’identifiant d’artefact {} existe déjà avec un contenu différent; la liaison reste inchangée.",
                    artifact.artifact_id
                ));
            }
        }
        transaction.commit().map_err(|error| {
            format!("Impossible de valider ensemble la liaison et sa décision : {error}")
        })
    }

    pub fn save_artifact(&mut self, artifact: &ArtifactRecord) -> Result<(), String> {
        let metadata_json = serde_json::to_string(&artifact.metadata).map_err(|error| {
            format!("Impossible de sérialiser les métadonnées de l’artefact : {error}")
        })?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver l’enregistrement de l’artefact : {error}")
            })?;
        let changed = transaction.execute(
            "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
             ON CONFLICT(artifact_id) DO UPDATE SET
               name=excluded.name,mime_type=excluded.mime_type,storage_ref=excluded.storage_ref,
               prompt=excluded.prompt,metadata_json=excluded.metadata_json,updated_at_ms=excluded.updated_at_ms
             WHERE artifacts.project_id=excluded.project_id AND artifacts.tool_id=excluded.tool_id
               AND artifacts.kind=excluded.kind AND artifacts.sha256=excluded.sha256",
            params![artifact.artifact_id, artifact.project_id, artifact.tool_id, artifact.kind, artifact.name,
                artifact.mime_type, artifact.storage_ref, artifact.sha256, artifact.prompt, metadata_json,
                artifact.created_at_ms, artifact.updated_at_ms],
        ).map_err(|error| format!("Impossible d’enregistrer l’artefact {} : {error}", artifact.artifact_id))?;
        if changed != 1 {
            return Err(format!(
                "L’identifiant d’artefact {} existe déjà avec un projet ou un contenu différent.",
                artifact.artifact_id
            ));
        }
        transaction.commit().map_err(|error| {
            format!(
                "Impossible de valider l’artefact {} : {error}",
                artifact.artifact_id
            )
        })
    }

    pub fn save_operation_and_artifact(
        &mut self,
        operation: &OperationRecord,
        artifact: &ArtifactRecord,
    ) -> Result<(), String> {
        self.save_operation_and_artifacts(operation, std::slice::from_ref(artifact))
    }

    /// Persist a completed project operation and its artifact only while the
    /// project is still at the revision used to prepare the result. The
    /// revision check and both writes share one IMMEDIATE transaction so a
    /// concurrent project update cannot make a stale artifact look current.
    pub fn save_operation_and_artifact_at_revision(
        &mut self,
        operation: &OperationRecord,
        artifact: &ArtifactRecord,
        expected_revision: i64,
    ) -> Result<(), String> {
        self.save_operation_and_artifacts_with_revision(
            operation,
            std::slice::from_ref(artifact),
            Some(expected_revision),
        )
    }

    pub fn save_operation_and_artifacts(
        &mut self,
        operation: &OperationRecord,
        artifacts: &[ArtifactRecord],
    ) -> Result<(), String> {
        self.save_operation_and_artifacts_with_revision(operation, artifacts, None)
    }

    /// A browser batch keeps the project and revision selected when it started.
    #[allow(dead_code)] // API for revision-guarded batch persistence; current callers use unguarded batch writes.
    pub fn save_operation_and_artifacts_at_revision(
        &mut self,
        operation: &OperationRecord,
        artifacts: &[ArtifactRecord],
        expected_revision: i64,
    ) -> Result<(), String> {
        self.save_operation_and_artifacts_with_revision(
            operation,
            artifacts,
            Some(expected_revision),
        )
    }

    fn save_operation_and_artifacts_with_revision(
        &mut self,
        operation: &OperationRecord,
        artifacts: &[ArtifactRecord],
        expected_revision: Option<i64>,
    ) -> Result<(), String> {
        if expected_revision.is_none() {
            let _ = self.ensure_project_record(&operation.project_id);
        }
        if artifacts.is_empty() {
            return Err(
                "Au moins un artefact est nécessaire pour enregistrer l’opération.".to_owned(),
            );
        }
        if artifacts.iter().any(|artifact| {
            operation.project_id != artifact.project_id || operation.tool_id != artifact.tool_id
        }) {
            return Err("L’opération et tous ses artefacts doivent partager le même projet et le même outil.".to_owned());
        }
        let settings_json = serde_json::to_string(&operation.settings).map_err(|error| {
            format!("Impossible de sérialiser les réglages de l’opération : {error}")
        })?;
        let inputs_json = serde_json::to_string(&operation.inputs).map_err(|error| {
            format!("Impossible de sérialiser les entrées de l’opération : {error}")
        })?;
        let outputs_json = serde_json::to_string(&operation.outputs).map_err(|error| {
            format!("Impossible de sérialiser les sorties de l’opération : {error}")
        })?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver le résultat du module : {error}"))?;
        if let Some(expected_revision) = expected_revision {
            let actual_revision = transaction
                .query_row(
                    "SELECT current_revision FROM projects WHERE project_id = ?1 AND archived_at_ms IS NULL",
                    [&operation.project_id],
                    |row| row.get::<_, i64>(0),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier la révision du projet avant d’enregistrer l’opération : {error}"))?;
            if actual_revision != Some(expected_revision) {
                return Err(format!(
                    "Révision du projet périmée : attendue {}, actuelle {}.",
                    expected_revision,
                    actual_revision
                        .map(|revision| revision.to_string())
                        .unwrap_or_else(|| "projet absent ou archivé".to_owned())
                ));
            }
        }
        let operation_changed = transaction.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(operation_id) DO UPDATE SET
               draft_id=excluded.draft_id,status=excluded.status,settings_json=excluded.settings_json,
               inputs_json=excluded.inputs_json,outputs_json=excluded.outputs_json,error=excluded.error,
               started_at_ms=excluded.started_at_ms,completed_at_ms=excluded.completed_at_ms,duration_ms=excluded.duration_ms
             WHERE operations.project_id=excluded.project_id AND operations.tool_id=excluded.tool_id",
            params![operation.operation_id, operation.project_id, operation.draft_id, operation.tool_id, operation.status,
                settings_json, inputs_json, outputs_json, operation.error, operation.created_at_ms,
                operation.started_at_ms, operation.completed_at_ms, operation.duration_ms],
        ).map_err(|error| format!("Impossible d’enregistrer l’opération {} : {error}", operation.operation_id))?;
        if operation_changed != 1 {
            return Err(format!(
                "L’identifiant d’opération {} existe déjà pour un autre projet ou outil.",
                operation.operation_id
            ));
        }
        for artifact in artifacts {
            let metadata_json = serde_json::to_string(&artifact.metadata).map_err(|error| {
                format!(
                    "Impossible de sérialiser les métadonnées de l’artefact {} : {error}",
                    artifact.artifact_id
                )
            })?;
            let artifact_changed = transaction.execute(
                "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                 ON CONFLICT(artifact_id) DO UPDATE SET
                   name=excluded.name,mime_type=excluded.mime_type,storage_ref=excluded.storage_ref,
                   prompt=excluded.prompt,metadata_json=excluded.metadata_json,updated_at_ms=excluded.updated_at_ms
                 WHERE artifacts.project_id=excluded.project_id AND artifacts.tool_id=excluded.tool_id
                   AND artifacts.kind=excluded.kind AND artifacts.sha256=excluded.sha256",
                params![artifact.artifact_id, artifact.project_id, artifact.tool_id, artifact.kind, artifact.name,
                    artifact.mime_type, artifact.storage_ref, artifact.sha256, artifact.prompt, metadata_json,
                    artifact.created_at_ms, artifact.updated_at_ms],
            ).map_err(|error| format!("Impossible d’enregistrer l’artefact {} : {error}", artifact.artifact_id))?;
            if artifact_changed != 1 {
                return Err(format!(
                    "L’identifiant d’artefact {} existe déjà avec un contenu différent.",
                    artifact.artifact_id
                ));
            }
        }
        transaction.commit().map_err(|error| {
            format!(
                "Impossible de valider le résultat de l’opération {} : {error}",
                operation.operation_id
            )
        })
    }

    /// Persist a site operation, its artifacts, and the final queue receipt in
    /// one SQLite transaction so agents never observe a completed job without
    /// its corresponding result references.
    pub fn finish_site_job(
        &mut self,
        job_id: &str,
        operation: &OperationRecord,
        artifacts: &[ArtifactRecord],
        outputs: &Value,
        status: &str,
        message: &str,
        failure_code: Option<&str>,
    ) -> Result<(), String> {
        if !matches!(status, "completed" | "failed" | "cancelled") {
            return Err(format!("Statut final de tâche Sites refusé : {status}."));
        }
        if operation.tool_id != "sites"
            || artifacts.iter().any(|artifact| {
                artifact.project_id != operation.project_id || artifact.tool_id != operation.tool_id
            })
        {
            return Err(
                "L’opération Sites et ses artefacts ne correspondent pas au même projet."
                    .to_owned(),
            );
        }
        let settings_json = serde_json::to_string(&operation.settings)
            .map_err(|error| format!("Réglages Sites illisibles : {error}"))?;
        let inputs_json = serde_json::to_string(&operation.inputs)
            .map_err(|error| format!("Entrées Sites illisibles : {error}"))?;
        let operation_outputs_json = serde_json::to_string(&operation.outputs)
            .map_err(|error| format!("Sorties Sites illisibles : {error}"))?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver la fin de la tâche Sites : {error}")
            })?;
        let native_project_active: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE project_id=?1 AND archived_at_ms IS NULL)",
                [&operation.project_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier le projet natif pour le reçu Sites : {error}"))?;
        let native_project_exists: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE project_id=?1)",
                [&operation.project_id],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!("Impossible de vérifier l’identité native pour le reçu Sites : {error}")
            })?;
        let registry_archived: Option<i64> = transaction
            .query_row(
                "SELECT archived FROM project_registry WHERE project_id=?1",
                [&operation.project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier le registre canonique pour le reçu Sites : {error}")
            })?;
        let registry_project_active = registry_archived == Some(0);
        if !native_project_exists && registry_archived.is_none() {
            return Err(format!(
                "Le projet {} n’existe plus dans les bibliothèques Sites.",
                operation.project_id
            ));
        }
        if status == "completed" && !native_project_active && !registry_project_active {
            return Err(format!(
                "Le projet {} est archivé; le résultat Sites ne peut pas être publié.",
                operation.project_id
            ));
        }
        // The legacy operations/artifacts tables have foreign keys to the old
        // `projects` catalog. Production projects can exist only in the
        // canonical registry, so keep their complete result in the durable
        // Sites receipt instead of creating a shadow project identity.
        let registry_only_project = !native_project_active && registry_project_active;
        if !registry_only_project {
            let operation_changed = transaction.execute(
                "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
                 ON CONFLICT(operation_id) DO UPDATE SET
                   draft_id=excluded.draft_id,status=excluded.status,settings_json=excluded.settings_json,
                   inputs_json=excluded.inputs_json,outputs_json=excluded.outputs_json,error=excluded.error,
                   started_at_ms=excluded.started_at_ms,completed_at_ms=excluded.completed_at_ms,duration_ms=excluded.duration_ms
                 WHERE operations.project_id=excluded.project_id AND operations.tool_id=excluded.tool_id",
                params![operation.operation_id, operation.project_id, operation.draft_id, operation.tool_id,
                    operation.status, settings_json, inputs_json, operation_outputs_json, operation.error,
                    operation.created_at_ms, operation.started_at_ms, operation.completed_at_ms, operation.duration_ms],
            ).map_err(|error| format!("Impossible d’inscrire l’opération Sites : {error}"))?;
            if operation_changed != 1 {
                return Err(format!(
                    "L’identifiant d’opération Sites {} est déjà associé ailleurs.",
                    operation.operation_id
                ));
            }
            for artifact in artifacts {
                let metadata_json = serde_json::to_string(&artifact.metadata).map_err(|error| {
                    format!("Métadonnées d’artefact Sites illisibles : {error}")
                })?;
                let changed = transaction.execute(
                    "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                     ON CONFLICT(artifact_id) DO UPDATE SET
                       name=excluded.name,mime_type=excluded.mime_type,storage_ref=excluded.storage_ref,
                       prompt=excluded.prompt,metadata_json=excluded.metadata_json,updated_at_ms=excluded.updated_at_ms
                     WHERE artifacts.project_id=excluded.project_id AND artifacts.tool_id=excluded.tool_id
                       AND artifacts.kind=excluded.kind AND artifacts.sha256=excluded.sha256",
                    params![artifact.artifact_id, artifact.project_id, artifact.tool_id, artifact.kind,
                        artifact.name, artifact.mime_type, artifact.storage_ref, artifact.sha256,
                        artifact.prompt, metadata_json, artifact.created_at_ms, artifact.updated_at_ms],
                ).map_err(|error| format!("Impossible d’inscrire l’artefact {} : {error}", artifact.artifact_id))?;
                if changed != 1 {
                    return Err(format!(
                        "L’artefact Sites {} existe avec un contenu différent.",
                        artifact.artifact_id
                    ));
                }
            }
        }
        let mut receipt = outputs.clone();
        let message = if registry_only_project && status == "completed" {
            if artifacts.is_empty() {
                "Recherche terminée; les résultats sont conservés dans le reçu durable de la tâche Sites.".to_owned()
            } else {
                if let Some(object) = receipt.as_object_mut() {
                    object.insert(
                        "site_artifacts".to_owned(),
                        Value::Array(
                            artifacts
                                .iter()
                                .map(|artifact| {
                                    json!({
                                        "artifact_id": artifact.artifact_id,
                                        "kind": artifact.kind,
                                        "name": artifact.name,
                                        "mime_type": artifact.mime_type,
                                        "storage_ref": artifact.storage_ref,
                                        "sha256": artifact.sha256,
                                        "metadata": artifact.metadata,
                                    })
                                })
                                .collect(),
                        ),
                    );
                }
                "Média vérifié; le chemin, l’empreinte et la provenance sont conservés dans le reçu durable de la tâche Sites.".to_owned()
            }
        } else {
            message.to_owned()
        };
        let receipt_json = serde_json::to_string(&receipt)
            .map_err(|error| format!("Reçu de tâche Sites illisible : {error}"))?;
        let job_changed = transaction.execute(
            "UPDATE site_jobs SET status=?2,status_message=?3,failure_code=?4,outputs_json=?5,
               completed_at_ms=?6,updated_at_ms=?6,pause_requested=0,cancel_requested=0
             WHERE job_id=?1 AND project_id=?7 AND status IN ('running','pause_requested','cancel_requested')",
            params![job_id, status, message, failure_code, receipt_json, operation.completed_at_ms,
                operation.project_id],
        ).map_err(|error| format!("Impossible de finaliser la tâche Sites : {error}"))?;
        if job_changed != 1 {
            return Err(format!(
                "La tâche {job_id} a changé d’état ou de projet avant sa finalisation."
            ));
        }
        transaction.commit().map_err(|error| {
            format!("Impossible de valider la tâche et ses résultats Sites : {error}")
        })
    }

    pub fn list_projects(&self) -> Result<Vec<NativeProjectSummary>, String> {
        self.list_projects_by_archive_state(false)
    }

    pub fn list_archived_projects(&self) -> Result<Vec<NativeProjectSummary>, String> {
        self.list_projects_by_archive_state(true)
    }

    pub fn list_project_registry(
        &self,
        archived: bool,
    ) -> Result<Vec<ProjectRegistryProjection>, String> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT folder_id,project_id,title,draft_id,archived,link_status,
                        observed_capcut_title,link_issue
                 FROM project_registry WHERE archived=?1 ORDER BY folder_id",
            )
            .map_err(|error| format!("Impossible de lire le registre synchronisé : {error}"))?;
        let rows = statement
            .query_map([if archived { 1_i64 } else { 0_i64 }], |row| {
                Ok(ProjectRegistryProjection {
                    folder_id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    draft_id: row.get(3)?,
                    archived: row.get::<_, i64>(4)? != 0,
                    link_status: row.get(5)?,
                    observed_capcut_title: row.get(6)?,
                    link_issue: row.get(7)?,
                })
            })
            .map_err(|error| {
                format!("Impossible de parcourir le registre synchronisé : {error}")
            })?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|error| {
            format!("Une identité du registre synchronisé est illisible : {error}")
        })
    }

    pub fn apply_project_registry_projection(
        &mut self,
        canonical_project_root: &str,
        source_fingerprint: &str,
        projects: &[ProjectRegistryProjection],
    ) -> Result<ProjectRegistrySyncReceipt, String> {
        if canonical_project_root.trim().is_empty()
            || source_fingerprint.len() != 64
            || !source_fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            || projects.is_empty()
        {
            return Err("Le reçu du registre exige une racine, une empreinte SHA-256 et au moins un projet.".to_owned());
        }
        let requested_root = PathBuf::from(canonical_project_root)
            .canonicalize()
            .map_err(|error| format!("La racine canonique du reçu est inaccessible : {error}"))?;
        let configured_root: Option<String> = self
            .connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE setting_key='canonical_project_root'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la racine project/ Desktop : {error}")
            })?
            .map(|value| {
                serde_json::from_str::<String>(&value).map_err(|error| {
                    format!("La racine project/ Desktop enregistrée est invalide : {error}")
                })
            })
            .transpose()?;
        if let Some(configured_root) = configured_root {
            let configured_root =
                PathBuf::from(configured_root)
                    .canonicalize()
                    .map_err(|error| {
                        format!("La racine project/ Desktop configurée est inaccessible : {error}")
                    })?;
            if configured_root != requested_root {
                return Err("La racine project/ Desktop enregistrée diffère du reçu; mise à jour automatique refusée.".to_owned());
            }
        }
        let mut folder_ids = std::collections::HashSet::new();
        let mut project_ids = std::collections::HashSet::new();
        let mut draft_ids = std::collections::HashSet::new();
        for project in projects {
            if project.folder_id.len() < 8
                || !project.folder_id.bytes().all(|byte| byte.is_ascii_digit())
                || project.project_id.trim().is_empty()
                || project.title.trim().is_empty()
                || project
                    .draft_id
                    .as_deref()
                    .is_some_and(|draft| draft.trim().is_empty())
                || (project.draft_id.is_none() && !project.archived)
                || !matches!(
                    project.link_status.as_str(),
                    "verified" | "blocked" | "missing" | "archived_unavailable"
                )
            {
                return Err(format!(
                    "Le reçu contient une identité ou un statut invalide pour {}.",
                    project.folder_id
                ));
            }
            if !folder_ids.insert(project.folder_id.as_str())
                || !project_ids.insert(project.project_id.as_str())
                || project
                    .draft_id
                    .as_deref()
                    .is_some_and(|draft| !draft_ids.insert(draft))
            {
                return Err("Le reçu répète un folderId, projectId ou draftId; aucune projection n’a été écrite.".to_owned());
            }
            if project.link_status == "verified"
                && (project.draft_id.is_none()
                    || project.observed_capcut_title.as_deref() != Some(project.title.as_str()))
            {
                return Err(format!(
                    "La liaison {} ne peut être vérifiée sans titre CapCut strictement identique.",
                    project.draft_id.as_deref().unwrap_or("absente")
                ));
            }
            if project.link_status == "archived_unavailable" && !project.archived {
                return Err(format!(
                    "Le projet actif {} ne peut pas avoir le statut archived_unavailable.",
                    project.project_id
                ));
            }
        }

        // A legacy business-project row is allowed only when its identity is
        // already the same; this projection never repairs or replaces it.
        let expected = projects
            .iter()
            .map(|project| (project.project_id.as_str(), project))
            .collect::<std::collections::HashMap<_, _>>();
        {
            let mut business = self
                .connection
                .prepare(
                    "SELECT p.project_id,p.title,p.archived_at_ms,l.draft_id
                 FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id",
                )
                .map_err(|error| {
                    format!("Impossible de vérifier les projets Desktop existants : {error}")
                })?;
            let business_rows = business
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                })
                .map_err(|error| {
                    format!("Impossible de parcourir les projets Desktop existants : {error}")
                })?;
            for row in business_rows {
                let (project_id, title, archived_at_ms, draft_id) = row.map_err(|error| {
                    format!("Une identité métier Desktop est illisible : {error}")
                })?;
                let Some(project) = expected.get(project_id.as_str()) else {
                    return Err(format!(
                        "Le projet Desktop local {project_id} n’existe pas dans la source vérifiée; synchronisation suspendue."
                    ));
                };
                if title != project.title
                    || draft_id
                        .as_deref()
                        .is_some_and(|draft| Some(draft) != project.draft_id.as_deref())
                    || (draft_id.is_none() && project.draft_id.is_some() && !project.archived)
                    || archived_at_ms.is_some() != project.archived
                {
                    return Err(format!(
                        "Conflit d’identité métier Desktop pour {project_id}; aucune projection n’a été écrite."
                    ));
                }
            }
        }

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver la projection du registre : {error}")
            })?;
        let mut existing_ids = std::collections::HashSet::new();
        {
            let mut statement = transaction
                .prepare("SELECT project_id FROM project_registry")
                .map_err(|error| {
                    format!("Impossible de lire les identités déjà projetées : {error}")
                })?;
            let rows = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| {
                    format!("Impossible de parcourir les identités déjà projetées : {error}")
                })?;
            for row in rows {
                existing_ids.insert(
                    row.map_err(|error| format!("Une identité projetée est illisible : {error}"))?,
                );
            }
        }
        for existing_id in &existing_ids {
            if !expected.contains_key(existing_id.as_str()) {
                return Err(format!(
                    "Le registre canonique ne contient plus le projet Desktop {existing_id}; aucune suppression automatique n’est autorisée."
                ));
            }
        }

        let now = unix_time_ms();
        let mut rows_inserted = 0;
        let mut rows_updated = 0;
        for project in projects {
            let previous: Option<(String, String, Option<String>, i64, String, Option<String>, Option<String>)> = transaction.query_row(
                "SELECT folder_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue
                 FROM project_registry WHERE project_id=?1",
                [&project.project_id],
                |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?,row.get(6)?)),
            ).optional().map_err(|error| format!("Impossible de vérifier le projet projeté {} : {error}", project.project_id))?;
            if let Some(previous) = previous {
                if previous.0 != project.folder_id
                    || previous.1 != project.title
                    || previous.2 != project.draft_id
                    || (previous.3 != 0) != project.archived
                    || previous.4 != project.link_status
                    || previous.5 != project.observed_capcut_title
                    || previous.6 != project.link_issue
                {
                    rows_updated += 1;
                }
            } else {
                rows_inserted += 1;
            }
            transaction.execute(
                "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
                 ON CONFLICT(folder_id) DO UPDATE SET project_id=excluded.project_id,title=excluded.title,draft_id=excluded.draft_id,archived=excluded.archived,link_status=excluded.link_status,observed_capcut_title=excluded.observed_capcut_title,link_issue=excluded.link_issue,source_fingerprint=excluded.source_fingerprint,updated_at_ms=excluded.updated_at_ms",
                params![project.folder_id, project.project_id, project.title, project.draft_id, if project.archived { 1_i64 } else { 0_i64 }, project.link_status, project.observed_capcut_title, project.link_issue, source_fingerprint, now],
            ).map_err(|error| format!("Impossible de projeter l’identité {} : {error}", project.project_id))?;
        }

        // Verify the complete identity projection while the write transaction
        // is still open. A read performed after commit could report a failed
        // sync even though SQLite had already persisted the rows.
        let mut projected_ids = std::collections::HashSet::new();
        {
            let mut statement = transaction.prepare(
                "SELECT folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint
                 FROM project_registry",
            ).map_err(|error| format!("Impossible de vérifier la projection du registre : {error}"))?;
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<String>>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, String>(8)?,
                    ))
                })
                .map_err(|error| {
                    format!("Impossible de parcourir la projection du registre : {error}")
                })?;
            for row in rows {
                let (
                    folder_id,
                    project_id,
                    title,
                    draft_id,
                    archived,
                    link_status,
                    observed_capcut_title,
                    link_issue,
                    row_fingerprint,
                ) =
                    row.map_err(|error| format!("Une identité projetée est illisible : {error}"))?;
                let Some(project) = expected.get(project_id.as_str()) else {
                    return Err(format!(
                        "La projection contient une identité inattendue {project_id}; aucune suppression automatique n’est autorisée."
                    ));
                };
                if folder_id != project.folder_id
                    || title != project.title
                    || draft_id != project.draft_id
                    || (archived != 0) != project.archived
                    || link_status != project.link_status
                    || observed_capcut_title != project.observed_capcut_title
                    || link_issue != project.link_issue
                    || row_fingerprint != source_fingerprint
                {
                    return Err(format!(
                        "La vérification transactionnelle de la projection diverge pour {project_id}; aucune modification n’est validée."
                    ));
                }
                projected_ids.insert(project_id);
            }
        }
        if projected_ids.len() != projects.len()
            || projects
                .iter()
                .any(|project| !projected_ids.contains(&project.project_id))
        {
            return Err("La vérification transactionnelle n’a pas retrouvé exactement toutes les identités demandées; aucune modification n’est validée.".to_owned());
        }

        let canonical_root_json = serde_json::to_string(&requested_root.display().to_string())
            .map_err(|error| format!("Impossible de sérialiser la racine project/ : {error}"))?;
        transaction.execute(
            "INSERT INTO app_settings(setting_key,value_json,updated_at_ms)
             VALUES('canonical_project_root',?1,?2)
             ON CONFLICT(setting_key) DO UPDATE SET value_json=excluded.value_json,updated_at_ms=excluded.updated_at_ms",
            params![canonical_root_json, unix_time_ms()],
        ).map_err(|error| format!("Impossible d’inscrire la racine canonique vérifiée : {error}"))?;

        let active_projects = projects.iter().filter(|project| !project.archived).count();
        let archived_projects = projects.len() - active_projects;
        let blocked_links = projects
            .iter()
            .filter(|project| project.link_status != "verified")
            .count();
        let receipt = ProjectRegistrySyncReceipt {
            schema_version: 1,
            source_fingerprint: source_fingerprint.to_owned(),
            canonical_project_root: canonical_project_root.to_owned(),
            checked_at_ms: now,
            project_count: projects.len(),
            active_projects,
            archived_projects,
            blocked_links,
            rows_inserted,
            rows_updated,
            idempotent_replay: rows_inserted == 0 && rows_updated == 0,
        };
        let report_json = serde_json::to_string(&receipt).map_err(|error| {
            format!("Impossible de sérialiser le reçu de synchronisation : {error}")
        })?;
        transaction.execute(
            "INSERT INTO project_registry_sync_receipts(source_fingerprint,receipt_json,applied_at_ms) VALUES(?1,?2,?3)
             ON CONFLICT(source_fingerprint) DO UPDATE SET receipt_json=excluded.receipt_json,applied_at_ms=excluded.applied_at_ms",
            params![source_fingerprint, report_json, now],
        ).map_err(|error| format!("Impossible d’enregistrer le reçu de synchronisation : {error}"))?;
        transaction.commit().map_err(|error| {
            format!("Impossible de valider la projection du registre : {error}")
        })?;
        Ok(receipt)
    }

    fn list_projects_by_archive_state(
        &self,
        archived: bool,
    ) -> Result<Vec<NativeProjectSummary>, String> {
        let archive_filter = if archived {
            "p.archived_at_ms IS NOT NULL"
        } else {
            "p.archived_at_ms IS NULL"
        };
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT p.project_id,p.title,p.current_revision,l.draft_id,l.capcut_title
             FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id
             WHERE {archive_filter} ORDER BY p.updated_at_ms DESC,p.project_id"
            ))
            .map_err(|error| format!("Impossible de lire la bibliothèque native : {error}"))?;
        let rows = statement
            .query_map([], |row| {
                Ok(NativeProjectSummary {
                    project_id: row.get(0)?,
                    title: row.get(1)?,
                    current_revision: row.get(2)?,
                    draft_id: row.get(3)?,
                    capcut_title: row.get(4)?,
                })
            })
            .map_err(|error| format!("Impossible de parcourir les projets natifs : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une entrée projet locale est illisible : {error}"))
    }

    /// Persist a new Desktop production project and its exact CapCut link in
    /// one transaction. Repeating the same request is safe after a dossier
    /// write failed; conflicting titles or draft IDs are rejected.
    /// Kept for DB constraint tests; production creation uses project_coordinator.
    #[cfg(test)]
    pub fn create_native_project_with_capcut(
        &mut self,
        project_id: &str,
        title: &str,
        draft_id: &str,
        capcut_title: &str,
        content: &Value,
        capcut_path: &str,
        approval_id: &str,
    ) -> Result<NativeProjectSummary, String> {
        if project_id.trim().is_empty()
            || project_id.len() > 150
            || !project_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return Err(
                "Le projectId natif doit contenir uniquement des lettres, chiffres ou tirets."
                    .to_owned(),
            );
        }
        if title.trim().is_empty() || title != title.trim() || title.chars().count() > 120 {
            return Err("Le titre exact doit contenir de 1 à 120 caractères, sans espace au début ni à la fin.".to_owned());
        }
        if draft_id.trim().is_empty() || draft_id.len() > 160 || capcut_title != title {
            return Err(
                "La liaison exige un draftId CapCut et un titre strictement identique au projet."
                    .to_owned(),
            );
        }
        if content.get("projectId").and_then(Value::as_str) != Some(project_id)
            || content.get("title").and_then(Value::as_str) != Some(title)
        {
            return Err(
                "Le document initial ne correspond pas au projectId et au titre exacts.".to_owned(),
            );
        }
        let links = content
            .get("capcutDrafts")
            .and_then(Value::as_array)
            .ok_or_else(|| "Le document initial doit déclarer sa liaison CapCut.".to_owned())?;
        if links.len() != 1
            || links[0].get("draftId").and_then(Value::as_str) != Some(draft_id)
            || links[0].get("label").and_then(Value::as_str) != Some(title)
        {
            return Err(
                "Le document initial doit contenir l’unique draftId lié sous le titre exact."
                    .to_owned(),
            );
        }
        if approval_id.trim().is_empty() {
            return Err(
                "La création d’un projet exige une approbation explicite enregistrée dans Desktop."
                    .to_owned(),
            );
        }

        let content_json = serde_json::to_string(content)
            .map_err(|error| format!("Impossible de sérialiser le projet initial : {error}"))?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let operation_id = format!("project-create-{project_id}");
        let operation = OperationRecord {
            operation_id: operation_id.clone(),
            project_id: project_id.to_owned(),
            draft_id: Some(draft_id.to_owned()),
            tool_id: "dossiers".to_owned(),
            status: "completed".to_owned(),
            settings: serde_json::json!({"action":"create-project-link","schema_version":1,"gui_approval_required":true}),
            inputs: serde_json::json!({"title":title,"projectId":project_id,"draftId":draft_id,"capcutPath":capcut_path}),
            outputs: serde_json::json!({"projectId":project_id,"draftId":draft_id,"human_approved_in_gui":true,"approvalId":approval_id}),
            error: None,
            created_at_ms: now,
            started_at_ms: Some(now),
            completed_at_ms: Some(now),
            duration_ms: Some(0),
        };
        let settings_json =
            serde_json::to_string(&operation.settings).map_err(|error| error.to_string())?;
        let inputs_json =
            serde_json::to_string(&operation.inputs).map_err(|error| error.to_string())?;
        let outputs_json =
            serde_json::to_string(&operation.outputs).map_err(|error| error.to_string())?;

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver la création du projet : {error}"))?;
        let existing: Option<(String, String, i64, Option<String>, Option<String>)> = transaction.query_row(
            "SELECT p.title,p.source,p.current_revision,l.draft_id,l.capcut_title
             FROM projects p LEFT JOIN capcut_links l ON l.project_id=p.project_id WHERE p.project_id=?1",
            [project_id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?)),
        ).optional().map_err(|error| format!("Impossible de vérifier le projet déjà créé : {error}"))?;
        if let Some((saved_title, source, revision, saved_draft, saved_capcut_title)) = existing {
            if saved_title != title
                || saved_draft.as_deref() != Some(draft_id)
                || saved_capcut_title.as_deref() != Some(title)
            {
                return Err("Une création partielle existe sous le même projectId, mais son titre ou sa liaison diffère.".to_owned());
            }
            let saved_content: String = transaction.query_row(
                "SELECT content_json FROM project_revisions WHERE project_id=?1 AND revision=?2",
                params![project_id, revision], |row| row.get(0),
            ).map_err(|error| format!("Impossible de vérifier la révision du projet créé : {error}"))?;
            let saved_value: Value = serde_json::from_str(&saved_content).map_err(|error| {
                format!("La révision initiale enregistrée est invalide : {error}")
            })?;
            let saved_links = saved_value.get("capcutDrafts").and_then(Value::as_array);
            if source != "native"
                || saved_value.get("projectId").and_then(Value::as_str) != Some(project_id)
                || saved_value.get("title").and_then(Value::as_str) != Some(title)
                || saved_links.is_none_or(|links| {
                    links.len() != 1
                        || links[0].get("draftId").and_then(Value::as_str) != Some(draft_id)
                        || links[0].get("label").and_then(Value::as_str) != Some(title)
                })
            {
                return Err("Le projectId existe déjà avec une version initiale ou une liaison différente; aucune donnée n’a été remplacée.".to_owned());
            }
            transaction.commit().map_err(|error| {
                format!("Impossible de clôturer la reprise du projet : {error}")
            })?;
            return Ok(NativeProjectSummary {
                project_id: project_id.to_owned(),
                title: title.to_owned(),
                current_revision: revision,
                draft_id: Some(draft_id.to_owned()),
                capcut_title: Some(title.to_owned()),
            });
        }
        let duplicate_title: Option<String> = transaction
            .query_row(
                "SELECT project_id FROM projects WHERE title=?1 LIMIT 1",
                [title],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier l’unicité du titre exact : {error}")
            })?;
        if let Some(owner) = duplicate_title {
            return Err(format!(
                "Le titre exact existe déjà dans le projet {owner}; aucune nouvelle association ne sera créée."
            ));
        }
        let draft_owner: Option<String> = transaction
            .query_row(
                "SELECT project_id FROM capcut_links WHERE draft_id=?1",
                [draft_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier l’unicité du draftId CapCut : {error}")
            })?;
        if let Some(owner) = draft_owner {
            return Err(format!(
                "Le draftId CapCut {draft_id} est déjà lié au projet {owner}."
            ));
        }
        transaction.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)",
            params![project_id,title,now],
        ).map_err(|error| format!("Impossible de créer le projet Desktop : {error}"))?;
        transaction.execute(
            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,?4)",
            params![project_id,title,content_json,now],
        ).map_err(|error| format!("Impossible d’enregistrer la première révision Desktop : {error}"))?;
        transaction.execute(
            "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
            params![project_id,draft_id,title,now],
        ).map_err(|error| format!("Impossible d’enregistrer la liaison CapCut exacte : {error}"))?;
        transaction.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,NULL,?9,?10,?11,?12)",
            params![operation.operation_id,operation.project_id,operation.draft_id,operation.tool_id,operation.status,settings_json,inputs_json,outputs_json,
                operation.created_at_ms,operation.started_at_ms,operation.completed_at_ms,operation.duration_ms],
        ).map_err(|error| format!("Le projet est préparé, mais son approbation n’a pas pu être enregistrée : {error}"))?;
        transaction.commit().map_err(|error| {
            format!("Impossible de valider ensemble projet, liaison et approbation : {error}")
        })?;
        Ok(NativeProjectSummary {
            project_id: project_id.to_owned(),
            title: title.to_owned(),
            current_revision: 1,
            draft_id: Some(draft_id.to_owned()),
            capcut_title: Some(title.to_owned()),
        })
    }

    pub fn list_project_media_assets(
        &self,
        project_id: &str,
    ) -> Result<Vec<(String, String, String, String)>, String> {
        let mut statement = self.connection.prepare(
            "SELECT asset_id,name,kind,storage_ref FROM media_assets WHERE project_id=?1 ORDER BY created_at_ms,asset_id",
        ).map_err(|error| format!("Impossible de préparer le catalogue des médias natifs : {error}"))?;
        let rows = statement
            .query_map([project_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|error| format!("Impossible de lire les médias natifs : {error}"))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| format!("Une entrée de média natif est illisible : {error}"))
    }

    pub fn setting_text(&self, key: &str) -> Result<Option<String>, String> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE setting_key=?1",
                [key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire le paramètre {key} : {error}"))?;
        value
            .map(|json| {
                serde_json::from_str::<String>(&json).map_err(|error| {
                    format!("Le paramètre {key} contient un texte invalide : {error}")
                })
            })
            .transpose()
    }

    pub fn setting_value(&self, key: &str) -> Result<Option<Value>, String> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE setting_key=?1",
                [key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire le réglage structuré {key} : {error}"))?;
        value
            .map(|json| {
                serde_json::from_str::<Value>(&json).map_err(|error| {
                    format!("Le réglage structuré {key} contient un JSON invalide : {error}")
                })
            })
            .transpose()
    }

    pub fn set_setting_value(&mut self, key: &str, value: &Value) -> Result<(), String> {
        let json = serde_json::to_string(value)
            .map_err(|error| format!("Impossible de sérialiser le réglage {key} : {error}"))?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        self.connection.execute(
            "INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES(?1,?2,?3)
             ON CONFLICT(setting_key) DO UPDATE SET value_json=excluded.value_json,updated_at_ms=excluded.updated_at_ms",
            params![key, json, now],
        ).map_err(|error| format!("Impossible d’enregistrer le réglage structuré {key} : {error}"))?;
        Ok(())
    }

    pub fn set_setting_text(&mut self, key: &str, value: &str) -> Result<(), String> {
        let json = serde_json::to_string(value)
            .map_err(|error| format!("Impossible de sérialiser le paramètre {key} : {error}"))?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        self.connection.execute(
            "INSERT INTO app_settings(setting_key,value_json,updated_at_ms) VALUES(?1,?2,?3)
             ON CONFLICT(setting_key) DO UPDATE SET value_json=excluded.value_json,updated_at_ms=excluded.updated_at_ms",
            params![key, json, now],
        ).map_err(|error| format!("Impossible d'enregistrer le paramètre {key} : {error}"))?;
        Ok(())
    }

    /// Returns the cached probe only when the normalized path, the byte length
    /// and the modification key still match the entry written last time.
    pub fn get_local_media_probe_cache(
        &self,
        canonical_path: &str,
        byte_len: u64,
        modified_key: &str,
    ) -> Result<Option<CachedLocalMediaProbe>, String> {
        let Ok(byte_len_sql) = i64::try_from(byte_len) else {
            return Ok(None);
        };
        let row = self
            .connection
            .query_row(
                "SELECT extension, kind, media_sha256, duration_us, width, height, fps_num, fps_den
                   FROM local_media_probe_cache
                  WHERE canonical_path = ?1 AND byte_len = ?2 AND modified_key = ?3",
                params![canonical_path, byte_len_sql, modified_key],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, i64>(7)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de lire le cache local des sondes médias : {error}")
            })?;
        let Some((
            extension,
            kind,
            media_sha256,
            duration_us,
            width,
            height,
            fps_num,
            fps_den,
        )) = row
        else {
            return Ok(None);
        };
        // A value that cannot be represented as `u32` is treated as a miss so the
        // media is re-inspected instead of surfacing a corrupt cache entry.
        let (Ok(width), Ok(height), Ok(fps_num), Ok(fps_den)) = (
            u32::try_from(width),
            u32::try_from(height),
            u32::try_from(fps_num),
            u32::try_from(fps_den),
        ) else {
            return Ok(None);
        };
        Ok(Some(CachedLocalMediaProbe {
            canonical_path: canonical_path.to_owned(),
            byte_len,
            modified_key: modified_key.to_owned(),
            extension,
            kind,
            media_sha256,
            duration_us,
            width,
            height,
            fps_num,
            fps_den,
        }))
    }

    pub fn upsert_local_media_probe_cache(
        &self,
        entry: &CachedLocalMediaProbe,
        updated_at_ms: i64,
    ) -> Result<(), String> {
        if entry.canonical_path.trim().is_empty() {
            return Err("La clé du cache média est vide.".to_owned());
        }
        if entry.media_sha256.len() != 64
            || !entry
                .media_sha256
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("L’empreinte média du cache doit être un SHA-256 hexadécimal.".into());
        }
        let byte_len = i64::try_from(entry.byte_len)
            .map_err(|_| "La taille du média dépasse la capacité du cache local.".to_owned())?;
        let width = i64::from(entry.width);
        let height = i64::from(entry.height);
        let fps_num = i64::from(entry.fps_num);
        let fps_den = i64::from(entry.fps_den.max(1));
        self.connection
            .execute(
                "INSERT INTO local_media_probe_cache (
                   canonical_path, byte_len, modified_key, extension, kind, media_sha256,
                   duration_us, width, height, fps_num, fps_den, updated_at_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(canonical_path) DO UPDATE SET
                   byte_len = excluded.byte_len,
                   modified_key = excluded.modified_key,
                   extension = excluded.extension,
                   kind = excluded.kind,
                   media_sha256 = excluded.media_sha256,
                   duration_us = excluded.duration_us,
                   width = excluded.width,
                   height = excluded.height,
                   fps_num = excluded.fps_num,
                   fps_den = excluded.fps_den,
                   updated_at_ms = excluded.updated_at_ms",
                params![
                    entry.canonical_path,
                    byte_len,
                    entry.modified_key,
                    entry.extension,
                    entry.kind,
                    entry.media_sha256,
                    entry.duration_us,
                    width,
                    height,
                    fps_num,
                    fps_den,
                    updated_at_ms
                ],
            )
            .map_err(|error| {
                format!("Impossible d’enregistrer la sonde média dans le cache local : {error}")
            })?;
        Ok(())
    }
}

fn parse_record_json(raw: &str, field: &str, record_id: &str) -> Result<Value, String> {
    serde_json::from_str(raw).map_err(|error| {
        format!("Le champ {field} de l’entrée {record_id} contient un JSON invalide : {error}")
    })
}

fn refresh_agent_dependency_states(plan: &mut RunPlan) {
    for index in 0..plan.tasks.len() {
        if matches!(
            plan.tasks[index].status.as_str(),
            "completed" | "failed" | "running" | "rejected"
        ) {
            continue;
        }
        let dependency_failed = plan.tasks[index].depends_on.iter().any(|dependency| {
            plan.tasks
                .iter()
                .find(|task| task.id == *dependency)
                .is_some_and(|task| {
                    matches!(
                        task.status.as_str(),
                        "failed" | "blocked_dependency" | "rejected"
                    )
                })
        });
        let dependencies_ready = plan.tasks[index].depends_on.iter().all(|dependency| {
            plan.tasks
                .iter()
                .find(|task| task.id == *dependency)
                .is_some_and(|task| task.status == "completed")
        });
        plan.tasks[index].status = if dependency_failed {
            "blocked_dependency".to_owned()
        } else if !dependencies_ready {
            "waiting_dependencies".to_owned()
        } else {
            match plan.tasks[index].executor {
                ExecutorKind::AgentPlan => "awaiting_agent".to_owned(),
                ExecutorKind::HumanReview => "awaiting_review".to_owned(),
                ExecutorKind::ReadOnlyTool if plan.tasks[index].local_operation.is_none() => {
                    "unsupported_local_task".to_owned()
                }
                ExecutorKind::ReadOnlyTool => plan.tasks[index].status.clone(),
            }
        };
    }
    plan.status = if plan
        .tasks
        .iter()
        .any(|task| task.executor == ExecutorKind::HumanReview && task.status == "rejected")
    {
        "review_rejected".to_owned()
    } else if plan
        .tasks
        .iter()
        .any(|task| task.status == "failed" || task.status == "blocked_dependency")
    {
        "checks_failed".to_owned()
    } else if plan
        .tasks
        .iter()
        .any(|task| task.executor == ExecutorKind::AgentPlan && task.status != "completed")
    {
        "awaiting_agent".to_owned()
    } else if plan
        .tasks
        .iter()
        .any(|task| task.executor == ExecutorKind::HumanReview && task.status != "completed")
    {
        "awaiting_review".to_owned()
    } else if plan.tasks.iter().all(|task| task.status == "completed") {
        if plan
            .tasks
            .iter()
            .any(|task| task.executor == ExecutorKind::HumanReview)
        {
            "plan_approved".to_owned()
        } else {
            "completed".to_owned()
        }
    } else if plan
        .tasks
        .iter()
        .any(|task| task.local_operation.is_some() && task.status != "completed")
    {
        "checks_completed".to_owned()
    } else {
        "plan_ready".to_owned()
    };
}

fn ensure_worker_pid_column(connection: &Connection) -> Result<(), String> {
    let has_worker_pid = {
        let mut statement = connection
            .prepare("PRAGMA table_info(runs)")
            .map_err(|error| format!("Impossible de vérifier le schéma local : {error}"))?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| format!("Impossible de lire le schéma local : {error}"))?;
        let mut found = false;
        for column in columns {
            if column.map_err(|error| format!("Nom de colonne SQLite invalide : {error}"))?
                == "worker_pid"
            {
                found = true;
                break;
            }
        }
        found
    };
    if has_worker_pid {
        return Ok(());
    }
    connection
        .execute("ALTER TABLE runs ADD COLUMN worker_pid INTEGER", [])
        .map_err(|error| format!("Impossible de mettre à jour le schéma local : {error}"))?;
    Ok(())
}

fn ensure_project_id_column(connection: &Connection) -> Result<(), String> {
    let has_project_id = {
        let mut statement = connection
            .prepare("PRAGMA table_info(runs)")
            .map_err(|error| format!("Impossible de vérifier le schéma local : {error}"))?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| format!("Impossible de lire le schéma local : {error}"))?;
        let mut found = false;
        for column in columns {
            if column.map_err(|error| format!("Nom de colonne SQLite invalide : {error}"))?
                == "project_id"
            {
                found = true;
                break;
            }
        }
        found
    };
    if has_project_id {
        return Ok(());
    }
    connection
        .execute("ALTER TABLE runs ADD COLUMN project_id TEXT", [])
        .map_err(|error| {
            format!("Impossible d’ajouter l’identité projet aux plans locaux : {error}")
        })?;
    Ok(())
}

fn ensure_nullable_project_registry_draft_id(connection: &Connection) -> Result<(), String> {
    let draft_required = {
        let mut statement = connection
            .prepare("PRAGMA table_info(project_registry)")
            .map_err(|error| {
                format!("Impossible de vérifier le schéma du registre projet : {error}")
            })?;
        let columns = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(1)?, row.get::<_, i64>(3)? != 0))
            })
            .map_err(|error| {
                format!("Impossible de lire le schéma du registre projet : {error}")
            })?;
        let mut draft_required = false;
        for column in columns {
            let (name, not_null) = column
                .map_err(|error| format!("Colonne du registre projet illisible : {error}"))?;
            if name == "draft_id" {
                draft_required = not_null;
                break;
            }
        }
        draft_required
    };
    if !draft_required {
        return Ok(());
    }
    connection
        .execute_batch(
            "BEGIN IMMEDIATE;
             ALTER TABLE project_registry RENAME TO project_registry_required_draft;
             CREATE TABLE project_registry (
               folder_id TEXT PRIMARY KEY,
               project_id TEXT NOT NULL UNIQUE,
               title TEXT NOT NULL,
               draft_id TEXT UNIQUE,
               archived INTEGER NOT NULL CHECK (archived IN (0,1)),
               link_status TEXT NOT NULL CHECK (link_status IN ('verified','blocked','missing','archived_unavailable')),
               observed_capcut_title TEXT,
               link_issue TEXT,
               source_fingerprint TEXT NOT NULL,
               updated_at_ms INTEGER NOT NULL
             );
             INSERT INTO project_registry(
               folder_id,project_id,title,draft_id,archived,link_status,
               observed_capcut_title,link_issue,source_fingerprint,updated_at_ms
             )
             SELECT folder_id,project_id,title,draft_id,archived,link_status,
                    observed_capcut_title,link_issue,source_fingerprint,updated_at_ms
             FROM project_registry_required_draft;
             DROP TABLE project_registry_required_draft;
             COMMIT;",
        )
        .map_err(|error| format!("Migration sûre du draftId archivé nullable échouée : {error}"))
}

fn migrate_script_visual_documents_per_chronology(connection: &mut Connection) -> Result<(), String> {
    let table_exists: bool = connection
        .query_row(
            "SELECT EXISTS (
               SELECT 1 FROM sqlite_master
               WHERE type='table' AND name='studio_script_visual_documents'
             )",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("Impossible de vérifier le schéma Visuels du script : {error}"))?;
    let has_composition_id = if table_exists {
        let mut statement = connection
            .prepare("PRAGMA table_info(studio_script_visual_documents)")
            .map_err(|error| format!("Impossible de lire les colonnes Visuels du script : {error}"))?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| format!("Impossible de lister les colonnes Visuels du script : {error}"))?;
        let mut found = false;
        for col in columns {
            if col.map_err(|error| format!("Colonne Visuels illisible : {error}"))? == "composition_id" {
                found = true;
                break;
            }
        }
        found
    } else {
        false
    };

    if table_exists && has_composition_id {
        connection
            .execute_batch(
                "BEGIN IMMEDIATE;
                 CREATE INDEX IF NOT EXISTS studio_script_visual_documents_project
                   ON studio_script_visual_documents(project_id, updated_at_ms DESC, document_id);
                 PRAGMA user_version = 18;
                 COMMIT;",
            )
            .map_err(|error| format!("Impossible de finaliser le schéma Visuels par chronologie : {error}"))?;
        return Ok(());
    }

    connection
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|error| format!("Impossible de suspendre les clés étrangères pour la migration v18 : {error}"))?;

    let migration_result = (|| -> Result<(), String> {
        if !table_exists {
            connection
                .execute_batch(
                    "BEGIN IMMEDIATE;
                     CREATE TABLE studio_script_visual_documents (
                       document_id TEXT PRIMARY KEY,
                       project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
                       composition_id TEXT NOT NULL DEFAULT '',
                       revision INTEGER NOT NULL CHECK(revision > 0),
                       payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
                       created_at_ms INTEGER NOT NULL,
                       updated_at_ms INTEGER NOT NULL,
                       UNIQUE(project_id, composition_id)
                     );
                     CREATE INDEX IF NOT EXISTS studio_script_visual_documents_project
                       ON studio_script_visual_documents(project_id, updated_at_ms DESC, document_id);
                     PRAGMA user_version = 18;
                     COMMIT;",
                )
                .map_err(|error| format!("Impossible de créer Visuels par chronologie : {error}"))?;
            return Ok(());
        }

        let compositions_has_created_at: bool = connection
            .query_row(
                "SELECT EXISTS (
                   SELECT 1 FROM pragma_table_info('studio_compositions')
                   WHERE name = 'created_at_ms'
                 )",
                [],
                |row| row.get(0),
            )
            .unwrap_or(false);
        let fallback_comp_subquery = if compositions_has_created_at {
            "(SELECT c.composition_id
              FROM studio_compositions c
              WHERE c.project_id = d.project_id
              ORDER BY c.created_at_ms ASC, c.composition_id ASC
              LIMIT 1)"
        } else {
            "(SELECT c.composition_id
              FROM studio_compositions c
              WHERE c.project_id = d.project_id
              ORDER BY c.composition_id ASC
              LIMIT 1)"
        };
        let sql = format!(
            "BEGIN IMMEDIATE;
             CREATE TABLE studio_script_visual_documents_v18 (
               document_id TEXT PRIMARY KEY,
               project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
               composition_id TEXT NOT NULL DEFAULT '',
               revision INTEGER NOT NULL CHECK(revision > 0),
               payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
               created_at_ms INTEGER NOT NULL,
               updated_at_ms INTEGER NOT NULL,
               UNIQUE(project_id, composition_id)
             );
             INSERT INTO studio_script_visual_documents_v18
               (document_id, project_id, composition_id, revision, payload_json, created_at_ms, updated_at_ms)
             SELECT
               d.document_id,
               d.project_id,
               COALESCE(
                 (
                   SELECT c.composition_id
                   FROM studio_compositions c
                   WHERE c.project_id = d.project_id
                     AND c.composition_id = json_extract(d.payload_json, '$.source.composition_id')
                   LIMIT 1
                 ),
                 {fallback_comp_subquery},
                 ''
               ),
               d.revision,
               d.payload_json,
               d.created_at_ms,
               d.updated_at_ms
             FROM studio_script_visual_documents d;
             DROP TABLE studio_script_visual_documents;
             ALTER TABLE studio_script_visual_documents_v18
               RENAME TO studio_script_visual_documents;
             CREATE INDEX IF NOT EXISTS studio_script_visual_documents_project
               ON studio_script_visual_documents(project_id, updated_at_ms DESC, document_id);
             PRAGMA user_version = 18;
             COMMIT;"
        );
        connection
            .execute_batch(&sql)
            .map_err(|error| format!("Impossible de migrer Visuels du script par chronologie : {error}"))?;
        Ok(())
    })();

    let restore_fk = connection.execute_batch("PRAGMA foreign_keys = ON;");
    migration_result?;
    restore_fk.map_err(|error| format!("Impossible de réactiver les clés étrangères après migration v18 : {error}"))?;
    Ok(())
}

fn validate_project_binding(
    connection: &Connection,
    project_id: &str,
    project_title: &str,
) -> Result<(), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let title: Option<String> = connection
        .query_row(
            "SELECT title FROM projects WHERE project_id = ?1 AND archived_at_ms IS NULL",
            [project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier le projet du plan : {error}"))?;
    let Some(title) = title else {
        return Err(format!(
            "Le projet natif {project_id} n’existe pas ou est archivé."
        ));
    };
    if title != project_title {
        return Err(format!(
            "Le titre du plan ne correspond pas exactement au project_id {project_id}."
        ));
    }
    Ok(())
}

fn ensure_plan_project_is_active(connection: &Connection, plan: &RunPlan) -> Result<(), String> {
    let project_id = plan.project_id.as_deref().ok_or_else(|| {
        format!(
            "Le plan {} est historique et sans projectId; ouvre-le en lecture seule, puis recrée-le depuis un projet actif pour le reprendre.",
            plan.run_id
        )
    })?;
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Le projectId du plan est invalide; son exécution est bloquée.".to_owned());
    }
    let exists: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE project_id = ?1 AND archived_at_ms IS NULL)",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("Impossible de vérifier le projet du plan : {error}"))?;
    if !exists {
        return Err(format!(
            "Le projet {} lié au plan n’existe plus ou est archivé; son exécution est bloquée.",
            project_id
        ));
    }
    Ok(())
}

fn ensure_run_project_consistency(
    plan: &RunPlan,
    stored_project_id: Option<&str>,
) -> Result<(), String> {
    if plan.project_id.as_deref() != stored_project_id {
        return Err(format!(
            "Le projectId du plan {} ne correspond pas à son identité enregistrée; aucune modification n’a été appliquée.",
            plan.run_id
        ));
    }
    if plan
        .project_id
        .as_deref()
        .is_some_and(|project_id| project_id.trim().is_empty())
    {
        return Err(
            "Le projectId du plan est vide; aucune modification n’a été appliquée.".to_owned(),
        );
    }
    Ok(())
}

fn unix_time_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn checked_page(offset: usize, limit: usize) -> Result<(i64, i64), String> {
    if !(1..=100).contains(&limit) {
        return Err("La limite de page doit être comprise entre 1 et 100.".to_owned());
    }
    let offset = i64::try_from(offset)
        .map_err(|_| "L’offset de page dépasse la plage SQLite.".to_owned())?;
    let limit = i64::try_from(limit)
        .map_err(|_| "La limite de page dépasse la plage SQLite.".to_owned())?;
    Ok((offset, limit))
}

fn process_is_running(pid: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        return windows_process::is_running(pid);
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        Err("La reprise d’un worker ne peut être vérifiée que sur Windows.".to_owned())
    }
}

#[cfg(windows)]
mod windows_process {
    use std::ffi::c_void;
    use std::io;

    const SYNCHRONIZE: u32 = 0x0010_0000;
    pub(super) const WAIT_OBJECT_0: u32 = 0x0000_0000;
    pub(super) const WAIT_TIMEOUT: u32 = 0x0000_0102;
    const WAIT_FAILED: u32 = 0xffff_ffff;
    pub(super) const ERROR_INVALID_PARAMETER: i32 = 87;

    // SAFETY: These declarations use the Win32 `HANDLE`, `DWORD`, `BOOL`, and system ABI
    // signatures for Kernel32 process synchronization functions.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, milliseconds: u32) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub(super) fn is_running(pid: u32) -> Result<bool, String> {
        if pid == 0 {
            return Err("Le PID enregistré pour le worker est invalide.".to_owned());
        }

        // SAFETY: The call receives a nonzero PID and requests only `SYNCHRONIZE`; it does not
        // dereference caller pointers and returns either a process handle or null.
        let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return process_open_failure(pid, io::Error::last_os_error());
        }

        // SAFETY: `handle` is the live process handle returned above with `SYNCHRONIZE` access;
        // a zero timeout only queries whether the process object is already signaled.
        let wait_result = unsafe { WaitForSingleObject(handle, 0) };
        let wait_result = if wait_result == WAIT_FAILED {
            Err(io::Error::last_os_error())
        } else {
            Ok(wait_result)
        };

        // SAFETY: `handle` is the single still-open handle returned by `OpenProcess` above.
        let close_result = unsafe { CloseHandle(handle) };
        let close_error = (close_result == 0).then(io::Error::last_os_error);

        match (process_wait_result(pid, wait_result), close_error) {
            (Ok(is_running), None) => Ok(is_running),
            (Err(wait_error), None) => Err(wait_error),
            (Ok(_), Some(close_error)) => Err(format!(
                "Impossible de fermer le handle du processus {pid} : {close_error}"
            )),
            (Err(wait_error), Some(close_error)) => Err(format!(
                "{wait_error} Impossible de fermer le handle du processus {pid} : {close_error}"
            )),
        }
    }

    pub(super) fn process_open_failure(pid: u32, error: io::Error) -> Result<bool, String> {
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER) {
            return Ok(false);
        }
        Err(format!(
            "Impossible d’ouvrir le processus {pid} pour vérifier son état : {error}"
        ))
    }

    pub(super) fn process_wait_result(
        pid: u32,
        result: Result<u32, io::Error>,
    ) -> Result<bool, String> {
        match result {
            Ok(WAIT_OBJECT_0) => Ok(false),
            Ok(WAIT_TIMEOUT) => Ok(true),
            Ok(code) => Err(format!(
                "Windows a renvoyé l’état d’attente inattendu 0x{code:08x} pour le processus {pid}."
            )),
            Err(error) => Err(format!(
                "Impossible d’attendre l’état du processus {pid} : {error}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(version, CURRENT_SCHEMA_VERSION as i64);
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
        assert_eq!(reopened_version, CURRENT_SCHEMA_VERSION as i64);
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
}
