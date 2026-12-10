//! Lecture et import des archives de stockage navigateur (localStorage, IndexedDB, runs & blobs).

use super::{BrowserImportPreview, sha256};
#[cfg(test)]
use super::{BrowserImportReport, current_time_ms, parse_iso_timestamp_ms};
use crate::storage::Database;
#[cfg(test)]
use rusqlite::TransactionBehavior;
use rusqlite::{OptionalExtension, params};
use serde_json::Value;
#[cfg(test)]
use std::collections::HashMap;
use std::collections::{BTreeMap, HashSet};
use std::fs;
#[cfg(test)]
use std::fs::OpenOptions;
#[cfg(test)]
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_BROWSER_EXPORT_BYTES: u64 = 512 * 1024 * 1024;
const TOOLS_STATE_STORAGE_KEY: &str = "track-content:tools-state:v1";

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserToolRunImport {
    Imported,
    Replayed,
    UpdatedWithPreviousVersion,
    ConflictPreservedOlderVersion,
    Blocked,
}

#[cfg(test)]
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

#[cfg(test)]
#[derive(Clone)]
struct BrowserBinaryFile {
    sha256: String,
    mime_type: String,
    size_bytes: u64,
    storage_ref: String,
}

#[cfg(test)]
struct BrowserStorageEntry {
    storage_kind: String,
    database_name: String,
    store_name: String,
    local_key: String,
    key: Value,
    value: Value,
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct BrowserBinaryCleanup {
    created_files: Vec<PathBuf>,
    committed: bool,
}

#[cfg(test)]
impl BrowserBinaryCleanup {
    pub(super) fn track_created_file(&mut self, path: PathBuf) {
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
            if let Err(error) = remove_file(&path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                failures.push(format!("{}: {error}", path.display()));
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

    pub(super) fn preserve_primary_error_with<F>(
        &mut self,
        primary_error: String,
        remove_file: F,
    ) -> String
    where
        F: FnMut(&Path) -> std::io::Result<()>,
    {
        match self.rollback_with(remove_file) {
            Ok(()) => primary_error,
            Err(cleanup_error) => format!("{primary_error}; {cleanup_error}"),
        }
    }
}

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
fn browser_run_updated_at(run: &Value) -> Option<i64> {
    run.get("updatedAt")
        .and_then(Value::as_str)
        .and_then(parse_iso_timestamp_ms)
}

#[cfg(test)]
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

#[cfg(test)]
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
    let existing: Option<ExistingBrowserOperation> = transaction
        .query_row(
            "SELECT project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms
             FROM operations WHERE operation_id=?1",
            [operation_id],
            |row| {
                Ok(ExistingBrowserOperation {
                    project_id: row.get(0)?,
                    draft_id: row.get(1)?,
                    tool_id: row.get(2)?,
                    status: row.get(3)?,
                    settings_json: row.get(4)?,
                    inputs_json: row.get(5)?,
                    outputs_json: row.get(6)?,
                    error: row.get(7)?,
                    created_at_ms: row.get(8)?,
                    started_at_ms: row.get(9)?,
                    completed_at_ms: row.get(10)?,
                    duration_ms: row.get(11)?,
                })
            },
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier l’identifiant d’exécution {operation_id} : {error}")
        })?;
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
    }))
    .map_err(|error| format!("Entrées de l’exécution {operation_id} invalides : {error}"))?;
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
                params![
                    operation_id,
                    draft_id,
                    status,
                    settings_json,
                    inputs_json,
                    outputs_json,
                    error,
                    created_at_ms,
                    project_id,
                    tool_id
                ],
            )
        }
        .map_err(|error| {
            format!(
                "Impossible de conserver la nouvelle version de l’exécution navigateur {operation_id} : {error}"
            )
        })?;
        if changed != 1 {
            return Err(format!(
                "L’opération {operation_id} a changé pendant la conservation de sa nouvelle version."
            ));
        }
        Ok(import_outcome)
    } else {
        let inserted = transaction
            .execute(
                "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,NULL,NULL,NULL)",
                params![
                    operation_id,
                    project_id,
                    draft_id,
                    tool_id,
                    status,
                    settings_json,
                    inputs_json,
                    outputs_json,
                    error,
                    created_at_ms
                ],
            )
            .map_err(|error| {
                format!(
                    "Impossible d’enregistrer l’exécution navigateur {operation_id} : {error}"
                )
            })?;
        if inserted == 1 {
            Ok(BrowserToolRunImport::Imported)
        } else {
            Ok(BrowserToolRunImport::Blocked)
        }
    }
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
            let auto_increment = store
                .get("autoIncrement")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    format!(
                        "La propriété autoIncrement de « {db_name}/{store_name} » est absente ou invalide."
                    )
                })?;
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

