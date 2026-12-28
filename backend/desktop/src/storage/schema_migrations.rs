use rusqlite::{Connection, TransactionBehavior};

pub(super) fn initialize_schema(
    connection: &mut Connection,
    current_schema_version: i64,
) -> Result<(), String> {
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
        ensure_worker_pid_column(connection)?;
        ensure_project_id_column(connection)?;
        ensure_nullable_project_registry_draft_id(connection)?;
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
                   status TEXT NOT NULL CHECK(status IN ('pending','in_progress','to_verify','resolved','dismissed','blocked','open')),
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
            migrate_script_visual_documents_per_chronology(connection)?;
        }
        // Idempotent table check without bumping user_version (storage/mod.rs stays untouched at v18).
        migrate_design_comments_allow_dismissed(connection)?;

    Ok(())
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

fn migrate_design_comments_allow_dismissed(connection: &mut Connection) -> Result<(), String> {
    let table_sql: Option<String> = connection
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='studio_design_comments'",
            [],
            |row| row.get(0),
        )
        .ok();
    let Some(sql) = table_sql else {
        return Ok(());
    };
    if sql.contains("'dismissed'") {
        return Ok(());
    }

    connection
        .execute_batch("PRAGMA foreign_keys = OFF;")
        .map_err(|error| format!("Impossible de suspendre les clés étrangères pour la migration dismissed : {error}"))?;
    let migration_result = connection
        .execute_batch(
            "BEGIN IMMEDIATE;
             DROP TABLE IF EXISTS studio_design_comments_dismissed_fix;
             CREATE TABLE studio_design_comments_dismissed_fix (
               comment_id TEXT PRIMARY KEY,
               project_id TEXT NOT NULL REFERENCES project_registry(project_id) ON DELETE RESTRICT,
               revision_id TEXT NOT NULL REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT,
               kind TEXT NOT NULL CHECK(kind IN ('correct','redo','note')),
               anchor_type TEXT NOT NULL CHECK(anchor_type IN ('general','point','region')),
               anchor_json TEXT NOT NULL,
               body TEXT NOT NULL,
               status TEXT NOT NULL CHECK(status IN ('pending','in_progress','to_verify','resolved','dismissed','blocked','open')),
               revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0),
               corrected_revision_id TEXT REFERENCES studio_design_revisions(revision_id) ON DELETE RESTRICT,
               created_at_ms INTEGER NOT NULL,
               updated_at_ms INTEGER NOT NULL
             );
             INSERT INTO studio_design_comments_dismissed_fix
               (comment_id, project_id, revision_id, kind, anchor_type, anchor_json, body, status, revision, corrected_revision_id, created_at_ms, updated_at_ms)
             SELECT
               comment_id, project_id, revision_id, kind, anchor_type, anchor_json, body, status, revision, corrected_revision_id, created_at_ms, updated_at_ms
             FROM studio_design_comments;
             DROP TABLE studio_design_comments;
             ALTER TABLE studio_design_comments_dismissed_fix RENAME TO studio_design_comments;
             CREATE INDEX IF NOT EXISTS studio_design_comments_revision ON studio_design_comments(revision_id,created_at_ms);
             CREATE INDEX IF NOT EXISTS studio_design_comments_queue ON studio_design_comments(project_id,status,created_at_ms);
             COMMIT;",
        )
        .map_err(|error| format!("Impossible de migrer studio_design_comments (statut dismissed) : {error}"));
    if migration_result.is_err() {
        let _ = connection.execute_batch("ROLLBACK;");
    }
    let restore_fk = connection.execute_batch("PRAGMA foreign_keys = ON;");
    migration_result?;
    restore_fk.map_err(|error| format!("Impossible de réactiver les clés étrangères après migration dismissed : {error}"))?;
    Ok(())
}

