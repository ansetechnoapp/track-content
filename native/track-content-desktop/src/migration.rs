//! Lecture et import explicite des projets depuis la base D1 locale.
//!
//! La base source est toujours ouverte en lecture seule. L'aperçu est un
//! instantané versionné; appliquer un import exige la même empreinte que celle
//! montrée à l'utilisateur.

use crate::storage::Database;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserToolRunImport {
    Imported,
    Replayed,
    UpdatedWithPreviousVersion,
    ConflictPreservedOlderVersion,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum D1LinkDisposition {
    None,
    Safe,
    Blocked,
}

#[derive(Debug)]
struct ExistingBrowserOperation {
    project_id: String,
    draft_id: Option<String>,
    tool_id: String,
    status: String,
    settings_json: String,
    inputs_json: String,
    outputs_json: String,
    error: Option<String>,
    created_at_ms: i64,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
    duration_ms: Option<i64>,
}

#[derive(Clone)]
struct D1Project {
    project_id: String,
    title: String,
    archived_at_ms: Option<i64>,
    project_json: String,
    fingerprint: String,
    draft_id: Option<String>,
    capcut_title: Option<String>,
    link_issue: Option<String>,
    history: Vec<D1HistoryRevision>,
}

#[derive(Clone)]
struct D1HistoryRevision {
    source_revision: i64,
    title: String,
    document_json: String,
    created_at: String,
    fingerprint: String,
    created_at_ms: i64,
}

struct D1Snapshot {
    source: PathBuf,
    fingerprint: String,
    projects: Vec<D1Project>,
}

struct BrowserSnapshot {
    source: PathBuf,
    fingerprint: String,
    local_storage: BTreeMap<String, String>,
    indexed_databases: Vec<Value>,
    projects: Vec<Value>,
    indexed_store_count: usize,
    indexed_record_count: usize,
    embedded_binary_bytes: u64,
}

#[derive(Clone)]
struct BrowserBinaryFile {
    sha256: String,
    mime_type: String,
    size_bytes: u64,
    storage_ref: String,
}

#[derive(Default)]
struct BrowserBinaryCleanup {
    created_files: Vec<PathBuf>,
    committed: bool,
}

impl BrowserBinaryCleanup {
    fn track_created_file(&mut self, path: PathBuf) {
        self.created_files.push(path);
    }

    fn commit(&mut self) {
        self.committed = true;
    }

    fn rollback_with<F>(&mut self, mut remove_file: F) -> Result<(), String>
    where
        F: FnMut(&Path) -> std::io::Result<()>,
    {
        let mut failures = Vec::new();
        for path in self.created_files.drain(..).rev() {
            if let Err(error) = remove_file(&path) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    failures.push(format!("{}: {error}", path.display()));
                }
            }
        }
        // The explicit rollback path reports failures to the caller. Do not retry
        // them silently from Drop after that diagnostic has been constructed.
        self.committed = true;
        if failures.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "Le nettoyage des blobs créés a échoué : {}",
                failures.join("; ")
            ))
        }
    }

    fn preserve_primary_error(&mut self, primary_error: String) -> String {
        self.preserve_primary_error_with(primary_error, |path| fs::remove_file(path))
    }

    fn preserve_primary_error_with<F>(&mut self, primary_error: String, remove_file: F) -> String
    where
        F: FnMut(&Path) -> std::io::Result<()>,
    {
        match self.rollback_with(remove_file) {
            Ok(()) => primary_error,
            Err(cleanup_error) => format!("{primary_error}; {cleanup_error}"),
        }
    }
}

impl Drop for BrowserBinaryCleanup {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        // Best-effort panic unwinding fallback. Ordinary Result errors use the
        // explicit rollback path above so cleanup failures reach the caller.
        for path in self.created_files.drain(..).rev() {
            let _ = fs::remove_file(path);
        }
    }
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

const MAX_BROWSER_EXPORT_BYTES: u64 = 512 * 1024 * 1024;
const TOOLS_STATE_STORAGE_KEY: &str = "track-content:tools-state:v1";

fn browser_tool_runs(local_storage: &BTreeMap<String, String>) -> Result<Vec<Value>, String> {
    let Some(raw) = local_storage.get(TOOLS_STATE_STORAGE_KEY) else {
        return Ok(Vec::new());
    };
    let value: Value = serde_json::from_str(raw).map_err(|error| {
        format!("L’état historique des outils navigateur n’est pas un JSON valide : {error}")
    })?;
    let Some(object) = value.as_object() else {
        return Err("L’état historique des outils navigateur doit être un objet JSON.".to_owned());
    };
    match object.get("runs") {
        None => Ok(Vec::new()),
        Some(Value::Array(runs)) => Ok(runs.clone()),
        Some(_) => Err(
            "La liste des exécutions historiques de l’état navigateur n’est pas un tableau."
                .to_owned(),
        ),
    }
}

fn browser_imported_run_outputs(
    run: &Value,
    run_fingerprint: &str,
    source_fingerprint: &str,
    previous_versions: Vec<Value>,
) -> Value {
    let object = run.as_object();
    let mut outputs = serde_json::json!({
        "output_ids": object.and_then(|object| object.get("outputIds")).cloned().unwrap_or_else(|| Value::Array(Vec::new())),
        "proof": object.and_then(|object| object.get("proof")),
        "next_action": object.and_then(|object| object.get("nextAction")),
        "raw_status": object.and_then(|object| object.get("status")).and_then(Value::as_str).unwrap_or_default(),
        "updated_at": object.and_then(|object| object.get("updatedAt")),
    });
    if let Some(outputs) = outputs.as_object_mut() {
        outputs.insert(
            "_browser_import".to_owned(),
            serde_json::json!({
                "schema_version": 1,
                "current_run_fingerprint": run_fingerprint,
                "current_source_fingerprint": source_fingerprint,
                "current_run": run,
                "previous_versions": previous_versions,
            }),
        );
    }
    outputs
}

fn browser_run_version(
    run: Value,
    run_fingerprint: &str,
    source_fingerprint: &str,
    resolution: &str,
) -> Value {
    serde_json::json!({
        "run_fingerprint": run_fingerprint,
        "source_fingerprint": source_fingerprint,
        "resolution": resolution,
        "run": run,
    })
}

fn browser_run_updated_at(run: &Value) -> Option<i64> {
    run.get("updatedAt")
        .and_then(Value::as_str)
        .and_then(parse_iso_timestamp_ms)
}

fn existing_operation_version(operation: &ExistingBrowserOperation) -> Value {
    serde_json::json!({
        "version_kind": "existing-desktop-operation",
        "project_id": operation.project_id,
        "draft_id": operation.draft_id,
        "tool_id": operation.tool_id,
        "status": operation.status,
        "settings_json": operation.settings_json,
        "inputs_json": operation.inputs_json,
        "outputs_json": operation.outputs_json,
        "error": operation.error,
        "created_at_ms": operation.created_at_ms,
        "started_at_ms": operation.started_at_ms,
        "completed_at_ms": operation.completed_at_ms,
        "duration_ms": operation.duration_ms,
    })
}