#[cfg(test)]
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
        let inserted = transaction
            .execute(
                "INSERT OR IGNORE INTO browser_storage_databases(source_fingerprint,database_name,version,imported_at_ms) VALUES(?1,?2,?3,?4)",
                params![snapshot.fingerprint, database_name, version, imported_at_ms],
            )
            .map_err(|error| {
                format!(
                    "Impossible de conserver les métadonnées de la base IndexedDB « {database_name} » : {error}"
                )
            })?;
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
            let key_path_json = serde_json::to_string(key_path).map_err(|error| {
                format!(
                    "Impossible de conserver le keyPath de « {database_name}/{store_name} » : {error}"
                )
            })?;
            let auto_increment = store
                .get("autoIncrement")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    format!("L'autoIncrement de « {database_name}/{store_name} » est invalide.")
                })?;
            let inserted = transaction
                .execute(
                    "INSERT OR IGNORE INTO browser_storage_stores(source_fingerprint,database_name,store_name,key_path_json,auto_increment,imported_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",
                    params![
                        snapshot.fingerprint,
                        database_name,
                        store_name,
                        key_path_json,
                        if auto_increment { 1_i64 } else { 0_i64 },
                        imported_at_ms
                    ],
                )
                .map_err(|error| {
                    format!(
                        "Impossible de conserver les métadonnées de l'object store « {database_name}/{store_name} » : {error}"
                    )
                })?;
            stores_imported += inserted;
        }
    }
    Ok((databases_imported, stores_imported))
}

#[cfg(test)]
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

