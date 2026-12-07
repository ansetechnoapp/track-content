//! Audacity source services and script result processing.

use super::{
    ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OperationRecord, Path, Read,
    Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value,
    audacity_approval_matches_variant, audacity_approval_values, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, script_stdout_json,
};

const MAX_AUDACITY_RUN_FILES: usize = 10;
const MAX_AUDACITY_WAV_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_AUDACITY_JSON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_AUDACITY_CUES_BYTES: u64 = 128 * 1024 * 1024;
const MAX_AUDACITY_SRT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_AUDACITY_TOTAL_ARTIFACT_BYTES: u64 = 9 * 1024 * 1024 * 1024;
const MAX_AUDACITY_DEFAULT_STDOUT_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_AUDACITY_PROJECT_INFO_JSON_BYTES: usize = 16 * 1024 * 1024;
const MAX_AUDACITY_RUN_FILES_JSON_BYTES: usize = 1024 * 1024;
const MAX_AUDACITY_FALLBACK_LOG_ENTRIES: usize = 32;
const MAX_AUDACITY_FALLBACK_LOG_MESSAGE_BYTES: usize = 4096;

/// Extraction du JSON stdout d'un run Audacity, partagée avec le pont UI v2
/// (lecture de la liaison persistée depuis l'historique des runs).
pub(crate) fn audacity_stdout_json(run: &Value) -> Result<Option<Value>, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let max_bytes = match script_id {
        "audacity.project-info" => MAX_AUDACITY_PROJECT_INFO_JSON_BYTES,
        "audacity.run-files" => MAX_AUDACITY_RUN_FILES_JSON_BYTES,
        _ => MAX_AUDACITY_DEFAULT_STDOUT_JSON_BYTES,
    };
    let mut oversized = false;
    let parsed = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            let message = entry.get("message").and_then(Value::as_str)?;
            if message.len() > max_bytes {
                oversized = true;
                return None;
            }
            serde_json::from_str::<Value>(message.trim()).ok()
        });
    if parsed.is_some() {
        Ok(parsed)
    } else if oversized {
        Err(format!(
            "Le résultat JSON stdout de {script_id} dépasse sa limite de {max_bytes} octets."
        ))
    } else {
        Ok(None)
    }
}

fn audacity_artifact_limit(kind: &str, mime_type: &str) -> Option<u64> {
    match (kind, mime_type) {
        ("source", "audio/wav") => Some(MAX_AUDACITY_WAV_BYTES),
        (kind, "audio/wav") if kind.starts_with("audio-") => Some(MAX_AUDACITY_WAV_BYTES),
        ("cues", "application/json") => Some(MAX_AUDACITY_CUES_BYTES),
        ("manifest" | "report", "application/json") => Some(MAX_AUDACITY_JSON_BYTES),
        (kind, "application/json") if kind.starts_with("report-") => Some(MAX_AUDACITY_JSON_BYTES),
        ("srt", "application/x-subrip") => Some(MAX_AUDACITY_SRT_BYTES),
        _ => None,
    }
}

fn hash_audacity_artifact(
    path: &Path,
    name: &str,
    expected_size: u64,
    limit: u64,
) -> Result<(u64, String), String> {
    if expected_size > limit {
        return Err(format!(
            "Le fichier Audacity {name} dépasse sa limite de {limit} octets."
        ));
    }
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir le fichier Audacity {name} : {error}"))?;
    let metadata = file.metadata().map_err(|error| {
        format!("Impossible de lire les métadonnées du fichier Audacity {name} : {error}")
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "Le fichier Audacity {name} n’est pas un fichier ordinaire."
        ));
    }
    if metadata.len() != expected_size {
        return Err(format!(
            "La taille du fichier Audacity {name} ne correspond pas à son reçu."
        ));
    }

    let mut digest = Sha256::new();
    let mut read_bytes = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            format!("Lecture interrompue pendant la vérification de {name} : {error}")
        })?;
        if count == 0 {
            break;
        }
        read_bytes = read_bytes.saturating_add(count as u64);
        if read_bytes > limit || read_bytes > expected_size {
            return Err(format!(
                "Le fichier Audacity {name} a dépassé sa taille autorisée pendant le hachage."
            ));
        }
        digest.update(&buffer[..count]);
    }
    if read_bytes != expected_size {
        return Err(format!(
            "La taille du fichier Audacity {name} a changé pendant le hachage."
        ));
    }
    Ok((read_bytes, format!("{:x}", digest.finalize())))
}

fn bounded_audacity_log_snapshot(run: &Value) -> Value {
    let Some(logs) = run.get("logs").and_then(Value::as_array) else {
        return json!([]);
    };
    let start = logs.len().saturating_sub(MAX_AUDACITY_FALLBACK_LOG_ENTRIES);
    let snapshot = logs[start..]
        .iter()
        .map(|entry| {
            let stream = entry
                .get("stream")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let message = entry
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let message = if message.len() > MAX_AUDACITY_FALLBACK_LOG_MESSAGE_BYTES {
                let mut end = MAX_AUDACITY_FALLBACK_LOG_MESSAGE_BYTES;
                while !message.is_char_boundary(end) {
                    end -= 1;
                }
                format!("{}… [tronqué]", &message[..end])
            } else {
                message.to_owned()
            };
            json!({"stream": stream, "message": message})
        })
        .collect::<Vec<_>>();
    json!(snapshot)
}

