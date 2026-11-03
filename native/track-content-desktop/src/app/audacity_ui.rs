//! Audacity workflow and script result UI.

use super::{
    ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OperationRecord, Path, Read,
    Screen, Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value,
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

fn audacity_stdout_json(run: &Value) -> Result<Option<Value>, String> {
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
    path_validation: Option<AudacityPathValidation>,
    error: Option<String>,
    registration_errors: std::collections::HashMap<(String, String), String>,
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

struct AudacityPathValidation {
    project_id: String,
    path: String,
    result: Result<std::path::PathBuf, String>,
    checked_at: Instant,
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

fn validate_audacity_project_path(path: &str) -> Result<std::path::PathBuf, String> {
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

    fn retry_audacity_result_registration(&mut self, project_id: &str, run_id: &str) {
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

    pub(super) fn audacity_module_screen(&mut self, ui: &mut egui::Ui) {
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request(
                "scripts.history",
                "runs",
                json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}),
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
            self.refresh_operations();
            if self.shell.module_action_id.starts_with("audacity.") {
                self.shell.module_action_id.clear();
                self.scripts.inputs.clear();
                self.scripts.plan = None;
            }
        }
        self.sync_audacity_workflow_from_script_run();
        self.poll_audacity_ui_io(ui.ctx());
        self.ensure_audacity_path_validation(ui.ctx());

        let mut choose_project_file = false;
        let mut action_to_select: Option<String> = None;
        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let active_title = active_project
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let capcut_target_ready = active_project.as_ref().is_some_and(|project| {
            !self.shell.draft_id.is_empty()
                && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        let file_exists = self
            .audacity
            .io
            .path_validation
            .as_ref()
            .is_some_and(|validation| {
                validation.project_id == self.shell.project_id
                    && validation.path == self.audacity.project_path
                    && validation.result.is_ok()
            });
        let file_validation_error = self
            .audacity
            .io
            .path_validation
            .as_ref()
            .filter(|validation| {
                validation.project_id == self.shell.project_id
                    && validation.path == self.audacity.project_path
            })
            .and_then(|validation| validation.result.as_ref().err().cloned());
        let audacity_title = Self::audacity_file_title(&self.audacity.project_path);
        let exact_audacity_title = !audacity_title.is_empty() && audacity_title == active_title;

        ui.heading("Audio · Audacity");
        ui.label("Parcours guidé de la prise Audacity vers une nouvelle piste CapCut, avec états et identifiants repris automatiquement.");
        ui.small("Toutes les commandes restent allowlistées; chaque écriture conserve son précontrôle et son approbation Desktop.");
        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Projet Desktop actif").strong());
            if let Some(project) = &active_project {
                ui.label(format!(
                    "{} · projectId {}",
                    project.title, project.project_id
                ));
                ui.label(format!(
                    "draftId CapCut : {}",
                    project.draft_id.as_deref().unwrap_or("aucune liaison")
                ));
                if project.capcut_title.as_deref() != Some(project.title.as_str()) {
                    ui.colored_label(crate::ui_theme::warning(ui), "Le titre CapCut doit être exactement identique au titre du projet Desktop avant toute écriture.");
                }
            } else {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Sélectionne un projet Desktop avant de lier Audacity.",
                );
            }
            if ui.button("Choisir le projet Desktop…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });

        ui.add_space(8.0);
        let audacity_linked = self
            .audacity
            .link_status
            .as_ref()
            .and_then(|status| status.get("link"))
            .is_some_and(|link| !link.is_null());
        let current_step = if !file_exists || !exact_audacity_title || !audacity_linked {
            0
        } else if self.audacity.selected_run_id.is_empty() {
            1
        } else if self.audacity_selected_run_approved() {
            3
        } else {
            2
        };
        ui.horizontal_wrapped(|ui| {
            let steps = [
                "1 · Projet Audacity et piste",
                "2 · Surveillance et prises",
                "3 · Écoute et décisions",
                "4 · Ajouter à CapCut",
            ];
            for (index, label) in steps.iter().enumerate() {
                if index > 0 {
                    ui.label(egui::RichText::new("›").weak());
                }
                let text = egui::RichText::new(*label);
                let text = if index == current_step {
                    text.strong().color(crate::ui_theme::success(ui))
                } else {
                    text.weak()
                };
                ui.label(text);
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("1 · Projet Audacity et piste").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Choisir un fichier .aup3…").clicked() {
                    choose_project_file = true;
                }
                if ui.button("Contrôler Audacity").clicked() {
                    action_to_select = Some("audacity.health".to_owned());
                }
                if ui.button("Relire la liaison").clicked() {
                    action_to_select = Some("audacity.link-status".to_owned());
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Version de l’adaptateur");
                egui::ComboBox::from_id_salt("audacity-app-version")
                    .selected_text(&self.audacity.app_version)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.audacity.app_version,
                                "3.7.x".to_owned(),
                                "3.7.x",
                            )
                            .changed()
                            || ui
                                .selectable_value(
                                    &mut self.audacity.app_version,
                                    "4.x".to_owned(),
                                    "4.x",
                                )
                                .changed()
                        {
                            self.audacity.project_info = None;
                            self.audacity.link_preflight = None;
                            self.audacity.selected_track_id.clear();
                            self.audacity.capcut_preflight = None;
                            self.scripts.plan = None;
                        }
                    });
            });
            if self.audacity.project_path.is_empty() {
                ui.small("Choisis le .aup3 exact à surveiller. Le fichier ne sera ni déplacé ni renommé.");
            } else {
                ui.monospace(&self.audacity.project_path);
                if let Some(error) = file_validation_error {
                    ui.colored_label(crate::ui_theme::error(ui), &error);
                    if ui.button("Réessayer la vérification du fichier").clicked() {
                        self.audacity.io.path_validation = None;
                    }
                } else if !file_exists {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small("Vérification locale du fichier .aup3…");
                    });
                } else if !exact_audacity_title {
                    ui.colored_label(crate::ui_theme::warning(ui), format!("Liaison bloquée : le nom Audacity « {audacity_title} » doit être exactement « {active_title} ». Renomme le projet explicitement ou choisis le bon fichier."));
                } else {
                    ui.small(format!("Titre exact confirmé : {audacity_title}"));
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        file_exists && exact_audacity_title,
                        egui::Button::new("Lire les pistes et l’empreinte"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.project-info".to_owned());
                }
                if ui
                    .add_enabled(
                        file_exists && exact_audacity_title,
                        egui::Button::new("Précontrôler le lien"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.link-preflight".to_owned());
                }
            });
            if let Some(project_info) = &self.audacity.project_info {
                let tracks = project_info
                    .get("tracks")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                ui.separator();
                ui.label(format!(
                    "{} piste(s) audio trouvée(s) · empreinte {}",
                    tracks.len(),
                    project_info
                        .get("fingerprint")
                        .and_then(Value::as_str)
                        .unwrap_or("indisponible")
                ));
                if tracks.is_empty() {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        "Aucune piste audio sélectionnable n’a été renvoyée par Audacity.",
                    );
                } else {
                    let selected_track = tracks.iter().find(|track| {
                        track.get("trackId").and_then(Value::as_str)
                            == Some(self.audacity.selected_track_id.as_str())
                    });
                    let selected_text = selected_track
                        .and_then(|track| track.get("name"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| "Choisir une piste…".to_owned());
                    egui::ComboBox::from_id_salt("audacity-track-selection")
                        .selected_text(selected_text)
                        .show_ui(ui, |ui| {
                            for track in &tracks {
                                let id = track
                                    .get("trackId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                let name = track
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Piste sans nom");
                                let start = track
                                    .get("startSeconds")
                                    .and_then(Value::as_f64)
                                    .unwrap_or(0.0);
                                let end = track
                                    .get("endSeconds")
                                    .and_then(Value::as_f64)
                                    .unwrap_or(0.0);
                                ui.selectable_value(
                                    &mut self.audacity.selected_track_id,
                                    id.to_owned(),
                                    format!(
                                        "{name} · {}–{} s",
                                        start.round() as u64,
                                        end.round() as u64
                                    ),
                                );
                            }
                        });
                    if self.audacity_link_preflight_matches_current() {
                        ui.small("Précontrôle du fichier prêt. La liaison revalide le fichier, l’empreinte, la piste et le titre avant sauvegarde.");
                    }
                    ui.checkbox(
                        &mut self.audacity.replace_existing,
                        "Remplacer une liaison Audacity existante",
                    );
                    if self.audacity.replace_existing {
                        let current_fingerprint = self
                            .audacity
                            .link_status
                            .as_ref()
                            .and_then(|status| status.pointer("/link/fingerprint"))
                            .and_then(Value::as_str)
                            .unwrap_or("aucune liaison chargée");
                        ui.small(format!(
                            "Empreinte attendue pour le remplacement : {current_fingerprint}"
                        ));
                    }
                    if ui
                        .add_enabled(
                            file_exists
                                && exact_audacity_title
                                && !self.audacity.selected_track_id.is_empty()
                                && self.audacity_link_preflight_matches_current(),
                            egui::Button::new("Lier ce projet et cette piste…"),
                        )
                        .clicked()
                    {
                        action_to_select = Some("audacity.link-save".to_owned());
                    }
                }
            }
            if let Some(link) = self
                .audacity
                .link_status
                .as_ref()
                .and_then(|status| status.get("link"))
                .filter(|link| !link.is_null())
            {
                ui.separator();
                ui.label(egui::RichText::new("Liaison enregistrée").strong());
                ui.small(format!(
                    "{} · piste {} · draftId {}",
                    link.get("projectPath")
                        .and_then(Value::as_str)
                        .unwrap_or("chemin absent"),
                    link.get("selectedTrackName")
                        .and_then(Value::as_str)
                        .unwrap_or("piste inconnue"),
                    link.get("draftId")
                        .and_then(Value::as_str)
                        .unwrap_or("aucun")
                ));
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("2 · Surveillance et prises").strong());
            ui.horizontal_wrapped(|ui| {
                if ui.button("Actualiser l’état et les prises").clicked() {
                    action_to_select = Some("audacity.watch-status".to_owned());
                }
                if ui
                    .add_enabled(
                        self.audacity
                            .link_status
                            .as_ref()
                            .and_then(|status| status.get("link"))
                            .is_some_and(|link| !link.is_null()),
                        egui::Button::new("Démarrer la surveillance…"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.watch-start".to_owned());
                }
                if ui.button("Arrêter la surveillance…").clicked() {
                    action_to_select = Some("audacity.watch-stop".to_owned());
                }
            });
            if let Some(status) = &self.audacity.watch_status {
                let watcher = status.get("watcher").filter(|watcher| !watcher.is_null());
                if let Some(watcher) = watcher {
                    ui.label(format!(
                        "Watcher : {} · état {} · dernière prise {}",
                        if watcher
                            .get("watcherEnabled")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                        {
                            "actif"
                        } else {
                            "arrêté"
                        },
                        watcher
                            .get("state")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu"),
                        watcher
                            .get("lastRunId")
                            .and_then(Value::as_str)
                            .unwrap_or("aucune")
                    ));
                    if let Some(error) = watcher
                        .get("lastError")
                        .and_then(Value::as_str)
                        .filter(|error| !error.is_empty())
                    {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                } else {
                    ui.small(
                        "Aucun watcher persistant n’est encore configuré pour le projet actif.",
                    );
                }
                let watcher_enabled = watcher.is_some_and(|item| {
                    item.get("watcherEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                });
                let service_running = status
                    .get("serviceRunning")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let runs = status
                    .get("runs")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if !runs.is_empty() {
                    let selected_run = runs.iter().find(|run| {
                        run.get("runId").and_then(Value::as_str)
                            == Some(self.audacity.selected_run_id.as_str())
                    });
                    let selected_label = selected_run
                        .map(|run| {
                            format!(
                                "{} · {} · {}",
                                run.get("selectedTrackName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("piste"),
                                run.get("state")
                                    .and_then(Value::as_str)
                                    .unwrap_or("état inconnu"),
                                run.get("startedAt")
                                    .and_then(Value::as_str)
                                    .unwrap_or("date inconnue")
                            )
                        })
                        .unwrap_or_else(|| "Choisir une prise…".to_owned());
                    let mut selected_changed = false;
                    egui::ComboBox::from_id_salt("audacity-run-selection")
                        .selected_text(selected_label)
                        .show_ui(ui, |ui| {
                            for run in &runs {
                                let run_id =
                                    run.get("runId").and_then(Value::as_str).unwrap_or_default();
                                let track = run
                                    .get("selectedTrackName")
                                    .and_then(Value::as_str)
                                    .unwrap_or("piste");
                                let state = run
                                    .get("state")
                                    .and_then(Value::as_str)
                                    .unwrap_or("état inconnu");
                                let started = run
                                    .get("startedAt")
                                    .and_then(Value::as_str)
                                    .unwrap_or("date inconnue");
                                selected_changed |= ui
                                    .selectable_value(
                                        &mut self.audacity.selected_run_id,
                                        run_id.to_owned(),
                                        format!("{track} · {state} · {started}"),
                                    )
                                    .changed();
                            }
                        });
                    if selected_changed {
                        self.audacity.run_files_result = None;
                        self.audacity.variant_profile.clear();
                        self.audacity.approved_variant_profile.clear();
                        self.audacity.audio_approved = false;
                        self.audacity.transcription_approved = false;
                        self.audacity.capcut_preflight = None;
                        self.scripts.plan = None;
                        self.restore_audacity_approval_for_selected_run();
                    }
                    if ui
                        .add_enabled(
                            !self.audacity.selected_run_id.is_empty(),
                            egui::Button::new("Charger les sorties du run"),
                        )
                        .clicked()
                    {
                        action_to_select = Some("audacity.run-files".to_owned());
                    }
                }
                if service_running && watcher_enabled {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.small("Mise à jour automatique de l’état toutes les cinq secondes.");
                    });
                }
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("3 · Écoute et décisions").strong());
            let ready_variants = self
                .audacity_selected_run()
                .and_then(|run| run.get("variants"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|variant| variant.get("state").and_then(Value::as_str) == Some("ready"))
                .filter_map(|variant| {
                    variant
                        .get("profile")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .collect::<Vec<_>>();
            let transcription_complete = self.audacity_selected_transcription_complete();
            let previous_variant = self.audacity.variant_profile.clone();
            ui.horizontal_wrapped(|ui| {
                ui.label("Variante à écouter puis choisir");
                egui::ComboBox::from_id_salt("audacity-variant-selection")
                    .selected_text(if ready_variants.contains(&self.audacity.variant_profile) {
                        self.audacity.variant_profile.as_str()
                    } else {
                        "Choisir une variante prête…"
                    })
                    .show_ui(ui, |ui| {
                        for variant in &ready_variants {
                            ui.selectable_value(
                                &mut self.audacity.variant_profile,
                                variant.clone(),
                                variant.as_str(),
                            );
                        }
                    });
            });
            if ready_variants.is_empty() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Aucune variante n’est encore prête pour cette prise.",
                );
            }
            if self.audacity.variant_profile != previous_variant {
                self.audacity.approved_variant_profile.clear();
                self.audacity.audio_approved = false;
                self.audacity.capcut_preflight = None;
                self.scripts.plan = None;
            }
            ui.checkbox(
                &mut self.audacity.audio_approved,
                "J’ai écouté et j’approuve l’audio de cette variante",
            );
            if transcription_complete {
                ui.checkbox(
                    &mut self.audacity.transcription_approved,
                    "J’approuve séparément la transcription complète",
                );
            } else {
                self.audacity.transcription_approved = false;
                ui.add_enabled(
                    false,
                    egui::Checkbox::new(
                        &mut self.audacity.transcription_approved,
                        "Transcription incomplète : pas d’approbation de texte possible",
                    ),
                );
            }
            if self.audacity_selected_run_approved()
                && self.audacity.approved_variant_profile.is_empty()
                && self.audacity.audio_approved
            {
                ui.colored_label(crate::ui_theme::warning(ui), "Ce run est déjà approuvé, mais Desktop ne retrouve pas la variante de cette décision. Le préflight est bloqué tant que cette information n’est pas disponible.");
            } else if !self.audacity.approved_variant_profile.is_empty()
                && self.audacity.approved_variant_profile == self.audacity.variant_profile
            {
                ui.small("Approbation précédente retrouvée dans Opérations et résultats pour cette prise et cette variante.");
            }
            ui.small("L’approbation transcription n’est transmise que si elle est cochée; l’action conserve en plus la confirmation Desktop avant écriture.");
            if ui
                .add_enabled(
                    !self.audacity.selected_run_id.is_empty()
                        && self.audacity.audio_approved
                        && ready_variants.contains(&self.audacity.variant_profile)
                        && self.audacity_selected_run_awaits_validation(),
                    egui::Button::new("Enregistrer ces décisions…"),
                )
                .clicked()
            {
                action_to_select = Some("audacity.run-approve".to_owned());
            }
            if self.audacity.run_files_result.is_some() {
                ui.small("Les sorties du run restent disponibles ci-dessous, avec écoute séquentielle et comparaison A/B.");
            }
        });

        ui.add_space(8.0);
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("4 · Ajouter à CapCut").strong());
            if !capcut_target_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Préflight bloqué tant que le projet actif n’a pas de draftId CapCut lié et un titre strictement identique.");
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        capcut_target_ready
                            && !self.audacity.selected_run_id.is_empty()
                            && self.audacity_audio_approval_matches_current(),
                        egui::Button::new("Précontrôler l’ajout CapCut"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.capcut-preflight".to_owned());
                }
                if ui
                    .add_enabled(
                        capcut_target_ready
                            && !self.audacity.selected_run_id.is_empty()
                            && self.audacity_audio_approval_matches_current()
                            && self.audacity_capcut_preflight_matches_current(),
                        egui::Button::new("Ajouter à la fin de la timeline…"),
                    )
                    .clicked()
                {
                    action_to_select = Some("audacity.capcut-apply".to_owned());
                }
            });
            if let Some(plan) = &self.audacity.capcut_preflight {
                ui.monospace(serde_json::to_string_pretty(plan).unwrap_or_default());
                ui.small("L’application refait le préflight, écrit uniquement en ajout à la fin, sauvegarde et restaure en cas d’erreur.");
            }
        });

        if let Some(action) = action_to_select {
            self.select_audacity_action(&action);
        }
        if choose_project_file {
            self.start_audacity_project_file_picker(ui.ctx());
        }

        if self.audacity.watch_status.as_ref().is_some_and(|status| {
            status
                .get("serviceRunning")
                .and_then(Value::as_bool)
                .unwrap_or(false)
                && status
                    .pointer("/watcher/watcherEnabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
        }) {
            if Instant::now() >= self.audacity.next_watch_poll {
                self.request_audacity_watch_poll();
            }
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }

        if self.shell.module_action_id.starts_with("audacity.") {
            self.sync_audacity_script_inputs();
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Action guidée sélectionnée").strong());
                self.render_module_action_form(ui, "audio");
            });
        }

        let action_ids = crate::tool_catalog::available_script_ids("audio").to_vec();
        egui::CollapsingHeader::new(format!("Toutes les actions allowlistées · {}", action_ids.len()))
            .id_salt("audacity-all-actions")
            .show(ui, |ui| {
                ui.small("Les treize actions restent disponibles ici. Les paramètres d’identité sont repris du parcours guidé; les deux approbations et l’approbation Desktop restent distinctes.");
                ui.horizontal_wrapped(|ui| {
                    for script_id in action_ids {
                        let title = self.scripts.catalog.iter()
                            .find(|script| script.get("id").and_then(Value::as_str) == Some(script_id))
                            .and_then(|script| script.get("name").and_then(Value::as_str))
                            .unwrap_or(script_id);
                        if ui.selectable_label(self.shell.module_action_id == script_id, title).clicked() {
                            self.select_audacity_action(script_id);
                        }
                    }
                });
            });
        if let Some(error) = &self.audacity.io.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        let result_errors = self
            .audacity
            .io
            .registration_errors
            .iter()
            .filter(|((project_id, _), _)| project_id == &self.shell.project_id)
            .map(|((project_id, run_id), error)| {
                (project_id.clone(), run_id.clone(), error.clone())
            })
            .collect::<Vec<_>>();
        for (project_id, run_id, error) in result_errors {
            ui.colored_label(
                crate::ui_theme::error(ui),
                format!("Résultat Audacity {run_id} : {error}"),
            );
            if self
                .audacity
                .io
                .retry_registrations
                .contains_key(&(project_id.clone(), run_id.clone()))
                && ui
                    .button(format!("Réessayer l’inscription · {run_id}"))
                    .clicked()
            {
                self.retry_audacity_result_registration(&project_id, &run_id);
            }
        }
        if self.audacity.io.tasks.iter().any(|task| {
            task.kind == AudacityUiIoKind::RegisterResult
                && task.project_id == self.shell.project_id
        }) {
            ui.spinner();
            ui.label("Inscription du résultat Audacity en cours…");
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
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
                if task.kind == AudacityUiIoKind::RegisterResult {
                    if let Some(run_id) = task.item_id.as_ref() {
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