fn insert_browser_tool_run(
    transaction: &rusqlite::Transaction<'_>,
    run: &Value,
    source_fingerprint: &str,
) -> Result<BrowserToolRunImport, String> {
    let Some(object) = run.as_object() else {
        return Ok(BrowserToolRunImport::Blocked);
    };
    let string = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
    };
    let operation_id = string("operationId");
    let project_id = string("projectId");
    let tool_id = string("toolId");
    let raw_status = string("status");
    let created_at_ms = string("createdAt").to_owned();
    let Some(created_at_ms) = parse_iso_timestamp_ms(&created_at_ms) else {
        return Ok(BrowserToolRunImport::Blocked);
    };
    if operation_id.is_empty()
        || operation_id.len() > 180
        || project_id.is_empty()
        || tool_id.is_empty()
        || !matches!(
            raw_status,
            "queued" | "running" | "completed" | "failed" | "cancelled"
        )
        || !matches!(
            tool_id,
            "speech"
                | "captures"
                | "voice"
                | "audio"
                | "capcut"
                | "reuse"
                | "comparison"
                | "motion"
                | "dynamic-text"
                | "quiz-video"
                | "frame-animation"
                | "visual-variation"
                | "compilation"
                | "hyperframes"
                | "vectorize"
        )
    {
        return Ok(BrowserToolRunImport::Blocked);
    }
    let project_exists: bool = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM projects WHERE project_id=?1)",
            [project_id],
            |row| row.get(0),
        )
        .map_err(|error| {
            format!(
                "Impossible de vérifier le projet {project_id} d’une exécution navigateur : {error}"
            )
        })?;
    if !project_exists {
        return Ok(BrowserToolRunImport::Blocked);
    }
    let source_draft_id = string("draftId");
    if !source_draft_id.is_empty() {
        let linked_draft: Option<String> = transaction
            .query_row(
                "SELECT draft_id FROM capcut_links WHERE project_id=?1",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier la liaison CapCut de {project_id} : {error}")
            })?;
        if linked_draft.as_deref() != Some(source_draft_id) {
            return Ok(BrowserToolRunImport::Blocked);
        }
    }
    let run_fingerprint = sha256(&serde_json::to_vec(run).map_err(|error| {
        format!("Exécution navigateur {operation_id} impossible à empreindre : {error}")
    })?);
    let existing: Option<ExistingBrowserOperation> = transaction.query_row(
        "SELECT project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms
         FROM operations WHERE operation_id=?1", [operation_id],
        |row| Ok(ExistingBrowserOperation {
            project_id: row.get(0)?, draft_id: row.get(1)?, tool_id: row.get(2)?, status: row.get(3)?,
            settings_json: row.get(4)?, inputs_json: row.get(5)?, outputs_json: row.get(6)?, error: row.get(7)?,
            created_at_ms: row.get(8)?, started_at_ms: row.get(9)?, completed_at_ms: row.get(10)?, duration_ms: row.get(11)?,
        }),
    ).optional().map_err(|error| format!("Impossible de vérifier l’identifiant d’exécution {operation_id} : {error}"))?;
    let mut previous_versions = Vec::new();
    let mut import_outcome = BrowserToolRunImport::Imported;
    let mut keep_existing_current: Option<(Value, String, String)> = None;
    if let Some(existing) = existing {
        if existing.project_id != project_id || existing.tool_id != tool_id {
            return Ok(BrowserToolRunImport::Blocked);
        }
        let previous_outputs: Value = serde_json::from_str(&existing.outputs_json)
            .unwrap_or_else(|_| Value::String(existing.outputs_json.clone()));
        let previous_import = previous_outputs.get("_browser_import");
        let previous_run_fingerprint = previous_import
            .and_then(|import| import.get("current_run_fingerprint"))
            .and_then(Value::as_str);
        let previous_current_run = previous_import
            .and_then(|import| import.get("current_run"))
            .cloned();
        if previous_run_fingerprint == Some(run_fingerprint.as_str()) {
            return Ok(BrowserToolRunImport::Replayed);
        }
        if let Some(versions) = previous_import
            .and_then(|import| import.get("previous_versions"))
            .and_then(Value::as_array)
        {
            if versions.iter().any(|version| {
                version.get("run_fingerprint").and_then(Value::as_str)
                    == Some(run_fingerprint.as_str())
            }) {
                return Ok(BrowserToolRunImport::Replayed);
            }
            previous_versions.extend(versions.iter().cloned());
        }
        if let (Some(fingerprint), Some(previous_run)) =
            (previous_run_fingerprint, previous_current_run)
        {
            let previous_source = previous_import
                .and_then(|import| import.get("current_source_fingerprint"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            // Only a strictly newer UTC updatedAt may become current. Ties or
            // unparseable timestamps are retained as conflicts without demoting
            // the version already selected as current.
            let incoming_is_newer = match (
                browser_run_updated_at(run),
                browser_run_updated_at(&previous_run),
            ) {
                (Some(incoming), Some(current)) => incoming > current,
                _ => false,
            };
            if incoming_is_newer {
                previous_versions.push(browser_run_version(
                    previous_run,
                    fingerprint,
                    previous_source,
                    "superseded-by-newer-updatedAt",
                ));
                import_outcome = BrowserToolRunImport::UpdatedWithPreviousVersion;
            } else {
                previous_versions.push(browser_run_version(
                    run.clone(),
                    &run_fingerprint,
                    source_fingerprint,
                    "older-or-ambiguous-updatedAt",
                ));
                keep_existing_current = Some((
                    previous_run,
                    fingerprint.to_owned(),
                    previous_source.to_owned(),
                ));
                import_outcome = BrowserToolRunImport::ConflictPreservedOlderVersion;
            }
        } else {
            previous_versions.push(existing_operation_version(&existing));
            import_outcome = BrowserToolRunImport::UpdatedWithPreviousVersion;
        }
    }
    let status = if matches!(raw_status, "queued" | "running") {
        "interrupted"
    } else {
        raw_status
    };
    let settings_json = serde_json::to_string(object.get("settings").unwrap_or(&Value::Null))
        .map_err(|error| format!("Paramètres de l’exécution {operation_id} invalides : {error}"))?;
    let inputs_json = serde_json::to_string(&serde_json::json!({
        "input_asset_ids": object.get("inputAssetIds").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
        "input_fingerprints": object.get("inputFingerprints").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
    })).map_err(|error| format!("Entrées de l’exécution {operation_id} invalides : {error}"))?;
    let preserves_existing_current = keep_existing_current.is_some();
    let outputs = if let Some((current_run, current_fingerprint, current_source)) =
        keep_existing_current
    {
        browser_imported_run_outputs(
            &current_run,
            &current_fingerprint,
            &current_source,
            previous_versions,
        )
    } else {
        browser_imported_run_outputs(run, &run_fingerprint, source_fingerprint, previous_versions)
    };
    let outputs_json = serde_json::to_string(&outputs)
        .map_err(|error| format!("Sorties de l’exécution {operation_id} invalides : {error}"))?;
    let error = object
        .get("error")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    let draft_id = if source_draft_id.is_empty() {
        None
    } else {
        Some(source_draft_id)
    };
    if matches!(
        import_outcome,
        BrowserToolRunImport::UpdatedWithPreviousVersion
            | BrowserToolRunImport::ConflictPreservedOlderVersion
    ) {
        let changed = if preserves_existing_current {
            transaction.execute(
                "UPDATE operations SET outputs_json=?2 WHERE operation_id=?1 AND project_id=?3 AND tool_id=?4",
                params![operation_id, outputs_json, project_id, tool_id],
            )
        } else {
            transaction.execute(
                "UPDATE operations SET draft_id=?2,status=?3,settings_json=?4,inputs_json=?5,outputs_json=?6,error=?7,created_at_ms=?8,started_at_ms=NULL,completed_at_ms=NULL,duration_ms=NULL
                 WHERE operation_id=?1 AND project_id=?9 AND tool_id=?10",
                params![operation_id, draft_id, status, settings_json, inputs_json, outputs_json, error, created_at_ms, project_id, tool_id],
            )
        }.map_err(|error| format!("Impossible de conserver la nouvelle version de l’exécution navigateur {operation_id} : {error}"))?;
        if changed != 1 {
            return Err(format!(
                "L’opération {operation_id} a changé pendant la conservation de sa nouvelle version."
            ));
        }
        Ok(import_outcome)
    } else {
        let inserted = transaction.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,NULL,NULL,NULL)",
            params![operation_id, project_id, draft_id, tool_id, status,
                settings_json, inputs_json, outputs_json, error, created_at_ms],
        ).map_err(|error| format!("Impossible d’enregistrer l’exécution navigateur {operation_id} : {error}"))?;
        if inserted == 1 {
            Ok(BrowserToolRunImport::Imported)
        } else {
            Ok(BrowserToolRunImport::Blocked)
        }
    }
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

fn scan_projects(value: &Value, output: &mut Vec<Value>) {
    match value {
        Value::Array(items) => {
            for item in items {
                scan_projects(item, output);
            }
        }
        Value::Object(object) => {
            let has_identity = object
                .get("projectId")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.trim().is_empty())
                && object
                    .get("title")
                    .and_then(Value::as_str)
                    .is_some_and(|title| !title.trim().is_empty());
            let looks_like_project = object.contains_key("capcutDrafts")
                || object.contains_key("comparison")
                || object.contains_key("media")
                || object.contains_key("productionIntent");
            if has_identity && looks_like_project {
                output.push(value.clone());
            }
            for nested in object.values() {
                scan_projects(nested, output);
            }
        }
        _ => {}
    }
}

fn browser_projects(snapshot: &Value) -> Vec<Value> {
    let mut candidates = Vec::new();
    if let Some(local_storage) = snapshot.get("local_storage").and_then(Value::as_object) {
        for raw in local_storage.values().filter_map(Value::as_str) {
            if let Ok(value) = serde_json::from_str::<Value>(raw) {
                scan_projects(&value, &mut candidates);
            }
        }
    }
    if let Some(databases) = snapshot.get("indexed_db").and_then(Value::as_array) {
        for database in databases {
            let Some(stores) = database.get("stores").and_then(Value::as_array) else {
                continue;
            };
            for store in stores {
                let Some(entries) = store.get("entries").and_then(Value::as_array) else {
                    continue;
                };
                for entry in entries {
                    if let Some(value) = entry.get("value") {
                        scan_projects(value, &mut candidates);
                    }
                }
            }
        }
    }
    let mut unique = BTreeMap::new();
    for project in candidates {
        let project_id = project
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let serialized = serde_json::to_string(&project).unwrap_or_default();
        unique.insert(
            (project_id.to_owned(), sha256(serialized.as_bytes())),
            project,
        );
    }
    unique.into_values().collect()
}