#[derive(Default)]
pub(super) struct AudacityUiIoState {
    next_generation: u64,
    latest_generation: std::collections::HashMap<AudacityUiIoKey, u64>,
    project_context_generation: u64,
    tasks: Vec<AudacityUiIoTask>,
    pub(super) path_validation: Option<AudacityPathValidation>,
    pub(super) error: Option<String>,
    pub(super) registration_errors: std::collections::HashMap<(String, String), String>,
    retry_registrations: std::collections::HashMap<(String, String), Value>,
    completed_registrations: BTreeSet<(String, String)>,
    repaint_context: Option<egui::Context>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum AudacityUiIoKind {
    ChooseProjectFile,
    ValidateProjectPath,
    RegisterResult,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AudacityUiIoKey {
    kind: AudacityUiIoKind,
    project_id: String,
    item_id: Option<String>,
}

struct AudacityUiIoTask {
    generation: u64,
    project_context_generation: u64,
    project_context_key: String,
    project_id: String,
    kind: AudacityUiIoKind,
    item_id: Option<String>,
    path: Option<String>,
    receiver: std::sync::mpsc::Receiver<Result<AudacityUiIoResult, String>>,
}

pub(super) struct AudacityPathValidation {
    pub(super) project_id: String,
    pub(super) path: String,
    pub(super) result: Result<std::path::PathBuf, String>,
    pub(super) checked_at: Instant,
}

enum AudacityUiIoResult {
    ProjectPathValidated(std::path::PathBuf),
    ChosenProjectPath(std::path::PathBuf),
    DialogCancelled,
    RegistrationSaved(AudacityRegistrationSaved),
}

struct AudacityRegistrationSaved {
    project_id: String,
    run_id: String,
    script_id: String,
    operation_id: String,
    operation_status: String,
    operation_error: Option<String>,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
}

impl AudacityUiIoState {
    fn next_generation(
        &mut self,
        kind: AudacityUiIoKind,
        project_id: &str,
        item_id: Option<&str>,
    ) -> u64 {
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        self.latest_generation.insert(
            AudacityUiIoKey {
                kind,
                project_id: project_id.to_owned(),
                item_id: item_id.map(str::to_owned),
            },
            self.next_generation,
        );
        self.next_generation
    }

    fn is_current(&self, task: &AudacityUiIoTask) -> bool {
        self.latest_generation.get(&AudacityUiIoKey {
            kind: task.kind,
            project_id: task.project_id.clone(),
            item_id: task.item_id.clone(),
        }) == Some(&task.generation)
    }
}

/// Validation locale d'un chemin `.aup3`, partagée avec le pont UI v2
/// (`ui_bridge::studio_audio`) pour ne pas dupliquer la règle.
pub(crate) fn validate_audacity_project_path(path: &str) -> Result<std::path::PathBuf, String> {
    let path_ref = Path::new(path);
    let metadata = std::fs::symlink_metadata(path_ref)
        .map_err(|error| format!("Impossible de vérifier le fichier Audacity : {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(
            "Le chemin choisi doit désigner un fichier local ordinaire, sans lien symbolique."
                .to_owned(),
        );
    }
    if !path_ref
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("aup3"))
    {
        return Err("Le fichier choisi doit porter l’extension .aup3.".to_owned());
    }
    path_ref
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le chemin du projet Audacity : {error}"))
}

fn persist_audacity_script_result(
    run: &Value,
    allow_retry: bool,
) -> Result<AudacityRegistrationSaved, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let script_status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !script_id.starts_with("audacity.")
        || !matches!(script_status, "completed" | "failed" | "cancelled")
        || run_id.is_empty()
        || project_id.is_empty()
        || project_id == "desktop-global"
    {
        return Err("Le résultat Audacity ne contient pas un statut terminal et une identité de projet/run valides.".to_owned());
    }

    let default_operation_id = format!("audacity-agent-{run_id}");
    let mut operation_status = if script_status == "completed" {
        "completed"
    } else {
        script_status
    };
    let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
    let mut output = if script_status == "completed" {
        match audacity_stdout_json(run) {
            Ok(output) => output,
            Err(error) => {
                operation_status = "failed";
                operation_error = Some(error);
                None
            }
        }
    } else {
        None
    };
    if script_status == "completed" && output.is_none() && operation_status == "completed" {
        operation_status = "failed";
        operation_error = Some(
            "L’action Audacity s’est terminée sans résultat JSON structuré vérifiable.".to_owned(),
        );
    }