#[cfg(test)]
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
                if let Some(expected) = object.get("size").and_then(Value::as_u64)
                    && expected != bytes.len() as u64
                {
                    return Err(
                        "La taille d'un média intégré ne correspond pas à sa charge base64."
                            .to_owned(),
                    );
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

impl Database {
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
                    let content_json: Option<String> = self
                        .connection
                        .query_row(
                            "SELECT content_json FROM project_revisions WHERE project_id=?1 AND revision=?2",
                            params![project_id, revision],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|error| {
                            format!("Impossible de lire la version locale {project_id} : {error}")
                        })?;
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
                        let owner: Option<String> = self
                            .connection
                            .query_row(
                                "SELECT project_id FROM capcut_links WHERE draft_id=?1",
                                [draft_id],
                                |row| row.get(0),
                            )
                            .optional()
                            .map_err(|error| {
                                format!(
                                    "Impossible de vérifier le brouillon CapCut {draft_id} : {error}"
                                )
                            })?;
                        let project_draft: Option<String> = self
                            .connection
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

    #[cfg(test)]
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
        let existing_receipt: Option<String> = self
            .connection
            .query_row(
                "SELECT report_json FROM import_receipts WHERE source_kind='browser' AND source_fingerprint=?1",
                [&snapshot.fingerprint],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de lire le reçu d'export navigateur : {error}")
            })?;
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
            let receipt_updated = transaction
                .execute(
                    "UPDATE import_receipts SET report_json=?1 WHERE source_kind='browser' AND source_fingerprint=?2",
                    params![stored_report_json, snapshot.fingerprint],
                )
                .map_err(|error| {
                    format!(
                        "Impossible de mettre à jour le reçu des métadonnées IndexedDB : {error}"
                    )
                })?;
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
            let mut entries: Vec<BrowserStorageEntry> = Vec::new();
            for (key, raw) in &snapshot.local_storage {
                entries.push(BrowserStorageEntry {
                    storage_kind: "localStorage".to_owned(),
                    database_name: String::new(),
                    store_name: String::new(),
                    local_key: key.clone(),
                    key: Value::String(key.clone()),
                    value: Value::String(raw.clone()),
                });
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
                        entries.push(BrowserStorageEntry {
                            storage_kind: "indexedDB".to_owned(),
                            database_name: database_name.clone(),
                            store_name: store_name.clone(),
                            local_key: String::new(),
                            key,
                            value: stored_value,
                        });
                    }
                }
            }
            report.binary_files_imported = binary_files.len();
            report.binary_bytes_imported = binary_files.values().map(|file| file.size_bytes).sum();
            let (indexed_databases_imported, indexed_stores_imported) =
                persist_browser_indexed_schema(&transaction, &snapshot, now)?;
            report.indexed_databases_imported = indexed_databases_imported;
            report.indexed_stores_imported = indexed_stores_imported;
            for entry in entries {
                let key_json = if entry.storage_kind == "localStorage" {
                    serde_json::to_string(&Value::String(entry.local_key)).unwrap_or_default()
                } else {
                    serde_json::to_string(&entry.key)
                        .map_err(|error| format!("Clé IndexedDB invalide : {error}"))?
                };
                let key_fingerprint = sha256(key_json.as_bytes());
                let value_json = serde_json::to_string(&entry.value).map_err(|error| {
                    format!("Valeur de stockage impossible à sérialiser : {error}")
                })?;
                let entry_id = sha256(
                    format!(
                        "{}|{}|{}|{}|{}",
                        snapshot.fingerprint,
                        entry.storage_kind,
                        entry.database_name,
                        entry.store_name,
                        key_fingerprint
                    )
                    .as_bytes(),
                );
                let inserted = transaction
                    .execute(
                        "INSERT OR IGNORE INTO browser_storage_entries(entry_id,source_fingerprint,storage_kind,database_name,store_name,key_fingerprint,key_json,value_json,imported_at_ms) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                        params![
                            entry_id,
                            snapshot.fingerprint,
                            entry.storage_kind,
                            entry.database_name,
                            entry.store_name,
                            key_fingerprint,
                            key_json,
                            value_json,
                            now
                        ],
                    )
                    .map_err(|error| {
                        format!(
                            "Impossible de conserver une entrée du stockage navigateur : {error}"
                        )
                    })?;
                report.storage_entries_imported += inserted;
            }
            for file in binary_files.values() {
                transaction
                    .execute(
                        "INSERT OR IGNORE INTO browser_import_files(source_fingerprint,sha256,mime_type,size_bytes,storage_ref,created_at_ms) VALUES(?1,?2,?3,?4,?5,?6)",
                        params![
                            snapshot.fingerprint,
                            file.sha256,
                            file.mime_type,
                            file.size_bytes as i64,
                            file.storage_ref,
                            now
                        ],
                    )
                    .map_err(|error| {
                        format!("Impossible d'enregistrer la référence d'un média importé : {error}")
                    })?;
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
                        transaction
                            .execute(
                                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'browser',?3,?3)",
                                params![project_id, title, now],
                            )
                            .map_err(|error| {
                                format!(
                                    "Impossible d'importer le projet navigateur {project_id} : {error}"
                                )
                            })?;
                        transaction
                            .execute(
                                "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'browser',?4,?5)",
                                params![project_id, title, project_json, fingerprint, now],
                            )
                            .map_err(|error| {
                                format!(
                                    "Impossible de conserver la révision navigateur {project_id} : {error}"
                                )
                            })?;
                        report.projects_imported += 1;
                    }
                    Some((current_revision, source)) => {
                        let current_fingerprint: Option<String> = transaction
                            .query_row(
                                "SELECT source_fingerprint FROM project_revisions WHERE project_id=?1 AND revision=?2",
                                params![project_id, current_revision],
                                |row| row.get(0),
                            )
                            .optional()
                            .map_err(|error| {
                                format!(
                                    "Impossible de vérifier la révision de {project_id} : {error}"
                                )
                            })?
                            .flatten();
                        if current_fingerprint.as_deref() != Some(fingerprint.as_str()) {
                            let revision: i64 = transaction
                                .query_row(
                                    "SELECT COALESCE(MAX(revision),0)+1 FROM project_revisions WHERE project_id=?1",
                                    [project_id],
                                    |row| row.get(0),
                                )
                                .map_err(|error| {
                                    format!("Impossible d'attribuer une révision navigateur : {error}")
                                })?;
                            transaction
                                .execute(
                                    "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,?2,?3,?4,'browser',?5,?6)",
                                    params![
                                        project_id,
                                        revision,
                                        title,
                                        project_json,
                                        fingerprint,
                                        now
                                    ],
                                )
                                .map_err(|error| {
                                    format!(
                                        "Impossible de garder la version navigateur divergente de {project_id} : {error}"
                                    )
                                })?;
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
                    transaction
                        .execute(
                            "INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?1,?2,?3,?3,?4)",
                            params![project_id, draft_id, title, now],
                        )
                        .map_err(|error| {
                            format!(
                                "Impossible de lier exactement le projet navigateur {project_id} : {error}"
                            )
                        })?;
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
            transaction
                .execute(
                    "INSERT INTO import_receipts(import_id,source_kind,source_fingerprint,source_ref,report_json,imported_at_ms) VALUES(?1,'browser',?2,?3,?4,?5)",
                    params![
                        format!("browser-{}", snapshot.fingerprint),
                        snapshot.fingerprint,
                        snapshot.source.display().to_string(),
                        report_json,
                        now
                    ],
                )
                .map_err(|error| {
                    format!("Impossible d'enregistrer le reçu de l'export navigateur : {error}")
                })?;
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