fn count_embedded_binary(value: &Value) -> u64 {
    match value {
        Value::Array(items) => items.iter().map(count_embedded_binary).sum(),
        Value::Object(object) => {
            let own = if object.contains_key("base64") {
                object
                    .get("size")
                    .and_then(Value::as_u64)
                    .or_else(|| {
                        object.get("base64").and_then(Value::as_str).map(|text| {
                            let padding = text
                                .as_bytes()
                                .iter()
                                .rev()
                                .take_while(|byte| **byte == b'=')
                                .count() as u64;
                            (((text.len() as u64) * 3) / 4).saturating_sub(padding)
                        })
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            own.saturating_add(object.values().map(count_embedded_binary).sum::<u64>())
        }
        _ => 0,
    }
}

fn read_browser_snapshot(path: &Path) -> Result<BrowserSnapshot, String> {
    let source = path.canonicalize().map_err(|error| {
        format!(
            "Impossible de résoudre l'export navigateur {} : {error}",
            path.display()
        )
    })?;
    let metadata = fs::metadata(&source).map_err(|error| {
        format!(
            "Impossible de lire l'export navigateur {} : {error}",
            source.display()
        )
    })?;
    if !metadata.is_file() {
        return Err("L'export navigateur doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > MAX_BROWSER_EXPORT_BYTES {
        return Err(format!(
            "L'export navigateur dépasse la limite d'import de {} Mio.",
            MAX_BROWSER_EXPORT_BYTES / (1024 * 1024)
        ));
    }
    let bytes = fs::read(&source)
        .map_err(|error| format!("Impossible d'ouvrir l'export navigateur : {error}"))?;
    let payload: Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("L'export navigateur n'est pas un JSON valide : {error}"))?;
    if payload.get("schema_version").and_then(Value::as_u64) != Some(1)
        || payload.get("kind").and_then(Value::as_str)
            != Some("track-content-browser-storage-export")
    {
        return Err("Le fichier ne correspond pas au format d'export Track Content v1.".to_owned());
    }
    let local_storage = payload
        .get("local_storage")
        .and_then(Value::as_object)
        .ok_or_else(|| "L'export ne contient pas son objet local_storage.".to_owned())?
        .iter()
        .map(|(key, value)| {
            value
                .as_str()
                .map(|value| (key.clone(), value.to_owned()))
                .ok_or_else(|| format!("La valeur localStorage « {key} » n'est pas une chaîne."))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    let indexed_databases = payload
        .get("indexed_db")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| "L'export ne contient pas son tableau indexed_db.".to_owned())?;
    let mut indexed_record_count = 0;
    let mut indexed_store_count = 0;
    let mut seen_database_names = HashSet::new();
    for database in &indexed_databases {
        let db_name = database
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if db_name.is_empty() {
            return Err("Une base IndexedDB exportée n'a pas de nom.".to_owned());
        }
        if !seen_database_names.insert(db_name.to_owned()) {
            return Err(format!(
                "La base IndexedDB « {db_name} » apparaît plusieurs fois dans l'export."
            ));
        }
        if database
            .get("version")
            .and_then(Value::as_i64)
            .is_none_or(|version| version <= 0)
        {
            return Err(format!(
                "La version de la base IndexedDB « {db_name} » est absente ou invalide."
            ));
        }
        let stores = database
            .get("stores")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("La base IndexedDB « {db_name} » n'a pas de liste stores."))?;
        let mut seen_store_names = HashSet::new();
        for store in stores {
            let store_name = store
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if store_name.is_empty() || store.get("entries").and_then(Value::as_array).is_none() {
                return Err(format!("Un object store de « {db_name} » est incomplet."));
            }
            if !seen_store_names.insert(store_name.to_owned()) {
                return Err(format!(
                    "L'object store « {db_name}/{store_name} » apparaît plusieurs fois dans l'export."
                ));
            }
            let key_path = store.get("keyPath").ok_or_else(|| {
                format!("L'object store « {db_name}/{store_name} » n'a pas de keyPath.")
            })?;
            let valid_key_path = match key_path {
                Value::Null | Value::String(_) => true,
                Value::Array(parts) => parts.iter().all(Value::is_string),
                _ => false,
            };
            if !valid_key_path {
                return Err(format!(
                    "Le keyPath de l'object store « {db_name}/{store_name} » est invalide."
                ));
            }
            let auto_increment = store.get("autoIncrement").and_then(Value::as_bool)
                .ok_or_else(|| format!("La propriété autoIncrement de « {db_name}/{store_name} » est absente ou invalide."))?;
            if auto_increment && key_path.is_array() {
                return Err(format!(
                    "L'object store « {db_name}/{store_name} » ne peut pas combiner un keyPath composé et autoIncrement."
                ));
            }
            indexed_store_count += 1;
            indexed_record_count += store
                .get("entries")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or_default();
        }
    }
    let embedded_binary_bytes = count_embedded_binary(&payload);
    let projects = browser_projects(&payload);
    Ok(BrowserSnapshot {
        source,
        fingerprint: sha256(&bytes),
        local_storage,
        indexed_databases,
        projects,
        indexed_store_count,
        indexed_record_count,
        embedded_binary_bytes,
    })
}

fn persist_browser_indexed_schema(
    transaction: &rusqlite::Transaction<'_>,
    snapshot: &BrowserSnapshot,
    imported_at_ms: i64,
) -> Result<(usize, usize), String> {
    let mut databases_imported = 0;
    let mut stores_imported = 0;
    for database in &snapshot.indexed_databases {
        let database_name = database
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let version = database
            .get("version")
            .and_then(Value::as_i64)
            .ok_or_else(|| {
                format!("La version de la base IndexedDB « {database_name} » est invalide.")
            })?;
        let inserted = transaction.execute(
            "INSERT OR IGNORE INTO browser_storage_databases(source_fingerprint,database_name,version,imported_at_ms) VALUES(?1,?2,?3,?4)",
            params![snapshot.fingerprint, database_name, version, imported_at_ms],
        ).map_err(|error| format!("Impossible de conserver les métadonnées de la base IndexedDB « {database_name} » : {error}"))?;
        databases_imported += inserted;
        let stores = database
            .get("stores")
            .and_then(Value::as_array)
            .ok_or_else(|| {
                format!("La base IndexedDB « {database_name} » n'a plus de liste stores.")
            })?;
        for store in stores {
            let store_name = store
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let key_path = store.get("keyPath").ok_or_else(|| {
                format!("L'object store « {database_name}/{store_name} » n'a pas de keyPath.")
            })?;
            let key_path_json = serde_json::to_string(key_path)
                .map_err(|error| format!("Impossible de conserver le keyPath de « {database_name}/{store_name} » : {error}"))?;
            let auto_increment = store
                .get("autoIncrement")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    format!("L'autoIncrement de « {database_name}/{store_name} » est invalide.")
                })?;
            let inserted = transaction.execute(
                "INSERT OR IGNORE INTO browser_storage_stores(source_fingerprint,database_name,store_name,key_path_json,auto_increment,imported_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",
                params![snapshot.fingerprint, database_name, store_name, key_path_json, if auto_increment { 1_i64 } else { 0_i64 }, imported_at_ms],
            ).map_err(|error| format!("Impossible de conserver les métadonnées de l'object store « {database_name}/{store_name} » : {error}"))?;
            stores_imported += inserted;
        }
    }
    Ok((databases_imported, stores_imported))
}

fn base64_decode(value: &str) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(value.len() * 3 / 4);
    let mut block = [0u8; 4];
    let mut length = 0;
    for byte in value.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        let code = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64,
            _ => return Err("Une valeur binaire base64 contient un caractère invalide.".to_owned()),
        };
        block[length] = code;
        length += 1;
        if length == 4 {
            if block[0] >= 64 || block[1] >= 64 {
                return Err("Une séquence binaire base64 est invalide.".to_owned());
            }
            output.push((block[0] << 2) | (block[1] >> 4));
            if block[2] < 64 {
                output.push((block[1] << 4) | (block[2] >> 2));
            }
            if block[3] < 64 && block[2] < 64 {
                output.push((block[2] << 6) | block[3]);
            }
            length = 0;
        }
    }
    if length != 0 {
        return Err("La longueur d'une séquence binaire base64 est invalide.".to_owned());
    }
    Ok(output)
}