    let mut database = Database::open().map_err(|error| {
        format!("Impossible d’ouvrir l’historique du résultat Audacity : {error}")
    })?;
    if !allow_retry {
        let output_operation_id = output
            .as_ref()
            .and_then(|result| result.get("operationId"))
            .and_then(Value::as_str);
        let existing_id = [Some(default_operation_id.as_str()), output_operation_id]
            .into_iter()
            .flatten()
            .find_map(
                |candidate| match database.has_operation(candidate, project_id, "audio") {
                    Ok(true) => Some(Ok(candidate.to_owned())),
                    Ok(false) => None,
                    Err(error) => Some(Err(error)),
                },
            )
            .transpose()
            .map_err(|error| format!("Impossible de vérifier l’opération Audacity : {error}"))?;
        if let Some(operation_id) = existing_id {
            let operations = database.list_operations(project_id).map_err(|error| {
                format!("Impossible de recharger les opérations Audacity : {error}")
            })?;
            let artifacts = database.list_artifacts(project_id).map_err(|error| {
                format!("Impossible de recharger les artefacts Audacity : {error}")
            })?;
            let existing = operations
                .iter()
                .find(|operation| operation.operation_id == operation_id);
            return Ok(AudacityRegistrationSaved {
                project_id: project_id.to_owned(),
                run_id: run_id.to_owned(),
                script_id: script_id.to_owned(),
                operation_id,
                operation_status: existing
                    .map(|operation| operation.status.clone())
                    .unwrap_or_else(|| "completed".to_owned()),
                operation_error: existing.and_then(|operation| operation.error.clone()),
                operations,
                artifacts,
            });
        }
    }

    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or_default()
        });
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let mut artifacts = Vec::new();

    if operation_status == "completed" && script_id == "audacity.run-files" {
        let files = output
            .as_ref()
            .and_then(|result| result.get("files"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if files.len() > MAX_AUDACITY_RUN_FILES {
            operation_status = "failed";
            operation_error = Some(format!(
                "Le catalogue Audacity contient {} entrées; la limite est de {}.",
                files.len(),
                MAX_AUDACITY_RUN_FILES
            ));
        }
        let mut total_artifact_bytes = 0u64;
        for item in files
            .iter()
            .filter(|item| item.get("available").and_then(Value::as_bool) == Some(true))
        {
            if operation_status != "completed" {
                break;
            }
            let Some(kind) = item.get("kind").and_then(Value::as_str) else {
                operation_status = "failed";
                operation_error =
                    Some("Une sortie du run Audacity n’a pas de type d’artefact.".to_owned());
                break;
            };
            let Some(name) = item.get("name").and_then(Value::as_str) else {
                operation_status = "failed";
                operation_error =
                    Some("Une sortie du run Audacity n’a pas de nom de fichier.".to_owned());
                break;
            };
            let Some(storage_ref) = item.get("storageRef").and_then(Value::as_str) else {
                operation_status = "failed";
                operation_error = Some(format!(
                    "Le fichier Audacity {name} n’a pas de référence Desktop."
                ));
                break;
            };
            let file_path = match local_desktop_artifact_path(storage_ref) {
                Ok(path) if path.file_name().and_then(|value| value.to_str()) == Some(name) => path,
                Ok(_) => {
                    operation_status = "failed";
                    operation_error = Some(format!(
                        "Le chemin du fichier Audacity {name} ne correspond pas à son nom déclaré."
                    ));
                    break;
                }
                Err(error) => {
                    operation_status = "failed";
                    operation_error = Some(format!("Résultat Audacity ignoré : {error}"));
                    break;
                }
            };
            let mime_type = item
                .get("mimeType")
                .and_then(Value::as_str)
                .unwrap_or("application/octet-stream")
                .to_owned();
            let Some(limit) = audacity_artifact_limit(kind, &mime_type) else {
                operation_status = "failed";
                operation_error = Some(format!(
                    "Le type ou MIME du fichier Audacity {name} n’est pas pris en charge."
                ));
                break;
            };
            let Some(expected_size) = item.get("sizeBytes").and_then(Value::as_u64) else {
                operation_status = "failed";
                operation_error = Some(format!(
                    "La taille du fichier Audacity {name} n’est pas vérifiable."
                ));
                break;
            };
            let Some(next_total_artifact_bytes) = total_artifact_bytes
                .checked_add(expected_size)
                .filter(|total| *total <= MAX_AUDACITY_TOTAL_ARTIFACT_BYTES)
            else {
                operation_status = "failed";
                operation_error = Some(format!(
                    "Les artefacts Audacity dépassent la limite totale de {} octets.",
                    MAX_AUDACITY_TOTAL_ARTIFACT_BYTES
                ));
                break;
            };
            let (size_bytes, actual_sha) =
                match hash_audacity_artifact(&file_path, name, expected_size, limit) {
                    Ok(result) => result,
                    Err(error) => {
                        operation_status = "failed";
                        operation_error = Some(error);
                        break;
                    }
                };
            let expected_sha = item
                .get("sha256")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if actual_sha != expected_sha {
                operation_status = "failed";
                operation_error = Some(format!(
                    "L’empreinte SHA-256 du fichier Audacity {name} ne correspond pas au catalogue reçu."
                ));
                break;
            }
            total_artifact_bytes = next_total_artifact_bytes;
            artifacts.push(ArtifactRecord {
                artifact_id: format!("audacity-agent-{run_id}-{kind}"),
                project_id: project_id.to_owned(),
                tool_id: "audio".to_owned(),
                kind: kind.to_owned(),
                name: name.to_owned(),
                mime_type,
                storage_ref: file_path.display().to_string(),
                sha256: actual_sha,
                prompt: None,
                metadata: json!({ "agentRunId": run_id, "runId": output.as_ref().and_then(|result| result.get("runId")), "sizeBytes": size_bytes }),
                created_at_ms,
                updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
        }
    }
    if operation_status != "completed" {
        artifacts.clear();
    }
    let output = output.take().unwrap_or_else(|| {
        json!({
            "schemaVersion": 1,
            "scriptId": script_id,
            "status": script_status,
            "logs": bounded_audacity_log_snapshot(run),
        })
    });
    let project = database
        .list_projects()
        .map_err(|error| {
            format!("Impossible de vérifier le projet du résultat Audacity : {error}")
        })?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            format!(
                "Projet {project_id} introuvable : le résultat Audacity n’a pas pu être enregistré."
            )
        })?;
    let draft_id = run
        .get("inputs")
        .and_then(|inputs| inputs.get("draftId"))
        .and_then(Value::as_str)
        .filter(|draft_id| !draft_id.is_empty())
        .map(str::to_owned)
        .or(project.draft_id);
    let operation = OperationRecord {
        operation_id: default_operation_id,
        project_id: project_id.to_owned(),
        draft_id,
        tool_id: "audio".to_owned(),
        status: operation_status.to_owned(),
        settings: json!({ "scriptId": script_id }),
        inputs: run.get("inputs").cloned().unwrap_or_else(|| json!({})),
        outputs: output,
        error: operation_error.clone(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(started, completed)| completed.saturating_sub(started).max(0)),
    };
    if artifacts.is_empty() {
        database.save_operation_record(&operation)
    } else {
        database.save_operation_and_artifacts(&operation, &artifacts)
    }
    .map_err(|error| format!("L’action Audacity est terminée, mais son opération ou ses artefacts n’ont pas été inscrits dans Desktop : {error}"))?;
    let operations = database.list_operations(project_id).map_err(|error| {
        format!(
            "L’opération Audacity est enregistrée, mais son historique ne se recharge pas : {error}"
        )
    })?;
    let artifacts = database.list_artifacts(project_id)
        .map_err(|error| format!("L’opération Audacity est enregistrée, mais ses artefacts ne se rechargent pas : {error}"))?;
    Ok(AudacityRegistrationSaved {
        project_id: project_id.to_owned(),
        run_id: run_id.to_owned(),
        script_id: script_id.to_owned(),
        operation_id: operation.operation_id,
        operation_status: operation.status,
        operation_error: operation.error,
        operations,
        artifacts,
    })
}

impl TrackContentApp {
    fn audacity_project_context_key(&self, project_id: &str) -> String {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
            self.shell.project_id,
            self.shell.draft_id,
            project_id,
            project
                .and_then(|project| project.draft_id.as_deref())
                .unwrap_or_default(),
            project
                .map(|project| project.title.as_str())
                .unwrap_or_default(),
            project
                .and_then(|project| project.capcut_title.as_deref())
                .unwrap_or_default(),
            project
                .map(|project| project.current_revision)
                .unwrap_or_default(),
        )
    }

    fn audacity_expected_context_generation(&self) -> u64 {
        if self.audacity.loaded_project_id != self.shell.project_id {
            self.audacity.io.project_context_generation.wrapping_add(1)
        } else {
            self.audacity.io.project_context_generation
        }
    }

    pub(super) fn process_audacity_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("audacity.")
            || matches!(status, "queued" | "running")
            || run_id.is_empty()
            || project_id.is_empty()
            || project_id == "desktop-global"
        {
            return;
        }
        let result_key = (project_id.to_owned(), run_id.to_owned());
        if self
            .audacity
            .io
            .completed_registrations
            .contains(&result_key)
            || self
                .audacity
                .io
                .retry_registrations
                .contains_key(&result_key)
            || self.audacity.io.tasks.iter().any(|task| {
                task.kind == AudacityUiIoKind::RegisterResult
                    && task.project_id == project_id
                    && task.item_id.as_deref() == Some(run_id)
            })
        {
            return;
        }
        self.audacity
            .io
            .retry_registrations
            .insert(result_key.clone(), run.clone());
        self.audacity.io.registration_errors.remove(&result_key);
        self.start_audacity_result_registration(run.clone(), false);
    }

    fn start_audacity_result_registration(&mut self, run: Value, allow_retry: bool) {
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let generation = self.audacity.io.next_generation(
            AudacityUiIoKind::RegisterResult,
            &project_id,
            Some(&run_id),
        );
        let task = AudacityUiIoTask {
            generation,
            project_context_generation: self.audacity_expected_context_generation(),
            project_context_key: self.audacity_project_context_key(&project_id),
            project_id,
            kind: AudacityUiIoKind::RegisterResult,
            item_id: Some(run_id),
            path: None,
            receiver: std::sync::mpsc::channel().1,
        };
        self.spawn_audacity_worker("audacity-result-registration", task, move || {
            persist_audacity_script_result(&run, allow_retry)
                .map(AudacityUiIoResult::RegistrationSaved)
        });
    }

    pub(super) fn retry_audacity_result_registration(&mut self, project_id: &str, run_id: &str) {
        let result_key = (project_id.to_owned(), run_id.to_owned());
        let Some(run) = self
            .audacity
            .io
            .retry_registrations
            .get(&result_key)
            .cloned()
        else {
            return;
        };
        if project_id != self.shell.project_id {
            self.audacity.io.registration_errors.insert(
                result_key,
                "Reprenez le projet d’origine du résultat Audacity pour réessayer son inscription."
                    .to_owned(),
            );
            return;
        }
        self.audacity.io.registration_errors.remove(&result_key);
        self.start_audacity_result_registration(run, true);
    }

    pub(super) fn audacity_active_project_title(&self) -> String {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| project.title.clone())
            .unwrap_or_default()
    }

    pub(super) fn audacity_file_title(project_path: &str) -> String {
        Path::new(project_path)
            .file_stem()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub(super) fn service_audacity_sources(&mut self, ctx: &egui::Context) {
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request(
                "scripts.history",
                "runs",
                json!({
                    "project_id": if self.shell.project_id.is_empty() {
                        "desktop-global"
                    } else {
                        self.shell.project_id.as_str()
                    }
                }),
            );
        }
        if self.audacity.loaded_project_id != self.shell.project_id {
            self.audacity.loaded_project_id = self.shell.project_id.clone();
            self.audacity.io.project_context_generation =
                self.audacity.io.project_context_generation.wrapping_add(1);
            self.audacity.io.path_validation = None;
            self.audacity.io.error = None;
            self.audacity.project_path.clear();
            self.audacity.project_info = None;
            self.audacity.link_preflight = None;
            self.audacity.link_status = None;
            self.audacity.watch_status = None;
            self.audacity.run_files_result = None;
            self.audacity.capcut_preflight = None;
            self.audacity.selected_track_id.clear();
            self.audacity.selected_run_id.clear();
            self.audacity.variant_profile.clear();
            self.audacity.approved_variant_profile.clear();
            self.audacity.audio_approved = false;
            self.audacity.transcription_approved = false;
            self.audacity.replace_existing = false;
            self.audacity.watch_poll_plan_pending = None;
            self.audacity.last_workflow_run_signature.clear();
            self.audacity.next_watch_poll = Instant::now();
            self.scripts.plan = None;
            self.scripts.plan_pending = false;
            self.scripts.plan_project_id.clear();
            self.scripts.write_confirmed = false;
            self.clear_pending_script_approval();
            if self.shell.module_action_id.starts_with("audacity.") {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
            }
            self.refresh_operations();
        }

        self.sync_audacity_workflow_from_script_run();
        self.poll_audacity_ui_io(ctx);
        self.ensure_audacity_path_validation(ctx);
        self.audacity.review = super::app_state::AudacityReviewState {
            variant_ready: self.audacity_selected_variant_ready(),
            awaits_validation: self.audacity_selected_run_awaits_validation(),
            run_approved: self.audacity_selected_run_approved(),
            audio_approval_matches: self.audacity_audio_approval_matches_current(),
            transcription_complete: self.audacity_selected_transcription_complete(),
            capcut_preflight_matches: self.audacity_capcut_preflight_matches_current(),
        };
        if self.shell.module_action_id.starts_with("audacity.") {
            self.sync_audacity_script_inputs();
        }

        if let Some(request) = super::editing_studio_audio_ui::take_audacity_sources_request(ctx) {
            match request {
                super::editing_studio_audio_ui::AudacitySourcesRequest::ChooseProjectFile => {
                    self.start_audacity_project_file_picker(ctx);
                }
                super::editing_studio_audio_ui::AudacitySourcesRequest::Plan(script_id) => {
                    self.plan_audacity_sources_action(&script_id);
                }
                super::editing_studio_audio_ui::AudacitySourcesRequest::Run(script_id) => {
                    self.run_audacity_sources_action(&script_id);
                }
                super::editing_studio_audio_ui::AudacitySourcesRequest::RetryRegistration {
                    project_id,
                    run_id,
                } => self.retry_audacity_result_registration(&project_id, &run_id),
                super::editing_studio_audio_ui::AudacitySourcesRequest::RetryArtifactIo => {
                    self.retry_script_artifact_io(ctx);
                }
                super::editing_studio_audio_ui::AudacitySourcesRequest::Artifact {
                    run_id,
                    artifact_id,
                    storage_ref,
                    name,
                    sha256,
                    action,
                } => self.start_script_artifact_action(
                    &run_id,
                    &artifact_id,
                    &storage_ref,
                    &name,
                    &sha256,
                    action,
                    ctx,
                ),
            }
        }

        let watcher_active = self.audacity.watch_status.as_ref().is_some_and(|status| {
            status
                .get("serviceRunning")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && status
                    .pointer("/watcher/watcherEnabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
        });
        if watcher_active {
            if Instant::now() >= self.audacity.next_watch_poll {
                self.request_audacity_watch_poll();
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn plan_audacity_sources_action(&mut self, script_id: &str) {
        if !Self::is_audacity_sources_action(script_id) {
            self.set_audacity_sources_error("Action Audacity inconnue.");
            return;
        }
        if !self.scripts.catalog.iter().any(|script| {
            script.get("id").and_then(Value::as_str) == Some(script_id)
        }) {
            self.set_audacity_sources_error("Le catalogue des actions Audacity n’est pas disponible.");
            return;
        }
        self.select_audacity_action(script_id);
        if let Err(error) = self.audacity_sources_action_context(script_id) {
            self.set_audacity_sources_error(error);
            return;
        }

        let inputs = self.audacity_sources_inputs();
        self.scripts.plan = None;
        self.scripts.plan_pending = true;
        self.scripts.plan_project_id = self.shell.project_id.clone();
        self.clear_pending_script_approval();
        self.shell.error = None;
        self.audacity.io.error = None;
        if !self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": inputs }),
        ) {
            self.scripts.plan_pending = false;
            self.scripts.plan_project_id.clear();
            self.audacity.io.error = self.shell.error.clone();
        }
    }

    fn run_audacity_sources_action(&mut self, script_id: &str) {
        if !Self::is_audacity_sources_action(script_id) {
            self.set_audacity_sources_error("Action Audacity inconnue.");
            return;
        }
        let Some(script) = self.scripts.catalog.iter().find(|script| {
            script.get("id").and_then(Value::as_str) == Some(script_id)
        }).cloned() else {
            self.set_audacity_sources_error("Le catalogue des actions Audacity n’est pas disponible.");
            return;
        };
        self.select_audacity_action(script_id);
        if let Err(error) = self.audacity_sources_action_context(script_id) {
            self.set_audacity_sources_error(error);
            return;
        }
        let inputs = self.audacity_sources_inputs();
        let plan_matches = self.scripts.plan.as_ref().is_some_and(|plan| {
            plan.pointer("/script/id").and_then(Value::as_str) == Some(script_id)
                && self.scripts.plan_project_id == self.shell.project_id
                && plan.get("resolved_inputs") == Some(&inputs)
        });
        if !plan_matches {
            self.set_audacity_sources_error("Relance le précontrôle : le projet ou les paramètres ont changé.");
            return;
        }
        let requires_approval = script.get("risk").and_then(Value::as_str) != Some("read")
            || script
                .get("desktopApprovalOnly")
                .and_then(Value::as_bool)
                .unwrap_or(false);
        if requires_approval && !self.scripts.write_confirmed {
            self.set_audacity_sources_error("Confirme l’écriture Audacity dans le panneau avant de continuer.");
            return;
        }
        if self.scripts.run.as_ref().is_some_and(|run| {
            matches!(
                run.get("status").and_then(Value::as_str),
                Some("queued" | "running")
            )
        }) {
            self.set_audacity_sources_error("Une action de script est déjà en cours.");
            return;
        }

        let payload = json!({
            "script_id": script_id,
            "project_id": self.shell.project_id.as_str(),
            "inputs": inputs,
        });
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.plan_project_id.clear();
        self.shell.error = None;
        self.audacity.io.error = None;
        if requires_approval {
            self.scripts.pending_approval = Some(payload.clone());
            if !self.send_script_request("module-action.approve", "approve", payload) {
                self.audacity.io.error = self.shell.error.clone();
            }
        } else if !self.send_script_request("module-action.run", "run", payload) {
            self.audacity.io.error = self.shell.error.clone();
        }
    }

    fn set_audacity_sources_error(&mut self, error: impl Into<String>) {
        let error = error.into();
        self.audacity.io.error = Some(error.clone());
        self.shell.error = Some(error);
    }

    fn audacity_sources_action_context(&self, script_id: &str) -> Result<(), String> {
        if self.shell.project_id.trim().is_empty() || self.audacity.loaded_project_id != self.shell.project_id {
            return Err("Choisis un projet Desktop actif et attends le chargement de son contexte Audacity.".to_owned());
        }
        match script_id {
            "audacity.link-status" | "audacity.watch-status" => Ok(()),
            "audacity.project-info" | "audacity.link-preflight" => {
                let path_is_valid = self.audacity.io.path_validation.as_ref().is_some_and(
                    |validation| {
                        validation.project_id == self.shell.project_id
                            && validation.path == self.audacity.project_path
                            && validation.result.is_ok()
                    },
                );
                if !path_is_valid {
                    return Err("Choisis un fichier .aup3 existant et attends sa validation locale.".to_owned());
                }
                let active_title = self.audacity_active_project_title();
                let file_title = Self::audacity_file_title(&self.audacity.project_path);
                if active_title.is_empty() || file_title != active_title {
                    return Err("Le nom du fichier .aup3 doit correspondre exactement au titre du projet Desktop.".to_owned());
                }
                Ok(())
            }
            "audacity.link-save" => {
                self.audacity_sources_action_context("audacity.project-info")?;
                let selected_track_exists = self
                    .audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("tracks"))
                    .and_then(Value::as_array)
                    .is_some_and(|tracks| {
                        tracks.iter().any(|track| {
                            track.get("trackId").and_then(Value::as_str)
                                == Some(self.audacity.selected_track_id.as_str())
                        })
                    });
                if self.audacity.selected_track_id.is_empty()
                    || !selected_track_exists
                    || !self.audacity_link_preflight_matches_current()
                {
                    return Err("Recharge les pistes, sélectionne une piste et réussis le précontrôle exact avant d’enregistrer la liaison.".to_owned());
                }
                Ok(())
            }
            "audacity.run-files" => {
                if self.audacity_selected_run().is_none() {
                    return Err("Actualise les prises et sélectionne un run du projet actif.".to_owned());
                }
                Ok(())
            }
            "audacity.run-approve" => {
                if !self.audacity_selected_run_awaits_validation() {
                    return Err("La prise sélectionnée n’attend pas d’approbation Desktop.".to_owned());
                }
                if !self.audacity_audio_approval_matches_current() {
                    return Err("Choisis une variante prête et confirme son approbation audio exacte.".to_owned());
                }
                if self.audacity.transcription_approved
                    && !self.audacity_selected_transcription_complete()
                {
                    return Err("La transcription ne peut pas être approuvée avant la vérification complète des timecodes.".to_owned());
                }
                Ok(())
            }
            "audacity.capcut-preflight" | "audacity.capcut-apply" => {
                if !self.audacity_selected_run_approved()
                    || !self.audacity_audio_approval_matches_current()
                {
                    return Err("Une approbation Desktop de la variante audio exacte est requise avant le raccord CapCut.".to_owned());
                }
                if script_id == "audacity.capcut-apply"
                    && !self.audacity_capcut_preflight_matches_current()
                {
                    return Err("Relance le précontrôle CapCut : la prise, le projet, le brouillon ou la variante ont changé.".to_owned());
                }
                Ok(())
            }
            _ => Err("Cette action Audacity n’est pas disponible dans Sources.".to_owned()),
        }
    }

    fn audacity_sources_inputs(&self) -> Value {
        Value::Object(
            self.scripts
                .inputs
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect(),
        )
    }

    fn is_audacity_sources_action(script_id: &str) -> bool {
        matches!(
            script_id,
            "audacity.link-status"
                | "audacity.watch-status"
                | "audacity.project-info"
                | "audacity.link-preflight"
                | "audacity.link-save"
                | "audacity.run-files"
                | "audacity.run-approve"
                | "audacity.capcut-preflight"
                | "audacity.capcut-apply"
        )
    }

    pub(super) fn audacity_link_preflight_matches_current(&self) -> bool {
        let title = self.audacity_active_project_title();
        self.audacity
            .link_preflight
            .as_ref()
            .is_some_and(|preflight| {
                preflight.get("projectPath").and_then(Value::as_str)
                    == Some(self.audacity.project_path.as_str())
                    && preflight.get("title").and_then(Value::as_str) == Some(title.as_str())
                    && preflight.get("appVersion").and_then(Value::as_str)
                        == Some(self.audacity.app_version.as_str())
                    && self.audacity.project_info.as_ref().is_none_or(|project| {
                        project.get("fingerprint").and_then(Value::as_str)
                            == preflight.get("fingerprint").and_then(Value::as_str)
                    })
            })
    }

    pub(super) fn audacity_capcut_preflight_matches_current(&self) -> bool {
        let title = self.audacity_active_project_title();
        self.audacity.capcut_preflight.as_ref().is_some_and(|plan| {
            plan.get("runId").and_then(Value::as_str)
                == Some(self.audacity.selected_run_id.as_str())
                && plan.get("projectId").and_then(Value::as_str)
                    == Some(self.shell.project_id.as_str())
                && plan.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
                && plan.get("title").and_then(Value::as_str) == Some(title.as_str())
                && plan.get("variantProfile").and_then(Value::as_str)
                    == Some(self.audacity.variant_profile.as_str())
        })
    }

    fn audacity_selected_run(&self) -> Option<&Value> {
        self.audacity
            .watch_status
            .as_ref()?
            .get("runs")?
            .as_array()?
            .iter()
            .find(|run| {
                run.get("runId").and_then(Value::as_str)
                    == Some(self.audacity.selected_run_id.as_str())
            })
    }

    pub(super) fn audacity_selected_variant_ready(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("variants"))
            .and_then(Value::as_array)
            .is_some_and(|variants| {
                variants.iter().any(|variant| {
                    variant.get("profile").and_then(Value::as_str)
                        == Some(self.audacity.variant_profile.as_str())
                        && variant.get("state").and_then(Value::as_str) == Some("ready")
                })
            })
    }

    pub(super) fn audacity_selected_run_awaits_validation(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("state"))
            .and_then(Value::as_str)
            == Some("awaiting-validation")
    }

    fn audacity_selected_run_approved(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("state"))
            .and_then(Value::as_str)
            == Some("approved")
    }

    pub(super) fn audacity_audio_approval_matches_current(&self) -> bool {
        let (approved_variant, audio_approved) = audacity_approval_values(
            self.audacity_selected_run(),
            &self.audacity.approved_variant_profile,
            self.audacity.audio_approved,
        );
        audacity_approval_matches_variant(
            &self.audacity.variant_profile,
            &approved_variant,
            audio_approved,
            self.audacity_selected_variant_ready(),
        )
    }

    fn audacity_selected_transcription_complete(&self) -> bool {
        self.audacity_selected_run()
            .and_then(|run| run.get("transcription"))
            .and_then(|transcription| transcription.get("wordTimecodesComplete"))
            .and_then(Value::as_bool)
            == Some(true)
    }

    fn adopt_saved_audacity_link(&mut self, link: &Value) {
        let linked_path = link
            .get("projectPath")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let adopt_linked_path = self.audacity.project_path.is_empty();
        if adopt_linked_path {
            self.audacity.project_path = linked_path.to_owned();
        }
        if adopt_linked_path || self.audacity.project_path == linked_path {
            self.audacity.app_version = link
                .get("appVersion")
                .and_then(Value::as_str)
                .unwrap_or("3.7.x")
                .to_owned();
        }
        if self.audacity.selected_track_id.is_empty()
            && (adopt_linked_path || self.audacity.project_path == linked_path)
        {
            self.audacity.selected_track_id = link
                .get("selectedTrackId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
        }
    }

    fn restore_audacity_approval_for_selected_run(&mut self) {
        let run_id = self.audacity.selected_run_id.clone();
        let saved = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id
                    && operation.tool_id == "audio"
                    && operation.status == "completed"
                    && operation.settings.get("scriptId").and_then(Value::as_str)
                        == Some("audacity.run-approve")
                    && operation.inputs.get("runId").and_then(Value::as_str)
                        == Some(run_id.as_str())
                    && operation
                        .inputs
                        .get("audioApproved")
                        .and_then(Value::as_str)
                        == Some("true")
            })
            .max_by_key(|operation| operation.created_at_ms)
            .and_then(|operation| {
                Some((
                    operation
                        .inputs
                        .get("variantProfile")
                        .and_then(Value::as_str)?
                        .to_owned(),
                    operation
                        .inputs
                        .get("transcriptionApproved")
                        .and_then(Value::as_str)
                        == Some("true"),
                ))
            });
        if let Some((variant, transcription_approved)) = saved {
            self.audacity.approved_variant_profile = variant.clone();
            self.audacity.variant_profile = variant;
            self.audacity.audio_approved = true;
            self.audacity.transcription_approved = transcription_approved;
        }
    }

    fn select_audacity_action(&mut self, script_id: &str) {
        if self.shell.module_action_id != script_id {
            self.shell.module_action_id = script_id.to_owned();
            self.scripts.selected_id = script_id.to_owned();
            self.scripts.inputs.clear();
            self.scripts.plan = None;
            self.scripts.plan_pending = false;
            self.scripts.plan_project_id.clear();
            self.scripts.write_confirmed = false;
        }
        self.sync_audacity_script_inputs();
    }

    fn sync_audacity_script_inputs(&mut self) {
        let declared_inputs = self
            .scripts
            .catalog
            .iter()
            .find(|script| {
                script.get("id").and_then(Value::as_str)
                    == Some(self.shell.module_action_id.as_str())
            })
            .and_then(|script| script.get("inputs"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|input| input.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        if declared_inputs.is_empty() {
            return;
        }
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let mut values = vec![
            ("projectId", self.shell.project_id.clone()),
            (
                "projectTitle",
                active_project
                    .map(|project| project.title.clone())
                    .unwrap_or_default(),
            ),
            ("projectPath", self.audacity.project_path.clone()),
            ("appVersion", self.audacity.app_version.clone()),
            (
                "fingerprint",
                self.audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("fingerprint"))
                    .and_then(Value::as_str)
                    .or_else(|| {
                        self.audacity
                            .link_preflight
                            .as_ref()
                            .and_then(|preflight| preflight.get("fingerprint"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or_default()
                    .to_owned(),
            ),
            ("trackId", self.audacity.selected_track_id.clone()),
            (
                "trackName",
                self.audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("tracks"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .find(|track| {
                        track.get("trackId").and_then(Value::as_str)
                            == Some(self.audacity.selected_track_id.as_str())
                    })
                    .and_then(|track| track.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
            ("runId", self.audacity.selected_run_id.clone()),
            (
                "draftId",
                active_project
                    .and_then(|project| project.draft_id.clone())
                    .unwrap_or_default(),
            ),
            ("variantProfile", self.audacity.variant_profile.clone()),
            ("audioApproved", self.audacity.audio_approved.to_string()),
            (
                "transcriptionApproved",
                self.audacity.transcription_approved.to_string(),
            ),
            (
                "replaceExisting",
                self.audacity.replace_existing.to_string(),
            ),
            (
                "expectedCurrentFingerprint",
                self.audacity
                    .link_status
                    .as_ref()
                    .and_then(|status| status.pointer("/link/fingerprint"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            ),
        ];
        self.scripts
            .inputs
            .retain(|id, _| declared_inputs.contains(id));
        for (id, value) in values.drain(..) {
            if declared_inputs.contains(id) {
                self.scripts.inputs.insert(id.to_owned(), value);
            }
        }
    }

    fn sync_audacity_workflow_from_script_run(&mut self) {
        let Some(run) = self.scripts.run.clone() else {
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("audacity.")
            || run.get("projectId").and_then(Value::as_str) != Some(self.shell.project_id.as_str())
        {
            return;
        }
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running") {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let updated_at = run
            .get("completedAt")
            .or_else(|| run.get("updatedAt"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let signature = format!("{run_id}|{status}|{updated_at}");
        if signature == self.audacity.last_workflow_run_signature {
            return;
        }
        self.audacity.last_workflow_run_signature = signature;
        if status != "completed" {
            return;
        }
        let Some(output) = script_stdout_json(&run) else {
            return;
        };
        match script_id {
            "audacity.project-info" => {
                self.audacity.project_info = output.get("project").cloned();
                self.audacity.link_preflight = None;
                self.audacity.capcut_preflight = None;
                let tracks = self
                    .audacity
                    .project_info
                    .as_ref()
                    .and_then(|project| project.get("tracks"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !tracks.iter().any(|track| {
                    track.get("trackId").and_then(Value::as_str)
                        == Some(self.audacity.selected_track_id.as_str())
                }) {
                    self.audacity.selected_track_id = tracks
                        .first()
                        .and_then(|track| track.get("trackId"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                }
            }
            "audacity.link-preflight" => {
                self.audacity.link_preflight = output.get("preflight").cloned();
                self.audacity.capcut_preflight = None;
            }
            "audacity.link-status" => {
                self.audacity.link_status = Some(output.clone());
                if let Some(link) = output.get("link").filter(|link| !link.is_null()) {
                    self.adopt_saved_audacity_link(link);
                }
            }
            "audacity.link-save" => {
                self.audacity.link_status = Some(json!({
                    "format": "track-content-audacity-link-status-v1",
                    "projectId": output.get("projectId"),
                    "projectTitle": output.get("projectTitle"),
                    "link": output.get("link"),
                }));
                self.audacity.link_preflight = None;
                self.audacity.watch_status = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.watch-status" => {
                self.audacity.watch_status = Some(output.clone());
                if let Some(link) = output.get("link").filter(|link| !link.is_null()) {
                    self.audacity.link_status = Some(json!({
                        "format": "track-content-audacity-link-status-v1",
                        "projectId": output.get("projectId"),
                        "projectTitle": output.get("projectTitle"),
                        "link": link,
                    }));
                    self.adopt_saved_audacity_link(link);
                }
                let runs = output
                    .get("runs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !runs.iter().any(|item| {
                    item.get("runId").and_then(Value::as_str)
                        == Some(self.audacity.selected_run_id.as_str())
                }) {
                    let previous_run = self.audacity.selected_run_id.clone();
                    self.audacity.selected_run_id = runs
                        .first()
                        .and_then(|item| item.get("runId"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if self.audacity.selected_run_id != previous_run {
                        self.audacity.run_files_result = None;
                        self.audacity.variant_profile.clear();
                        self.audacity.approved_variant_profile.clear();
                        self.audacity.audio_approved = false;
                        self.audacity.transcription_approved = false;
                        self.audacity.capcut_preflight = None;
                        self.restore_audacity_approval_for_selected_run();
                    }
                }
                self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
            }
            "audacity.run-files" => {
                self.audacity.run_files_result = Some(output.clone());
                self.audacity.selected_run_id = output
                    .get("runId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
            }
            "audacity.run-approve" => {
                self.audacity.approved_variant_profile = self.audacity.variant_profile.clone();
                self.audacity.capcut_preflight = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.capcut-preflight" => {
                self.audacity.capcut_preflight = output.get("plan").cloned();
            }
            "audacity.capcut-apply" => {
                self.audacity.capcut_preflight = None;
                self.audacity.next_watch_poll = Instant::now();
            }
            "audacity.watch-start" | "audacity.watch-stop" => {
                let mut status = self
                    .audacity
                    .watch_status
                    .clone()
                    .unwrap_or_else(|| json!({"runs": []}));
                if let Some(object) = status.as_object_mut() {
                    object.insert(
                        "serviceRunning".to_owned(),
                        output
                            .get("serviceRunning")
                            .cloned()
                            .unwrap_or(Value::Bool(false)),
                    );
                    object.insert(
                        "watcher".to_owned(),
                        output.get("watcher").cloned().unwrap_or(Value::Null),
                    );
                }
                self.audacity.watch_status = Some(status);
                self.audacity.next_watch_poll = Instant::now();
            }
            _ => {}
        }
        self.sync_audacity_script_inputs();
    }

    fn request_audacity_watch_poll(&mut self) {
        if self.audacity.watch_poll_plan_pending.is_some()
            || self.scripts.bridge.is_none()
            || self.scripts.plan.is_some()
            || self.scripts.pending_approval.is_some()
            || self.scripts.run.as_ref().is_some_and(|run| {
                matches!(
                    run.get("status").and_then(Value::as_str),
                    Some("queued" | "running")
                )
            })
        {
            self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(1);
            return;
        }
        let project_title = self.audacity_active_project_title();
        if self.shell.project_id.trim().is_empty() || project_title.is_empty() {
            return;
        }
        let inputs = json!({
            "projectId": self.shell.project_id,
            "projectTitle": project_title,
        });
        self.audacity.watch_poll_plan_pending = Some(json!({
            "projectId": self.shell.project_id,
            "inputs": inputs,
        }));
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": "audacity.watch-status", "inputs": inputs }),
        );
        self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
    }

    pub(super) fn finish_audacity_watch_poll_plan(&mut self, result: &Value) {
        let Some(pending) = self.audacity.watch_poll_plan_pending.take() else {
            return;
        };
        let pending_project = pending
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let inputs = pending.get("inputs").cloned().unwrap_or(Value::Null);
        let plan_matches = result.pointer("/script/id").and_then(Value::as_str)
            == Some("audacity.watch-status")
            && result.get("resolved_inputs") == Some(&inputs)
            && pending_project == self.shell.project_id;
        if !plan_matches {
            self.audacity.next_watch_poll = Instant::now() + Duration::from_secs(5);
            return;
        }
        self.scripts.plan = None;
        self.send_script_request(
            "module-action.run",
            "run",
            json!({
                "script_id": "audacity.watch-status",
                "project_id": pending_project,
                "inputs": inputs,
            }),
        );
    }

    fn spawn_audacity_worker<F>(&mut self, name: &'static str, mut task: AudacityUiIoTask, work: F)
    where
        F: FnOnce() -> Result<AudacityUiIoResult, String> + Send + 'static,
    {
        let (sender, receiver) = std::sync::mpsc::channel();
        task.receiver = receiver;
        let repaint_context = self.audacity.io.repaint_context.clone();
        match std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let result = work();
                let _ = sender.send(result);
                if let Some(ctx) = repaint_context {
                    ctx.request_repaint();
                }
            }) {
            Ok(_) => self.audacity.io.tasks.push(task),
            Err(error) => {
                let message = format!("Impossible de démarrer la tâche Audacity : {error}");
                if task.kind == AudacityUiIoKind::RegisterResult {
                    if let Some(run_id) = task.item_id.as_ref() {
                        self.audacity
                            .io
                            .registration_errors
                            .insert((task.project_id.clone(), run_id.clone()), message);
                    }
                } else if task.project_id == self.shell.project_id
                    && task.project_context_generation
                        == self.audacity.io.project_context_generation
                {
                    self.audacity.io.error = Some(message);
                }
            }
        }
    }

    fn start_audacity_project_file_picker(&mut self, ctx: &egui::Context) {
        if self
            .audacity
            .io
            .tasks
            .iter()
            .any(|task| task.kind == AudacityUiIoKind::ChooseProjectFile)
        {
            return;
        }
        let generation = self.audacity.io.next_generation(
            AudacityUiIoKind::ChooseProjectFile,
            &self.shell.project_id,
            None,
        );
        let task = AudacityUiIoTask {
            generation,
            project_context_generation: self.audacity.io.project_context_generation,
            project_context_key: self.audacity_project_context_key(&self.shell.project_id),
            project_id: self.shell.project_id.clone(),
            kind: AudacityUiIoKind::ChooseProjectFile,
            item_id: None,
            path: None,
            receiver: std::sync::mpsc::channel().1,
        };
        self.audacity.io.error = None;
        self.spawn_audacity_worker("audacity-project-file-picker", task, || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Choisir un projet Audacity .aup3")
                .add_filter("Projet Audacity", &["aup3"])
                .pick_file()
            else {
                return Ok(AudacityUiIoResult::DialogCancelled);
            };
            validate_audacity_project_path(&path.display().to_string())
                .map(AudacityUiIoResult::ChosenProjectPath)
        });
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn ensure_audacity_path_validation(&mut self, ctx: &egui::Context) {
        let path = self.audacity.project_path.clone();
        if path.is_empty() {
            self.audacity.io.path_validation = None;
            return;
        }
        let validation_is_fresh =
            self.audacity
                .io
                .path_validation
                .as_ref()
                .is_some_and(|validation| {
                    validation.project_id == self.shell.project_id
                        && validation.path == path
                        && Instant::now().saturating_duration_since(validation.checked_at)
                            < Duration::from_secs(5)
                });
        if validation_is_fresh {
            return;
        }
        self.audacity.io.path_validation = None;
        if self.audacity.io.tasks.iter().any(|task| {
            task.kind == AudacityUiIoKind::ValidateProjectPath
                && task.project_id == self.shell.project_id
                && task.project_context_generation == self.audacity.io.project_context_generation
                && task.path.as_deref() == Some(path.as_str())
        }) {
            return;
        }
        let generation = self.audacity.io.next_generation(
            AudacityUiIoKind::ValidateProjectPath,
            &self.shell.project_id,
            Some(&path),
        );
        let task = AudacityUiIoTask {
            generation,
            project_context_generation: self.audacity.io.project_context_generation,
            project_context_key: self.audacity_project_context_key(&self.shell.project_id),
            project_id: self.shell.project_id.clone(),
            kind: AudacityUiIoKind::ValidateProjectPath,
            item_id: Some(path.clone()),
            path: Some(path.clone()),
            receiver: std::sync::mpsc::channel().1,
        };
        self.spawn_audacity_worker("audacity-project-path-check", task, move || {
            validate_audacity_project_path(&path).map(AudacityUiIoResult::ProjectPathValidated)
        });
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    fn poll_audacity_ui_io(&mut self, ctx: &egui::Context) {
        self.audacity.io.repaint_context = Some(ctx.clone());
        let tasks = std::mem::take(&mut self.audacity.io.tasks);
        let mut pending = Vec::new();
        let mut completed = Vec::new();
        for task in tasks {
            match task.receiver.try_recv() {
                Ok(result) => completed.push((task, result)),
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(task),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => completed.push((
                    task,
                    Err(
                        "La tâche Audacity s’est terminée sans transmettre de résultat.".to_owned(),
                    ),
                )),
            }
        }
        self.audacity.io.tasks = pending;
        if !self.audacity.io.tasks.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        for (task, result) in completed {
            if !self.audacity.io.is_current(&task) {
                continue;
            }
            if task.project_id != self.shell.project_id
                || task.project_context_generation != self.audacity.io.project_context_generation
                || task.project_context_key != self.audacity_project_context_key(&task.project_id)
            {
                if task.kind == AudacityUiIoKind::RegisterResult
                    && let Some(run_id) = task.item_id.as_ref() {
                        let message = match result {
                            Ok(AudacityUiIoResult::RegistrationSaved(saved))
                                if saved.project_id == task.project_id
                                    && saved.run_id.as_str() == run_id.as_str() =>
                            {
                                "Résultat enregistré; le contexte a changé avant le rechargement de l’écran. Revenez au projet et réessayez l’inscription pour actualiser l’historique.".to_owned()
                            }
                            Err(error) => error,
                            _ => "La tâche Audacity s’est terminée après un changement de projet/run; réessayez l’inscription dans le projet d’origine.".to_owned(),
                        };
                        self.audacity
                            .io
                            .registration_errors
                            .insert((task.project_id.clone(), run_id.clone()), message);
                    }
                continue;
            }
            if task.kind == AudacityUiIoKind::ValidateProjectPath
                && task.path.as_deref() != Some(self.audacity.project_path.as_str())
            {
                continue;
            }
            match (task.kind, result) {
                (
                    AudacityUiIoKind::ValidateProjectPath,
                    Ok(AudacityUiIoResult::ProjectPathValidated(path)),
                ) => {
                    let input_path = task.path.unwrap_or_default();
                    self.audacity.io.path_validation = Some(AudacityPathValidation {
                        project_id: task.project_id,
                        path: input_path,
                        result: Ok(path),
                        checked_at: Instant::now(),
                    });
                    self.audacity.io.error = None;
                }
                (AudacityUiIoKind::ValidateProjectPath, Err(error)) => {
                    self.audacity.io.path_validation = Some(AudacityPathValidation {
                        project_id: task.project_id,
                        path: task.path.unwrap_or_default(),
                        result: Err(error),
                        checked_at: Instant::now(),
                    });
                }
                (
                    AudacityUiIoKind::ChooseProjectFile,
                    Ok(AudacityUiIoResult::ChosenProjectPath(path)),
                ) => {
                    let chosen_path = path.display().to_string();
                    self.audacity.project_path = chosen_path.clone();
                    self.audacity.project_info = None;
                    self.audacity.link_preflight = None;
                    self.audacity.selected_track_id.clear();
                    self.audacity.capcut_preflight = None;
                    self.audacity.io.path_validation = Some(AudacityPathValidation {
                        project_id: task.project_id,
                        path: chosen_path,
                        result: Ok(path),
                        checked_at: Instant::now(),
                    });
                    self.audacity.io.error = None;
                    self.scripts.plan = None;
                    self.sync_audacity_script_inputs();
                }
                (AudacityUiIoKind::ChooseProjectFile, Ok(AudacityUiIoResult::DialogCancelled)) => {
                    self.audacity.io.error = None;
                }
                (
                    AudacityUiIoKind::RegisterResult,
                    Ok(AudacityUiIoResult::RegistrationSaved(saved)),
                ) => {
                    if saved.project_id != task.project_id
                        || Some(saved.run_id.as_str()) != task.item_id.as_deref()
                    {
                        if let Some(run_id) = task.item_id.as_ref() {
                            self.audacity.io.registration_errors.insert(
                                (task.project_id.clone(), run_id.clone()),
                                "Le résultat Audacity reçu ne correspond pas au projet/run demandé.".to_owned(),
                            );
                        }
                        continue;
                    }
                    self.shell.operations = saved.operations;
                    self.shell.artifacts = saved.artifacts;
                    let result_key = (saved.project_id.clone(), saved.run_id.clone());
                    if saved.operation_status == "completed" {
                        self.audacity.io.retry_registrations.remove(&result_key);
                        self.audacity
                            .io
                            .completed_registrations
                            .insert(result_key.clone());
                        if let Some(error) = saved.operation_error.as_ref() {
                            self.audacity
                                .io
                                .registration_errors
                                .insert(result_key.clone(), error.clone());
                        } else {
                            self.audacity.io.registration_errors.remove(&result_key);
                        }
                        self.shell.notice = Some(format!(
                            "Résultat Audacity inscrit dans Opérations et résultats : {}.",
                            saved.operation_id
                        ));
                    } else {
                        self.audacity.io.registration_errors.insert(
                            result_key,
                            saved.operation_error.unwrap_or_else(|| {
                                format!(
                                    "Le résultat Audacity {} a été enregistré avec le statut {}.",
                                    saved.script_id, saved.operation_status
                                )
                            }),
                        );
                    }
                }
                (AudacityUiIoKind::RegisterResult, Err(error)) => {
                    if let Some(run_id) = task.item_id.as_ref() {
                        self.audacity
                            .io
                            .registration_errors
                            .insert((task.project_id.clone(), run_id.clone()), error);
                    }
                }
                (AudacityUiIoKind::RegisterResult, Ok(_)) => {
                    if let Some(run_id) = task.item_id.as_ref() {
                        self.audacity.io.registration_errors.insert(
                            (task.project_id.clone(), run_id.clone()),
                            "La tâche Audacity a renvoyé un résultat inattendu.".to_owned(),
                        );
                    }
                }
                (_, Err(error)) => self.audacity.io.error = Some(error),
                _ => {
                    self.audacity.io.error =
                        Some("La tâche Audacity a renvoyé un résultat inattendu.".to_owned())
                }
            }
        }
    }
}