fn persist_binary(
    value: &mut Value,
    root: &Path,
    source_fingerprint: &str,
    files: &mut HashMap<String, BrowserBinaryFile>,
    cleanup: &mut BrowserBinaryCleanup,
) -> Result<(), String> {
    match value {
        Value::Array(items) => {
            for item in items {
                persist_binary(item, root, source_fingerprint, files, cleanup)?;
            }
        }
        Value::Object(object) => {
            if let Some(encoded) = object
                .get("base64")
                .and_then(Value::as_str)
                .map(str::to_owned)
            {
                let bytes = base64_decode(&encoded)?;
                if let Some(expected) = object.get("size").and_then(Value::as_u64) {
                    if expected != bytes.len() as u64 {
                        return Err(
                            "La taille d'un média intégré ne correspond pas à sa charge base64."
                                .to_owned(),
                        );
                    }
                }
                let digest = sha256(&bytes);
                let directory = root
                    .join("resources")
                    .join("browser-import")
                    .join(&source_fingerprint[..16]);
                fs::create_dir_all(&directory).map_err(|error| {
                    format!("Impossible de créer le dossier des médias importés : {error}")
                })?;
                let file_name = format!("{digest}.bin");
                let full_path = directory.join(&file_name);
                let storage_ref = format!(
                    "resources/browser-import/{}/{file_name}",
                    &source_fingerprint[..16]
                );
                match OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&full_path)
                {
                    Ok(mut output) => {
                        // The immediate SQLite transaction is already held, so another
                        // import for this profile cannot register this file before the
                        // current transaction either commits or rolls back.
                        cleanup.track_created_file(full_path.clone());
                        output
                            .write_all(&bytes)
                            .and_then(|_| output.sync_all())
                            .map_err(|error| {
                                format!("Impossible d'enregistrer un média importé : {error}")
                            })?;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                        // A previous import or another source may already own this
                        // content-addressed blob. Verify it, but never track it for cleanup.
                        let existing = fs::read(&full_path).map_err(|error| {
                            format!("Impossible de vérifier un fichier déjà importé : {error}")
                        })?;
                        if sha256(&existing) != digest {
                            return Err("L'empreinte d'un fichier binaire existant ne correspond pas à son chemin.".to_owned());
                        }
                    }
                    Err(error) => {
                        return Err(format!(
                            "Impossible d'enregistrer un média importé : {error}"
                        ));
                    }
                }
                let mime_type = object
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/octet-stream")
                    .to_owned();
                object.remove("base64");
                object.insert("storage_ref".to_owned(), Value::String(storage_ref.clone()));
                object.insert("sha256".to_owned(), Value::String(digest.clone()));
                files.entry(digest.clone()).or_insert(BrowserBinaryFile {
                    sha256: digest,
                    mime_type,
                    size_bytes: bytes.len() as u64,
                    storage_ref,
                });
            }
            for nested in object.values_mut() {
                persist_binary(nested, root, source_fingerprint, files, cleanup)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn read_snapshot(path: &Path) -> Result<D1Snapshot, String> {
    let source_path = path.canonicalize().map_err(|error| {
        format!(
            "Impossible de résoudre la base D1 {} : {error}",
            path.display()
        )
    })?;
    if !source_path.is_file() {
        return Err(format!(
            "La source D1 n'est pas un fichier : {}.",
            source_path.display()
        ));
    }
    let connection = Connection::open_with_flags(
        &source_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| format!("Impossible d'ouvrir la base D1 en lecture seule : {error}"))?;
    // Keep project rows and their historical checkpoints on one SQLite read
    // snapshot so a concurrent D1 update cannot produce a mixed fingerprint.
    let transaction = connection
        .unchecked_transaction()
        .map_err(|error| format!("Impossible d'ouvrir l'instantané de lecture D1 : {error}"))?;
    let table_exists: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='content_production_projects')",
        [],
        |row| row.get(0),
    ).map_err(|error| format!("Impossible de vérifier le schéma D1 : {error}"))?;
    if !table_exists {
        return Err("La source ne contient pas la table content_production_projects.".to_owned());
    }

    let mut statement = transaction.prepare(
        "SELECT owner_user_id, project_id, title, project_json FROM content_production_projects ORDER BY project_id",
    ).map_err(|error| format!("Impossible de préparer la lecture des projets D1 : {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| format!("Impossible de lire les projets D1 : {error}"))?;
    let mut owners = HashSet::new();
    let mut projects = Vec::new();
    for row in rows {
        let (owner, project_id, column_title, project_json) =
            row.map_err(|error| format!("Une ligne projet D1 est illisible : {error}"))?;
        owners.insert(owner);
        if project_id.trim().is_empty() {
            return Err(
                "Un projet D1 ne possède pas de project_id; l'import est arrêté sans écriture."
                    .to_owned(),
            );
        }
        let content: Value = serde_json::from_str(&project_json).map_err(|error| {
            format!("Le projet D1 {project_id} contient un JSON invalide : {error}")
        })?;
        let content_id = content
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let content_title = content
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if content_id != project_id || content_title != column_title {
            return Err(format!(
                "L'identité du projet D1 {project_id} diffère entre ses colonnes et son JSON; l'import est arrêté."
            ));
        }
        let archived_at_ms = match content.get("archivedAt") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) if value.trim().is_empty() => None,
            Some(Value::String(value)) => Some(parse_iso_timestamp_ms(value).ok_or_else(|| {
                format!(
                    "Le projet D1 {project_id} contient une date d’archivage invalide; l’import est arrêté."
                )
            })?),
            Some(_) => {
                return Err(format!(
                    "Le projet D1 {project_id} contient un champ archivedAt invalide; l’import est arrêté."
                ));
            }
        };

        let links = content
            .get("capcutDrafts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let (draft_id, capcut_title, link_issue) = match links.as_slice() {
            [] => (None, None, None),
            [link] => {
                let draft = link
                    .get("draftId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
                let capcut_title = link
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                if draft.is_empty() {
                    (
                        None,
                        Some(capcut_title),
                        Some("draftId manquant".to_owned()),
                    )
                } else if capcut_title != column_title {
                    (
                        Some(draft),
                        Some(capcut_title),
                        Some("titre CapCut différent du titre Studio exact".to_owned()),
                    )
                } else {
                    (Some(draft), Some(capcut_title), None)
                }
            }
            _ => (
                None,
                None,
                Some("plusieurs liaisons CapCut déclarées pour un projet".to_owned()),
            ),
        };
        projects.push(D1Project {
            project_id,
            title: column_title,
            archived_at_ms,
            fingerprint: sha256(project_json.as_bytes()),
            project_json,
            draft_id,
            capcut_title,
            link_issue,
            history: Vec::new(),
        });
    }
    drop(statement);
    if owners.len() > 1 {
        return Err(format!(
            "La base D1 contient {} propriétaires. Importer plusieurs espaces utilisateur ensemble est refusé.",
            owners.len()
        ));
    }
    if projects.is_empty() {
        return Err("La source D1 ne contient aucun projet de production à importer.".to_owned());
    }
    let owner_user_id = owners
        .iter()
        .next()
        .expect("un projet D1 possède un propriétaire");
    let history_table_exists: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='production_document_history')",
        [],
        |row| row.get(0),
    ).map_err(|error| format!("Impossible de vérifier l'historique D1 : {error}"))?;
    if history_table_exists {
        let mut history_statement = transaction.prepare(
            "SELECT revision, document_json, created_at FROM production_document_history WHERE owner_user_id=?1 AND kind='project' AND document_id=?2 ORDER BY revision ASC",
        ).map_err(|error| format!("Impossible de préparer la lecture de l'historique D1 : {error}"))?;
        for project in &mut projects {
            let rows = history_statement
                .query_map(params![owner_user_id, project.project_id], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })
                .map_err(|error| {
                    format!(
                        "Impossible de lire l'historique D1 du projet {} : {error}",
                        project.project_id
                    )
                })?;
            for row in rows {
                let (source_revision, document_json, created_at) = row.map_err(|error| {
                    format!(
                        "Une version historique du projet D1 {} est illisible : {error}",
                        project.project_id
                    )
                })?;
                let content: Value = serde_json::from_str(&document_json)
                    .map_err(|error| format!("Une version historique du projet D1 {} contient un JSON invalide : {error}", project.project_id))?;
                let content_id = content
                    .get("projectId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let title = content
                    .get("title")
                    .and_then(Value::as_str)
                    .filter(|title| !title.trim().is_empty())
                    .ok_or_else(|| {
                        format!(
                            "Une version historique du projet D1 {} ne possède pas de titre.",
                            project.project_id
                        )
                    })?;
                if content_id != project.project_id {
                    return Err(format!(
                        "L'identité de la version historique D1 {} diffère de son document_id; l'import est arrêté.",
                        project.project_id
                    ));
                }
                let created_at_ms = parse_iso_timestamp_ms(&created_at)
                    .ok_or_else(|| format!("La date de la version historique D1 {} est invalide; l'import est arrêté sans écriture.", project.project_id))?;
                let row_fingerprint = serde_json::to_vec(&serde_json::json!({
                    "owner_user_id": owner_user_id,
                    "kind": "project",
                    "document_id": project.project_id,
                    "revision": source_revision,
                    "document_json": document_json,
                    "created_at": created_at,
                }))
                .map_err(|error| {
                    format!("Impossible d'empreindre une version historique D1 : {error}")
                })?;
                project.history.push(D1HistoryRevision {
                    source_revision,
                    title: title.to_owned(),
                    document_json,
                    created_at,
                    fingerprint: sha256(&row_fingerprint),
                    created_at_ms,
                });
            }
        }
    }
    let fingerprint_rows = projects
        .iter()
        .map(|project| {
            serde_json::json!({
                "owner_user_id": owner_user_id,
                "project_id": project.project_id,
                "title": project.title,
                "project_json": project.project_json,
                "history": project.history.iter().map(|history| serde_json::json!({
                    "owner_user_id": owner_user_id,
                    "kind": "project",
                    "document_id": project.project_id,
                    "revision": history.source_revision,
                    "document_json": history.document_json,
                    "created_at": history.created_at,
                })).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>();
    let fingerprint_source = serde_json::to_vec(
        &serde_json::json!({ "schema_version": 1, "projects": fingerprint_rows }),
    )
    .map_err(|error| format!("Impossible de calculer l'empreinte de la source D1 : {error}"))?;
    transaction
        .commit()
        .map_err(|error| format!("Impossible de terminer l'instantané de lecture D1 : {error}"))?;
    Ok(D1Snapshot {
        source: source_path,
        fingerprint: sha256(&fingerprint_source),
        projects,
    })
}

fn preview_d1_link(
    connection: &Connection,
    project: &D1Project,
    duplicate_drafts: &HashSet<String>,
) -> Result<(String, D1LinkDisposition), String> {
    let existing_project_link: Option<(String, String, String)> = connection
        .query_row(
            "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id=?1",
            [&project.project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| {
            format!(
                "Impossible de vérifier la liaison CapCut du projet {} : {error}",
                project.project_id
            )
        })?;

    if let Some(issue) = &project.link_issue {
        return Ok((format!("bloquée : {issue}"), D1LinkDisposition::Blocked));
    }

    let Some(draft_id) = project.draft_id.as_deref() else {
        if let Some((_, studio_title, capcut_title)) = existing_project_link {
            if studio_title != project.title || capcut_title != project.title {
                return Ok((
                    "bloquée : le titre D1 invaliderait la liaison CapCut locale existante"
                        .to_owned(),
                    D1LinkDisposition::Blocked,
                ));
            }
            return Ok((
                "aucune liaison D1 déclarée; liaison locale conservée".to_owned(),
                D1LinkDisposition::None,
            ));
        }
        return Ok((
            "aucune liaison déclarée".to_owned(),
            D1LinkDisposition::None,
        ));
    };

    if duplicate_drafts.contains(draft_id) {
        return Ok((
            "bloquée : draftId partagé dans la source".to_owned(),
            D1LinkDisposition::Blocked,
        ));
    }

    if let Some((linked_draft, studio_title, capcut_title)) = existing_project_link {
        if linked_draft != draft_id {
            return Ok((
                "bloquée : le projet est déjà lié à un autre draftId CapCut".to_owned(),
                D1LinkDisposition::Blocked,
            ));
        }
        if studio_title != project.title || capcut_title != project.title {
            return Ok((
                "bloquée : les titres de la liaison locale diffèrent du titre D1".to_owned(),
                D1LinkDisposition::Blocked,
            ));
        }
        return Ok((
            "déjà liée au même brouillon avec le titre exact".to_owned(),
            D1LinkDisposition::Safe,
        ));
    }

    let draft_owner: Option<String> = connection
        .query_row(
            "SELECT project_id FROM capcut_links WHERE draft_id=?1",
            [draft_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier l'unicité du brouillon CapCut {draft_id} : {error}")
        })?;
    if let Some(owner) = draft_owner {
        return Ok((
            format!("bloquée : draftId déjà lié au projet {owner}"),
            D1LinkDisposition::Blocked,
        ));
    }

    Ok((
        "titre exact et unicité validés".to_owned(),
        D1LinkDisposition::Safe,
    ))
}

fn preview_d1_import_snapshot(
    connection: &Connection,
    snapshot: &D1Snapshot,
) -> Result<D1ImportPreview, String> {
    let mut d1_drafts: HashMap<&str, &str> = HashMap::new();
    let mut duplicate_drafts = HashSet::new();
    for project in &snapshot.projects {
        if let Some(draft_id) = project.draft_id.as_deref() {
            if d1_drafts
                .insert(draft_id, project.project_id.as_str())
                .is_some()
            {
                duplicate_drafts.insert(draft_id.to_owned());
            }
        }
    }

    let mut preview_projects = Vec::with_capacity(snapshot.projects.len());
    let mut new_projects = 0;
    let mut unchanged_projects = 0;
    let mut new_d1_revisions = 0;
    let mut local_conflicts = 0;
    let mut safe_links = 0;
    let mut blocked_links = 0;
    let mut active_projects = 0;
    let mut archived_projects = 0;
    for project in &snapshot.projects {
        if project.archived_at_ms.is_some() {
            archived_projects += 1;
        } else {
            active_projects += 1;
        }
        let current: Option<(i64, String, String)> = connection
            .query_row(
                "SELECT current_revision, title, source FROM projects WHERE project_id=?1",
                [&project.project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| {
                format!(
                    "Impossible de comparer le projet local {} : {error}",
                    project.project_id
                )
            })?;
        let (import_action, issue) = match current {
            None => {
                new_projects += 1;
                ("nouveau", None)
            }
            Some((revision, local_title, source)) => {
                let local_fingerprint: Option<String> = connection
                    .query_row(
                        "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                        params![project.project_id, revision],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        format!(
                            "Impossible de comparer la révision locale {} : {error}",
                            project.project_id
                        )
                    })?
                    .flatten();
                if local_fingerprint.as_deref() == Some(project.fingerprint.as_str()) {
                    unchanged_projects += 1;
                    ("identique", None)
                } else {
                    new_d1_revisions += 1;
                    if source == "d1" && local_title == project.title {
                        ("nouvelle révision D1", None)
                    } else {
                        local_conflicts += 1;
                        (
                            "conflit conservé comme révision",
                            Some(
                                "une version locale divergente sera conservée pour comparaison"
                                    .to_owned(),
                            ),
                        )
                    }
                }
            }
        };

        let (link_status, link_disposition) =
            preview_d1_link(connection, project, &duplicate_drafts)?;
        match link_disposition {
            D1LinkDisposition::None => {}
            D1LinkDisposition::Safe => safe_links += 1,
            D1LinkDisposition::Blocked => blocked_links += 1,
        }
        preview_projects.push(D1ProjectPreview {
            project_id: project.project_id.clone(),
            title: project.title.clone(),
            archived: project.archived_at_ms.is_some(),
            draft_id: project.draft_id.clone(),
            link_status,
            import_action: import_action.to_owned(),
            issue,
        });
    }
    Ok(D1ImportPreview {
        schema_version: 1,
        source: snapshot.source.display().to_string(),
        source_fingerprint: snapshot.fingerprint.clone(),
        project_count: snapshot.projects.len(),
        active_projects,
        archived_projects,
        history_revisions_found: snapshot
            .projects
            .iter()
            .map(|project| project.history.len())
            .sum(),
        new_projects,
        unchanged_projects,
        new_d1_revisions,
        local_conflicts,
        safe_links,
        blocked_links,
        projects: preview_projects,
    })
}

impl Database {
    pub fn preview_d1_import(&self, path: &Path) -> Result<D1ImportPreview, String> {
        let snapshot = read_snapshot(path)?;
        preview_d1_import_snapshot(&self.connection, &snapshot)
    }

    pub fn apply_d1_import(
        &mut self,
        path: &Path,
        expected_fingerprint: &str,
    ) -> Result<D1ImportReport, String> {
        let snapshot = read_snapshot(path)?;
        if snapshot.fingerprint != expected_fingerprint {
            return Err("La base D1 a changé depuis l'aperçu. Actualise le rapport avant de confirmer l'import.".to_owned());
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de réserver l'import D1 : {error}"))?;
        let previous_report: Option<String> = transaction.query_row(
            "SELECT report_json FROM import_receipts WHERE source_kind='d1' AND source_fingerprint=?1",
            [&snapshot.fingerprint],
            |row| row.get(0),
        ).optional().map_err(|error| format!("Impossible de vérifier le reçu d'import précédent : {error}"))?;
        if previous_report.is_some() {
            let mut archive_states_updated = 0;
            for project in &snapshot.projects {
                let current: Option<(i64, Option<i64>, Option<String>, String)> = transaction
                    .query_row(
                        "SELECT p.current_revision,p.archived_at_ms,r.source_fingerprint,p.source
                         FROM projects p JOIN project_revisions r
                           ON r.project_id=p.project_id AND r.revision=p.current_revision
                         WHERE p.project_id=?1",
                        [&project.project_id],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                    )
                    .optional()
                    .map_err(|error| {
                        format!(
                            "Impossible de vérifier l’état archivé du projet {} : {error}",
                            project.project_id
                        )
                    })?;
                if let Some((_revision, current_archive, current_fingerprint, _source)) = current
                    && current_fingerprint.as_deref() == Some(project.fingerprint.as_str())
                    && current_archive != project.archived_at_ms
                {
                    transaction
                        .execute(
                            "UPDATE projects SET archived_at_ms=?2 WHERE project_id=?1",
                            params![project.project_id, project.archived_at_ms],
                        )
                        .map_err(|error| {
                            format!(
                                "Impossible de synchroniser l’archive du projet {} : {error}",
                                project.project_id
                            )
                        })?;
                    archive_states_updated += 1;
                }
            }
            transaction.commit().map_err(|error| {
                format!("Impossible de valider la reprise idempotente D1 : {error}")
            })?;
            return Ok(D1ImportReport {
                schema_version: 1,
                source_fingerprint: snapshot.fingerprint,
                projects_imported: 0,
                revisions_added: 0,
                history_revisions_added: 0,
                links_added: 0,
                conflicts_preserved: 0,
                blocked_links: 0,
                archive_states_updated,
                idempotent_replay: true,
            });
        }

        let preview = preview_d1_import_snapshot(&transaction, &snapshot)?;
        let mut report = D1ImportReport {
            schema_version: 1,
            source_fingerprint: snapshot.fingerprint.clone(),
            projects_imported: 0,
            revisions_added: 0,
            history_revisions_added: 0,
            links_added: 0,
            conflicts_preserved: preview.local_conflicts,
            blocked_links: preview.blocked_links,
            archive_states_updated: 0,
            idempotent_replay: false,
        };
        let now = current_time_ms();
        let mut seen_source_drafts = HashSet::new();
        let mut duplicate_source_drafts = HashSet::new();
        for project in &snapshot.projects {
            if let Some(draft_id) = project.draft_id.as_deref() {
                if !seen_source_drafts.insert(draft_id.to_owned()) {
                    duplicate_source_drafts.insert(draft_id.to_owned());
                }
            }
        }
        let mut used_drafts: HashSet<String> = HashSet::new();
        for project in &snapshot.projects {
            let current: Option<(i64, String, String, Option<i64>)> = transaction
                .query_row(
                    "SELECT current_revision, title, source, archived_at_ms FROM projects WHERE project_id=?1",
                    [&project.project_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()
                .map_err(|error| {
                    format!(
                        "Impossible de relire le projet local {} : {error}",
                        project.project_id
                    )
                })?;
            let revision = match current {
                None => {
                    transaction.execute(
                        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms,archived_at_ms) VALUES(?1,?2,1,'d1',?3,?3,?4)",
                        params![project.project_id, project.title, now, project.archived_at_ms],
                    ).map_err(|error| format!("Impossible d'importer le projet {} : {error}", project.project_id))?;
                    transaction.execute(
                        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'d1',?4,?5)",
                        params![project.project_id, project.title, project.project_json, project.fingerprint, now],
                    ).map_err(|error| format!("Impossible d'enregistrer la révision D1 {} : {error}", project.project_id))?;
                    report.projects_imported += 1;
                    1
                }
                Some((current_revision, current_title, current_source, current_archive)) => {
                    let current_fingerprint: Option<String> = transaction.query_row(
                        "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                        params![project.project_id, current_revision],
                        |row| row.get(0),
                    ).optional().map_err(|error| format!("Impossible de lire la révision du projet {} : {error}", project.project_id))?.flatten();
                    if current_fingerprint.as_deref() == Some(project.fingerprint.as_str()) {
                        if current_archive != project.archived_at_ms {
                            transaction
                                .execute(
                                    "UPDATE projects SET archived_at_ms=?2 WHERE project_id=?1",
                                    params![project.project_id, project.archived_at_ms],
                                )
                                .map_err(|error| {
                                    format!(
                                        "Impossible de synchroniser l’archive du projet {} : {error}",
                                        project.project_id
                                    )
                                })?;
                            report.archive_states_updated += 1;
                        }
                        current_revision
                    } else {
                        let next_revision: i64 = transaction.query_row(
                            "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1",
                            [&project.project_id],
                            |row| row.get(0),
                        ).map_err(|error| format!("Impossible de numéroter une révision D1 : {error}"))?;
                        transaction.execute(
                            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'d1',?5,?6)",
                            params![project.project_id, next_revision, project.title, project.project_json, project.fingerprint, now],
                        ).map_err(|error| format!("Impossible de conserver la version D1 de {} : {error}", project.project_id))?;
                        // D1 remains the current version whenever it changes. Local or
                        // browser versions stay beside it for comparison.
                        let _keep_conflicting_local_revision =
                            current_source != "d1" || current_title != project.title;
                        transaction.execute(
                            "UPDATE projects SET current_revision=?2,title=?3,source='d1',updated_at_ms=?4,archived_at_ms=?5 WHERE project_id=?1",
                            params![project.project_id, next_revision, project.title, now, project.archived_at_ms],
                        ).map_err(|error| format!("Impossible d'activer la nouvelle révision D1 de {} : {error}", project.project_id))?;
                        if current_archive != project.archived_at_ms {
                            report.archive_states_updated += 1;
                        }
                        report.revisions_added += 1;
                        next_revision
                    }
                }
            };
            let _ = revision;

            for history in &project.history {
                let already_imported: bool = transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM project_revisions WHERE project_id=?1 AND source='d1-history' AND source_fingerprint=?2)",
                    params![project.project_id, history.fingerprint],
                    |row| row.get(0),
                ).map_err(|error| format!("Impossible de vérifier la version historique D1 {} : {error}", project.project_id))?;
                if already_imported {
                    continue;
                }
                let next_revision: i64 = transaction.query_row(
                    "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1",
                    [&project.project_id],
                    |row| row.get(0),
                ).map_err(|error| format!("Impossible de numéroter une version historique D1 {} : {error}", project.project_id))?;
                transaction.execute(
                    "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'d1-history',?5,?6)",
                    params![project.project_id, next_revision, history.title, history.document_json, history.fingerprint, history.created_at_ms],
                ).map_err(|error| format!("Impossible de conserver la version historique D1 {} : {error}", project.project_id))?;
                report.revisions_added += 1;
                report.history_revisions_added += 1;
            }

            if project.link_issue.is_some() {
                continue;
            }
            let (Some(draft_id), Some(capcut_title)) =
                (project.draft_id.as_deref(), project.capcut_title.as_deref())
            else {
                continue;
            };
            if capcut_title != project.title
                || duplicate_source_drafts.contains(draft_id)
                || !used_drafts.insert(draft_id.to_owned())
            {
                continue;
            }
            let project_link: Option<String> = transaction
                .query_row(
                    "SELECT draft_id FROM capcut_links WHERE project_id=?1",
                    [&project.project_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier la liaison actuelle du projet : {error}")
                })?;
            let draft_owner: Option<String> = transaction
                .query_row(
                    "SELECT project_id FROM capcut_links WHERE draft_id=?1",
                    [draft_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier l'unicité du brouillon : {error}")
                })?;
            if project_link.as_deref() == Some(draft_id) {
                continue;
            }
            if project_link.is_some() || draft_owner.is_some() {
                continue;
            }
            transaction.execute(
                "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
                params![project.project_id, draft_id, project.title, now],
            ).map_err(|error| format!("Impossible d'enregistrer la liaison CapCut exacte de {} : {error}", project.project_id))?;
            report.links_added += 1;
        }

        let report_json = serde_json::to_string_pretty(&report)
            .map_err(|error| format!("Impossible de sérialiser le rapport d'import : {error}"))?;
        transaction.execute(
            "INSERT INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'d1',?2,?3,?4,?5)",
            params![format!("d1-{}", snapshot.fingerprint), snapshot.fingerprint, snapshot.source.display().to_string(), report_json, now],
        ).map_err(|error| format!("Impossible d'enregistrer le reçu d'import D1 : {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider l'import D1 : {error}"))?;
        Ok(report)
    }

    pub fn preview_browser_import(&self, path: &Path) -> Result<BrowserImportPreview, String> {
        let snapshot = read_browser_snapshot(path)?;
        let mut new_projects = 0;
        let mut local_conflicts = 0;
        let mut safe_links = 0;
        let mut blocked_links = 0;
        let mut seen_drafts = HashSet::new();
        for project in &snapshot.projects {
            let project_id = project
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let title = project
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let current: Option<(i64, String)> = self
                .connection
                .query_row(
                    "SELECT current_revision,source FROM projects WHERE project_id=?1",
                    [project_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de comparer le projet navigateur {project_id} : {error}")
                })?;
            match current {
                None => new_projects += 1,
                Some((revision, _source)) => {
                    let content_json: Option<String> = self.connection.query_row(
                        "SELECT content_json FROM project_revisions WHERE project_id=?1 AND revision=?2",
                        params![project_id, revision],
                        |row| row.get(0),
                    ).optional().map_err(|error| format!("Impossible de lire la version locale {project_id} : {error}"))?;
                    if content_json.as_deref().is_some_and(|current| {
                        current != serde_json::to_string(project).unwrap_or_default()
                    }) {
                        local_conflicts += 1;
                    }
                }
            }
            let links = project
                .get("capcutDrafts")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            match links.as_slice() {
                [] => {}
                [link] => {
                    let draft_id = link
                        .get("draftId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim();
                    let capcut_title = link
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if draft_id.is_empty()
                        || capcut_title != title
                        || !seen_drafts.insert(draft_id.to_owned())
                    {
                        blocked_links += 1;
                    } else {
                        let owner: Option<String> = self.connection.query_row(
                            "SELECT project_id FROM capcut_links WHERE draft_id=?1", [draft_id], |row| row.get(0),
                        ).optional().map_err(|error| format!("Impossible de vérifier le brouillon CapCut {draft_id} : {error}"))?;
                        let project_draft: Option<String> = self.connection.query_row(
                            "SELECT draft_id FROM capcut_links WHERE project_id=?1", [project_id], |row| row.get(0),
                        ).optional().map_err(|error| format!("Impossible de vérifier la liaison du projet {project_id} : {error}"))?;
                        if owner.as_deref().is_some_and(|linked| linked != project_id)
                            || project_draft
                                .as_deref()
                                .is_some_and(|linked| linked != draft_id)
                        {
                            blocked_links += 1;
                        } else {
                            safe_links += 1;
                        }
                    }
                }
                _ => blocked_links += 1,
            }
        }
        Ok(BrowserImportPreview {
            schema_version: 1,
            source: snapshot.source.display().to_string(),
            source_fingerprint: snapshot.fingerprint,
            local_storage_key_count: snapshot.local_storage.len(),
            indexed_database_count: snapshot.indexed_databases.len(),
            indexed_store_count: snapshot.indexed_store_count,
            indexed_record_count: snapshot.indexed_record_count,
            tool_runs_found: browser_tool_runs(&snapshot.local_storage)?.len(),
            embedded_binary_bytes: snapshot.embedded_binary_bytes,
            project_versions_found: snapshot.projects.len(),
            new_projects,
            local_conflicts,
            safe_links,
            blocked_links,
        })
    }

    pub fn apply_browser_import(
        &mut self,
        path: &Path,
        expected_fingerprint: &str,
    ) -> Result<BrowserImportReport, String> {
        let snapshot = read_browser_snapshot(path)?;
        if snapshot.fingerprint != expected_fingerprint {
            return Err(
                "L'export navigateur a changé depuis l'aperçu. Recommence la prévisualisation."
                    .to_owned(),
            );
        }
        let existing_receipt: Option<String> = self.connection.query_row(
            "SELECT report_json FROM import_receipts WHERE source_kind='browser' AND source_fingerprint=?1",
            [&snapshot.fingerprint],
            |row| row.get(0),
        ).optional().map_err(|error| format!("Impossible de lire le reçu d'export navigateur : {error}"))?;
        if let Some(mut stored_report_json) = existing_receipt {
            let mut stored_report: Value =
                serde_json::from_str(&stored_report_json).map_err(|error| {
                    format!("Le reçu existant de l'export navigateur est illisible : {error}")
                })?;
            let stored_report_object = stored_report.as_object_mut().ok_or_else(|| {
                "Le reçu existant de l'export navigateur n'est pas un objet JSON.".to_owned()
            })?;
            let transaction = self
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| {
                    format!(
                        "Impossible de réserver le rattrapage des métadonnées IndexedDB : {error}"
                    )
                })?;
            let (indexed_databases_imported, indexed_stores_imported) =
                persist_browser_indexed_schema(&transaction, &snapshot, current_time_ms())?;
            let databases_recorded = stored_report_object
                .get("indexed_databases_imported")
                .and_then(Value::as_u64)
                .unwrap_or_default()
                .saturating_add(indexed_databases_imported as u64);
            let stores_recorded = stored_report_object
                .get("indexed_stores_imported")
                .and_then(Value::as_u64)
                .unwrap_or_default()
                .saturating_add(indexed_stores_imported as u64);
            stored_report_object.insert(
                "indexed_databases_imported".to_owned(),
                serde_json::json!(databases_recorded),
            );
            stored_report_object.insert(
                "indexed_stores_imported".to_owned(),
                serde_json::json!(stores_recorded),
            );
            stored_report_json = serde_json::to_string_pretty(&stored_report).map_err(|error| {
                format!("Impossible de mettre à jour le reçu navigateur : {error}")
            })?;
            let receipt_updated = transaction.execute(
                "UPDATE import_receipts SET report_json=?1 WHERE source_kind='browser' AND source_fingerprint=?2",
                params![stored_report_json, snapshot.fingerprint],
            ).map_err(|error| format!("Impossible de mettre à jour le reçu des métadonnées IndexedDB : {error}"))?;
            if receipt_updated != 1 {
                return Err(
                    "Le reçu browser a disparu avant le rattrapage des métadonnées IndexedDB."
                        .to_owned(),
                );
            }
            transaction.commit().map_err(|error| {
                format!("Impossible de valider le rattrapage des métadonnées IndexedDB : {error}")
            })?;
            return Ok(BrowserImportReport {
                schema_version: 1,
                source_fingerprint: snapshot.fingerprint,
                storage_entries_imported: 0,
                indexed_databases_imported,
                indexed_stores_imported,
                tool_runs_imported: 0,
                tool_runs_replayed: 0,
                tool_run_conflicts_preserved: 0,
                blocked_tool_runs: 0,
                projects_imported: 0,
                project_revisions_added: 0,
                conflicts_preserved: 0,
                links_added: 0,
                blocked_links: 0,
                binary_files_imported: 0,
                binary_bytes_imported: 0,
                idempotent_replay: indexed_databases_imported == 0 && indexed_stores_imported == 0,
            });
        }
        let preview = self.preview_browser_import(path)?;
        let now = current_time_ms();
        let database_path: String = self
            .connection
            .query_row("PRAGMA database_list", [], |row| row.get(2))
            .map_err(|error| format!("Impossible de déterminer le dossier Desktop : {error}"))?;
        let desktop_root = PathBuf::from(database_path)
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "Le fichier SQLite Desktop n'a pas de dossier parent.".to_owned())?;
        let mut binary_cleanup = BrowserBinaryCleanup::default();
        let apply_result = (|| -> Result<BrowserImportReport, String> {
            // Serialize file materialization with the SQLite writes. Otherwise another
            // import could adopt a blob while this run is still able to roll it back.
            let transaction = self
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| format!("Impossible de réserver l'import navigateur : {error}"))?;
            let mut report = BrowserImportReport {
                schema_version: 1,
                source_fingerprint: snapshot.fingerprint.clone(),
                storage_entries_imported: 0,
                indexed_databases_imported: 0,
                indexed_stores_imported: 0,
                tool_runs_imported: 0,
                tool_runs_replayed: 0,
                tool_run_conflicts_preserved: 0,
                blocked_tool_runs: 0,
                projects_imported: 0,
                project_revisions_added: 0,
                conflicts_preserved: preview.local_conflicts,
                links_added: 0,
                blocked_links: preview.blocked_links,
                binary_files_imported: 0,
                binary_bytes_imported: 0,
                idempotent_replay: false,
            };
            let mut binary_files = HashMap::new();
            let mut entries: Vec<(String, String, String, String, Value, Value)> = Vec::new();
            for (key, raw) in &snapshot.local_storage {
                entries.push((
                    "localStorage".to_owned(),
                    String::new(),
                    String::new(),
                    key.clone(),
                    Value::String(key.clone()),
                    Value::String(raw.clone()),
                ));
            }
            for database in &snapshot.indexed_databases {
                let database_name = database
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let stores = database
                    .get("stores")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        "Une base IndexedDB ne contient plus sa liste de stores.".to_owned()
                    })?;
                for store in stores {
                    let store_name = store
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let records =
                        store
                            .get("entries")
                            .and_then(Value::as_array)
                            .ok_or_else(|| {
                                "Un store IndexedDB ne contient plus ses enregistrements."
                                    .to_owned()
                            })?;
                    for record in records {
                        let key = record.get("key").cloned().ok_or_else(|| {
                            format!("Une entrée {database_name}/{store_name} n'a pas de clé.")
                        })?;
                        let original = record.get("value").cloned().ok_or_else(|| {
                            format!("Une entrée {database_name}/{store_name} n'a pas de valeur.")
                        })?;
                        let mut stored_value = original.clone();
                        persist_binary(
                            &mut stored_value,
                            &desktop_root,
                            &snapshot.fingerprint,
                            &mut binary_files,
                            &mut binary_cleanup,
                        )?;
                        entries.push((
                            "indexedDB".to_owned(),
                            database_name.clone(),
                            store_name.clone(),
                            String::new(),
                            key,
                            stored_value,
                        ));
                    }
                }
            }
            report.binary_files_imported = binary_files.len();
            report.binary_bytes_imported = binary_files.values().map(|file| file.size_bytes).sum();
            let (indexed_databases_imported, indexed_stores_imported) =
                persist_browser_indexed_schema(&transaction, &snapshot, now)?;
            report.indexed_databases_imported = indexed_databases_imported;
            report.indexed_stores_imported = indexed_stores_imported;
            for (storage_kind, database_name, store_name, local_key, key, value) in entries {
                let key_json = if storage_kind == "localStorage" {
                    serde_json::to_string(&Value::String(local_key)).unwrap_or_default()
                } else {
                    serde_json::to_string(&key)
                        .map_err(|error| format!("Clé IndexedDB invalide : {error}"))?
                };
                let key_fingerprint = sha256(key_json.as_bytes());
                let value_json = serde_json::to_string(&value).map_err(|error| {
                    format!("Valeur de stockage impossible à sérialiser : {error}")
                })?;
                let entry_id = sha256(
                    format!(
                        "{}|{}|{}|{}|{}",
                        snapshot.fingerprint,
                        storage_kind,
                        database_name,
                        store_name,
                        key_fingerprint
                    )
                    .as_bytes(),
                );
                let inserted = transaction.execute(
                "INSERT OR IGNORE INTO browser_storage_entries(entry_id,source_fingerprint,storage_kind,database_name,store_name,key_fingerprint,key_json,value_json,imported_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![entry_id, snapshot.fingerprint, storage_kind, database_name, store_name, key_fingerprint, key_json, value_json, now],
            ).map_err(|error| format!("Impossible de conserver une entrée du stockage navigateur : {error}"))?;
                report.storage_entries_imported += inserted;
            }
            for file in binary_files.values() {
                transaction.execute(
                "INSERT OR IGNORE INTO browser_import_files(source_fingerprint,sha256,mime_type,size_bytes,storage_ref,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",
                params![snapshot.fingerprint, file.sha256, file.mime_type, file.size_bytes as i64, file.storage_ref, now],
            ).map_err(|error| format!("Impossible d'enregistrer la référence d'un média importé : {error}"))?;
            }
            let mut seen_drafts = HashSet::new();
            for project in &snapshot.projects {
                let project_id = project
                    .get("projectId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let title = project
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let project_json = serde_json::to_string_pretty(project).map_err(|error| {
                    format!("Projet navigateur {project_id} impossible à conserver : {error}")
                })?;
                let fingerprint = sha256(project_json.as_bytes());
                let current: Option<(i64, String)> = transaction
                    .query_row(
                        "SELECT current_revision,source FROM projects WHERE project_id=?1",
                        [project_id],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .optional()
                    .map_err(|error| {
                        format!("Impossible de relire le projet Desktop {project_id} : {error}")
                    })?;
                match current {
                    None => {
                        transaction.execute(
                        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'browser',?3,?3)",
                        params![project_id, title, now],
                    ).map_err(|error| format!("Impossible d'importer le projet navigateur {project_id} : {error}"))?;
                        transaction.execute(
                        "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'browser',?4,?5)",
                        params![project_id, title, project_json, fingerprint, now],
                    ).map_err(|error| format!("Impossible de conserver la révision navigateur {project_id} : {error}"))?;
                        report.projects_imported += 1;
                    }
                    Some((current_revision, source)) => {
                        let current_fingerprint: Option<String> = transaction.query_row(
                        "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                        params![project_id, current_revision],
                        |row| row.get(0),
                    ).optional().map_err(|error| format!("Impossible de vérifier la révision de {project_id} : {error}"))?.flatten();
                        if current_fingerprint.as_deref() != Some(fingerprint.as_str()) {
                            let revision: i64 = transaction.query_row(
                            "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1", [project_id], |row| row.get(0),
                        ).map_err(|error| format!("Impossible d'attribuer une révision navigateur : {error}"))?;
                            transaction.execute(
                            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'browser',?5,?6)",
                            params![project_id, revision, title, project_json, fingerprint, now],
                        ).map_err(|error| format!("Impossible de garder la version navigateur divergente de {project_id} : {error}"))?;
                            if source == "browser" {
                                // A second browser snapshot remains a comparison version; the first active version stays selected.
                            }
                            report.project_revisions_added += 1;
                        }
                    }
                }
                let links = project
                    .get("capcutDrafts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if let [link] = links.as_slice() {
                    let draft_id = link
                        .get("draftId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim();
                    let capcut_title = link
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if draft_id.is_empty()
                        || capcut_title != title
                        || !seen_drafts.insert(draft_id.to_owned())
                    {
                        continue;
                    }
                    let project_link: Option<String> = transaction
                        .query_row(
                            "SELECT draft_id FROM capcut_links WHERE project_id=?1",
                            [project_id],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|error| {
                            format!(
                                "Impossible de vérifier la liaison du projet {project_id} : {error}"
                            )
                        })?;
                    let draft_owner: Option<String> = transaction
                        .query_row(
                            "SELECT project_id FROM capcut_links WHERE draft_id=?1",
                            [draft_id],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|error| {
                            format!(
                                "Impossible de vérifier l'unicité du brouillon {draft_id} : {error}"
                            )
                        })?;
                    if project_link.as_deref() == Some(draft_id) {
                        continue;
                    }
                    if project_link.is_some() || draft_owner.is_some() {
                        continue;
                    }
                    transaction.execute(
                    "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
                    params![project_id, draft_id, title, now],
                ).map_err(|error| format!("Impossible de lier exactement le projet navigateur {project_id} : {error}"))?;
                    report.links_added += 1;
                }
            }
            for run in browser_tool_runs(&snapshot.local_storage)? {
                match insert_browser_tool_run(&transaction, &run, &snapshot.fingerprint) {
                    Ok(BrowserToolRunImport::Imported) => report.tool_runs_imported += 1,
                    Ok(BrowserToolRunImport::Replayed) => report.tool_runs_replayed += 1,
                    Ok(BrowserToolRunImport::UpdatedWithPreviousVersion) => {
                        report.tool_runs_imported += 1;
                        report.tool_run_conflicts_preserved += 1;
                    }
                    Ok(BrowserToolRunImport::ConflictPreservedOlderVersion) => {
                        report.tool_runs_imported += 1;
                        report.tool_run_conflicts_preserved += 1;
                    }
                    Ok(BrowserToolRunImport::Blocked) => report.blocked_tool_runs += 1,
                    Err(error) => {
                        return Err(format!(
                            "Import de l’exécution navigateur impossible : {error}"
                        ));
                    }
                }
            }
            let report_json = serde_json::to_string_pretty(&report).map_err(|error| {
                format!("Impossible de sérialiser le reçu navigateur : {error}")
            })?;
            transaction.execute(
            "INSERT INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'browser',?2,?3,?4,?5)",
            params![format!("browser-{}", snapshot.fingerprint), snapshot.fingerprint, snapshot.source.display().to_string(), report_json, now],
        ).map_err(|error| format!("Impossible d'enregistrer le reçu de l'export navigateur : {error}"))?;
            transaction
                .commit()
                .map_err(|error| format!("Impossible de valider l'import navigateur : {error}"))?;
            Ok(report)
        })();
        match apply_result {
            Ok(report) => {
                binary_cleanup.commit();
                Ok(report)
            }
            Err(primary_error) => Err(binary_cleanup.preserve_primary_error(primary_error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
            let (draft, studio_title, capcut_title): (String, String, String) = database.connection.query_row(
                "SELECT draft_id,studio_title,capcut_title FROM capcut_links WHERE project_id=?1",
                [&project.project_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            ).unwrap();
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
