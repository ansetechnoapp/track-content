//! HyperFrames rendering progress and result UI.

use super::{
    ArtifactAction, ArtifactRecord, Database, Digest, Duration, Instant, OperationRecord, PathBuf,
    TrackContentApp, Value, egui, json, local_desktop_artifact_path,
    parse_run_timestamp_ms,
};

const HYPERFRAMES_MAX_RECEIPT_JSON_BYTES: usize = 1024 * 1024;
const HYPERFRAMES_MAX_REPORT_JSON_BYTES: u64 = 4 * 1024 * 1024;
const HYPERFRAMES_MAX_PROGRESS_JSON_BYTES: u64 = 16 * 1024;
const HYPERFRAMES_MAX_VIDEO_ARTIFACT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const HYPERFRAMES_MAX_TOTAL_ARTIFACT_BYTES: u64 =
    HYPERFRAMES_MAX_VIDEO_ARTIFACT_BYTES + HYPERFRAMES_MAX_REPORT_JSON_BYTES;
const HYPERFRAMES_MAX_ARTIFACT_COUNT: usize = 8;

fn find_hyperframes_summary(run: &Value) -> Result<Option<Value>, String> {
    for entry in run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
    {
        let Some(message) = entry.get("message").and_then(Value::as_str) else {
            continue;
        };
        for line in message.lines().rev() {
            let line = line.trim();
            if !line.starts_with('{') {
                continue;
            }
            if line.len() > HYPERFRAMES_MAX_RECEIPT_JSON_BYTES {
                return Err(format!(
                    "La ligne JSON HyperFrames dépasse la limite de {} octets.",
                    HYPERFRAMES_MAX_RECEIPT_JSON_BYTES
                ));
            }
            if let Ok(value) = serde_json::from_str::<Value>(line) {
                return Ok(Some(value));
            }
        }
    }
    Ok(None)
}

fn read_hyperframes_file_bounded(
    mut file: std::fs::File,
    max_bytes: u64,
    expected_size: Option<u64>,
    description: &str,
) -> Result<Vec<u8>, String> {
    use std::io::Read;

    let metadata = file
        .metadata()
        .map_err(|error| format!("Métadonnées de {description} indisponibles : {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{description} doit être un fichier ordinaire."));
    }
    if metadata.len() > max_bytes {
        return Err(format!(
            "{description} dépasse la limite de {max_bytes} octets."
        ));
    }
    if let Some(expected_size) = expected_size {
        if expected_size > max_bytes {
            return Err(format!(
                "La taille déclarée de {description} dépasse la limite de {max_bytes} octets."
            ));
        }
        if metadata.len() != expected_size {
            return Err(format!(
                "La taille de {description} ne correspond pas à la taille déclarée."
            ));
        }
    }

    let initial_capacity = usize::try_from(metadata.len())
        .map_err(|_| format!("Taille de {description} incompatible avec cette plateforme."))?;
    let mut bytes = Vec::with_capacity(initial_capacity);
    let mut reader = file.by_ref().take(max_bytes.saturating_add(1));
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("Lecture de {description} impossible : {error}"))?;
        if count == 0 {
            break;
        }
        let next_len = bytes
            .len()
            .checked_add(count)
            .ok_or_else(|| format!("Taille de {description} invalide."))?;
        if u64::try_from(next_len).map_or(true, |size| size > max_bytes) {
            return Err(format!(
                "{description} dépasse la limite de {max_bytes} octets."
            ));
        }
        if next_len > bytes.capacity() {
            bytes
                .try_reserve_exact(next_len - bytes.len())
                .map_err(|error| {
                    format!("Allocation bornée de {description} impossible : {error}")
                })?;
        }
        bytes.extend_from_slice(&chunk[..count]);
    }
    if expected_size.is_some_and(|expected_size| expected_size != bytes.len() as u64) {
        return Err(format!(
            "La taille de {description} a changé pendant sa lecture."
        ));
    }
    Ok(bytes)
}

fn hyperframes_artifact_byte_limit(kind: &str, mime_type: &str) -> Result<u64, String> {
    match (kind, mime_type) {
        ("video", "video/mp4") => Ok(HYPERFRAMES_MAX_VIDEO_ARTIFACT_BYTES),
        ("report", "application/json") => Ok(HYPERFRAMES_MAX_REPORT_JSON_BYTES),
        _ => Err(format!(
            "Type d’artefact HyperFrames non pris en charge : {kind} ({mime_type})."
        )),
    }
}

fn hash_hyperframes_file_bounded(
    mut file: std::fs::File,
    max_bytes: u64,
    expected_size: u64,
    description: &str,
) -> Result<(String, u64), String> {
    use std::io::Read;

    let metadata = file
        .metadata()
        .map_err(|error| format!("Métadonnées de {description} indisponibles : {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{description} doit être un fichier ordinaire."));
    }
    if expected_size == 0 || expected_size > max_bytes {
        return Err(format!(
            "La taille déclarée de {description} est nulle ou dépasse la limite de {max_bytes} octets."
        ));
    }
    if metadata.len() > max_bytes || metadata.len() != expected_size {
        return Err(format!(
            "La taille de {description} dépasse sa limite ou ne correspond pas à la taille déclarée."
        ));
    }

    let mut reader = file.by_ref().take(max_bytes.saturating_add(1));
    let mut chunk = [0u8; 1024 * 1024];
    let mut total_bytes = 0u64;
    let mut digest = sha2::Sha256::new();
    loop {
        let count = reader
            .read(&mut chunk)
            .map_err(|error| format!("Lecture de {description} impossible : {error}"))?;
        if count == 0 {
            break;
        }
        total_bytes = total_bytes
            .checked_add(count as u64)
            .ok_or_else(|| format!("Taille de {description} invalide."))?;
        if total_bytes > max_bytes {
            return Err(format!(
                "{description} dépasse la limite de {max_bytes} octets."
            ));
        }
        digest.update(&chunk[..count]);
    }
    if total_bytes != expected_size {
        return Err(format!(
            "La taille de {description} a changé pendant sa lecture."
        ));
    }
    Ok((format!("{:x}", digest.finalize()), total_bytes))
}

#[derive(Default)]
pub(super) struct HyperFramesUiIoState {
    next_generation: u64,
    latest_generation: std::collections::HashMap<HyperFramesIoKey, u64>,
    tasks: Vec<HyperFramesUiIoTask>,
    retry_registration: Option<HyperFramesRegistrationRetry>,
    progress_context: Option<(String, String)>,
    progress_error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HyperFramesIoKind {
    RegisterRun,
    ReadProgress,
}

struct HyperFramesUiIoTask {
    generation: u64,
    project_id: String,
    run_id: Option<String>,
    kind: HyperFramesIoKind,
    retry: Option<HyperFramesRetry>,
    receiver: std::sync::mpsc::Receiver<Result<HyperFramesUiIoResult, String>>,
}

enum HyperFramesRetry {
    Registration(Value),
}

struct HyperFramesRegistrationRetry {
    project_id: String,
    run_id: String,
    run: Value,
    error: String,
}

enum HyperFramesUiIoResult {
    RegistrationSaved(HyperFramesRegistrationSaved),
    Progress(Option<Value>),
}

struct HyperFramesRegistrationSaved {
    project_id: String,
    run_id: String,
    script_id: String,
    operation_status: String,
    error: Option<String>,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
    artifact_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct HyperFramesIoKey {
    kind: HyperFramesIoKind,
    project_id: String,
    run_id: Option<String>,
}

impl HyperFramesUiIoState {
    fn next_generation(
        &mut self,
        kind: HyperFramesIoKind,
        project_id: &str,
        run_id: Option<&str>,
    ) -> u64 {
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        self.latest_generation.insert(
            HyperFramesIoKey {
                kind,
                project_id: project_id.to_owned(),
                run_id: run_id.map(str::to_owned),
            },
            self.next_generation,
        );
        self.next_generation
    }

    fn is_current(&self, task: &HyperFramesUiIoTask) -> bool {
        self.latest_generation.get(&HyperFramesIoKey {
            kind: task.kind,
            project_id: task.project_id.clone(),
            run_id: task.run_id.clone(),
        }) == Some(&task.generation)
    }
}

fn persist_hyperframes_run(
    run: &Value,
    known_project_ids: &[String],
) -> Result<HyperFramesRegistrationSaved, String> {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let registration =
        (|| -> Result<(Value, Vec<ArtifactRecord>, String, Option<String>), String> {
            if project_id.is_empty() || !known_project_ids.iter().any(|id| id == &project_id) {
                return Err(
                    "Le projectId HyperFrames n’existe plus dans la bibliothèque Desktop."
                        .to_owned(),
                );
            }
            if run.pointer("/inputs/projectId").and_then(Value::as_str) != Some(project_id.as_str())
            {
                return Err(
                    "Les entrées du run et son projectId de portée ne correspondent pas."
                        .to_owned(),
                );
            }
            let quality = run
                .pointer("/inputs/quality")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !matches!(quality, "preview" | "final") {
                return Err("La qualité dans le reçu HyperFrames est inconnue.".to_owned());
            }
            let summary = find_hyperframes_summary(run)?;
            let mut artifacts = Vec::new();
            let operation_status;
            let output;
            let failure;
            if script_id == "hyperframes.preflight" {
                let Some(summary) = summary else {
                    if matches!(
                        run.get("status").and_then(Value::as_str),
                        Some("failed" | "cancelled")
                    ) {
                        operation_status =
                            if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                                "cancelled"
                            } else {
                                "failed"
                            };
                        output = json!({
                            "scriptId": script_id, "status": operation_status,
                            "logs": run.get("logs").cloned().unwrap_or_else(|| json!([]))
                        });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((output, artifacts, operation_status.to_owned(), failure));
                    }
                    return Err(
                        "Le précontrôle HyperFrames n’a pas produit son rapport JSON v1."
                            .to_owned(),
                    );
                };
                if summary.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-preflight")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality)
                {
                    return Err("Le rapport de précontrôle HyperFrames ne correspond pas au projectId, à la qualité ou au schéma v1.".to_owned());
                }
                let ready = summary
                    .get("ready")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                operation_status = if ready { "completed" } else { "blocked" };
                output = summary;
                failure = if ready {
                    None
                } else {
                    Some(
                        output
                            .get("blockers")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("; "),
                    )
                };
            } else {
                let Some(summary) = summary else {
                    if matches!(
                        run.get("status").and_then(Value::as_str),
                        Some("failed" | "cancelled")
                    ) {
                        operation_status =
                            if run.get("status").and_then(Value::as_str) == Some("cancelled") {
                                "cancelled"
                            } else {
                                "failed"
                            };
                        output = json!({
                            "scriptId": script_id, "status": operation_status,
                            "logs": run.get("logs").cloned().unwrap_or_else(|| json!([]))
                        });
                        failure = run.get("error").and_then(Value::as_str).map(str::to_owned);
                        return Ok((output, artifacts, operation_status.to_owned(), failure));
                    }
                    return Err("Le rendu HyperFrames n’a pas produit son reçu JSON v1.".to_owned());
                };
                if summary.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-cli-receipt")
                    || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || summary.get("quality").and_then(Value::as_str) != Some(quality)
                    || summary.get("status").and_then(Value::as_str) != Some("completed")
                {
                    return Err("Le reçu HyperFrames ne correspond pas au projet, à la qualité ou au statut terminé.".to_owned());
                }
                let report_ref = summary
                    .get("reportPath")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        "Le reçu HyperFrames ne donne pas le rapport Desktop.".to_owned()
                    })?;
                let report_path = local_desktop_artifact_path(report_ref)?;
                let report_size = summary
                    .get("sizeBytes")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        "La taille du rapport HyperFrames est absente du reçu.".to_owned()
                    })?;
                let report_file = std::fs::File::open(&report_path).map_err(|error| {
                    format!("Impossible de lire le rapport HyperFrames : {error}")
                })?;
                let report_bytes = read_hyperframes_file_bounded(
                    report_file,
                    HYPERFRAMES_MAX_REPORT_JSON_BYTES,
                    Some(report_size),
                    "rapport HyperFrames",
                )?;
                let report_sha = format!("{:x}", sha2::Sha256::digest(&report_bytes));
                if report_sha
                    != summary
                        .get("sha256")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                    || report_bytes.len() as u64 != report_size
                {
                    return Err("L’empreinte ou la taille du rapport HyperFrames ne correspond pas au reçu.".to_owned());
                }
                let report: Value = serde_json::from_slice(&report_bytes).map_err(|error| {
                    format!("Le rapport HyperFrames est un JSON invalide : {error}")
                })?;
                if report.get("format").and_then(Value::as_str)
                    != Some("track-content-hyperframes-render")
                    || report.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                    || report.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                    || report.get("quality").and_then(Value::as_str) != Some(quality)
                {
                    return Err("Le rapport complet HyperFrames vise un autre projet, une autre qualité ou un schéma inconnu.".to_owned());
                }
                let receipt_artifacts = summary
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        "Le reçu HyperFrames ne contient pas de liste d’artefacts.".to_owned()
                    })?;
                if receipt_artifacts.len() > HYPERFRAMES_MAX_ARTIFACT_COUNT {
                    return Err(format!(
                        "Le reçu HyperFrames dépasse la limite de {} artefacts.",
                        HYPERFRAMES_MAX_ARTIFACT_COUNT
                    ));
                }
                let mut total_artifact_bytes = 0u64;
                artifacts.reserve(receipt_artifacts.len());
                for (index, item) in receipt_artifacts.iter().enumerate() {
                    let kind = item.get("kind").and_then(Value::as_str).ok_or_else(|| {
                        format!(
                            "Le type de l’artefact HyperFrames {} est absent.",
                            index + 1
                        )
                    })?;
                    let mime_type =
                        item.get("mimeType")
                            .and_then(Value::as_str)
                            .ok_or_else(|| {
                                format!(
                                    "Le format de l’artefact HyperFrames {} est absent.",
                                    index + 1
                                )
                            })?;
                    let byte_limit = hyperframes_artifact_byte_limit(kind, mime_type)?;
                    let expected_size =
                        item.get("sizeBytes")
                            .and_then(Value::as_u64)
                            .ok_or_else(|| {
                                format!(
                                    "La taille de l’artefact HyperFrames {} est absente.",
                                    index + 1
                                )
                            })?;
                    if expected_size == 0 || expected_size > byte_limit {
                        return Err(format!(
                            "L’artefact HyperFrames {} est vide ou dépasse la limite de {} octets.",
                            index + 1,
                            byte_limit
                        ));
                    }
                    total_artifact_bytes = total_artifact_bytes
                        .checked_add(expected_size)
                        .ok_or_else(|| {
                            "La taille cumulée des artefacts HyperFrames est invalide.".to_owned()
                        })?;
                    if total_artifact_bytes > HYPERFRAMES_MAX_TOTAL_ARTIFACT_BYTES {
                        return Err(format!(
                            "Les artefacts HyperFrames dépassent la limite cumulée de {} octets.",
                            HYPERFRAMES_MAX_TOTAL_ARTIFACT_BYTES
                        ));
                    }
                    let storage_ref =
                        item.get("storageRef")
                            .and_then(Value::as_str)
                            .ok_or_else(|| {
                                format!(
                                    "L’artefact HyperFrames {} ne donne aucun chemin.",
                                    index + 1
                                )
                            })?;
                    let file_path = local_desktop_artifact_path(storage_ref)?;
                    let file = std::fs::File::open(&file_path).map_err(|error| {
                        format!("Impossible de vérifier l’artefact HyperFrames : {error}")
                    })?;
                    let (digest, actual_size) = hash_hyperframes_file_bounded(
                        file,
                        byte_limit,
                        expected_size,
                        item.get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("artefact HyperFrames"),
                    )?;
                    if digest
                        != item
                            .get("sha256")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                        || actual_size != expected_size
                    {
                        return Err(format!(
                            "L’empreinte ou la taille de l’artefact {} est invalide.",
                            item.get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("inconnu")
                        ));
                    }
                    artifacts.push(ArtifactRecord {
                        artifact_id: format!("hyperframes-agent-{run_id}-{index}"),
                        project_id: project_id.clone(),
                        tool_id: "hyperframes".to_owned(),
                        kind: kind.to_owned(),
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Résultat HyperFrames")
                            .to_owned(),
                        mime_type: mime_type.to_owned(),
                        storage_ref: file_path.display().to_string(),
                        sha256: digest,
                        prompt: None,
                        metadata: json!({ "quality": quality, "agentRunId": run_id }),
                        created_at_ms,
                        updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
                    });
                }
                operation_status = "completed";
                output = report;
                failure = None;
            }
            Ok((output, artifacts, operation_status.to_owned(), failure))
        })();
    let (output, artifacts, operation_status, failure_message) = match registration {
        Ok((output, artifacts, status, failure)) => (output, artifacts, status, failure),
        Err(error) => (
            json!({
                "scriptId": script_id, "status": "failed",
                "registrationError": error.clone(),
                "logs": run.get("logs").cloned().unwrap_or_else(|| json!([]))
            }),
            Vec::new(),
            "failed".to_owned(),
            Some(error),
        ),
    };
    let error = failure_message.filter(|message| !message.is_empty());
    let operation = OperationRecord {
        operation_id: format!("hyperframes-agent-{run_id}"),
        project_id: project_id.clone(),
        draft_id: None,
        tool_id: "hyperframes".to_owned(),
        status: operation_status.clone(),
        settings: json!({ "scriptId": script_id }),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: output,
        error: error.clone(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let artifact_count = artifacts.len();
    let (operations, all_artifacts) = Database::open()
        .and_then(|mut database| {
            if artifacts.is_empty() {
                database.save_operation_record(&operation)?;
            } else {
                database.save_operation_and_artifacts(&operation, &artifacts)?;
            }
            Ok((
                database.list_operations(&project_id)?,
                database.list_artifacts(&project_id)?,
            ))
        })
        .map_err(|error| {
            format!("Le résultat HyperFrames n’a pas été enregistré dans SQLite : {error}")
        })?;
    Ok(HyperFramesRegistrationSaved {
        project_id,
        run_id: run_id.to_owned(),
        script_id: script_id.to_owned(),
        operation_status,
        error,
        operations,
        artifacts: all_artifacts,
        artifact_count,
    })
}

fn read_hyperframes_progress(project_id: &str, run_id: &str) -> Result<Option<Value>, String> {
    let local_app_data = crate::desktop_data::local_root_os().map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let progress_path = desktop_root
        .join("agent-progress")
        .join("hyperframes")
        .join(format!("{}-{run_id}.json", &project_hash[..24]));
    let metadata = match std::fs::symlink_metadata(&progress_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Impossible de consulter la progression HyperFrames : {error}"
            ));
        }
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Ok(None);
    }
    if metadata.len() > HYPERFRAMES_MAX_PROGRESS_JSON_BYTES {
        return Err(format!(
            "Le JSON de progression HyperFrames dépasse la limite de {} octets.",
            HYPERFRAMES_MAX_PROGRESS_JSON_BYTES
        ));
    }
    let (root, file) = match (desktop_root.canonicalize(), progress_path.canonicalize()) {
        (Ok(root), Ok(file)) => (root, file),
        (Err(error), _) | (_, Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        (Err(error), _) | (_, Err(error)) => {
            return Err(format!(
                "Impossible de vérifier le chemin de progression HyperFrames : {error}"
            ));
        }
    };
    if !file.starts_with(root) {
        return Err(
            "Le fichier de progression HyperFrames se trouve hors du dossier Desktop.".to_owned(),
        );
    }
    let progress_file = match std::fs::File::open(file) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Impossible de lire la progression HyperFrames : {error}"
            ));
        }
    };
    let progress_bytes = read_hyperframes_file_bounded(
        progress_file,
        HYPERFRAMES_MAX_PROGRESS_JSON_BYTES,
        None,
        "progression HyperFrames",
    )?;
    let contents = String::from_utf8(progress_bytes).map_err(|error| {
        format!("La progression HyperFrames n’est pas un UTF-8 valide : {error}")
    })?;
    let Ok(value) = serde_json::from_str::<Value>(&contents) else {
        return Ok(None);
    };
    if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
        && value.get("toolId").and_then(Value::as_str) == Some("hyperframes")
        && value.get("projectId").and_then(Value::as_str) == Some(project_id)
        && value.get("runId").and_then(Value::as_str) == Some(run_id)
    {
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

impl TrackContentApp {
    pub(super) fn process_hyperframes_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(script_id, "hyperframes.preflight" | "hyperframes.render") {
            return;
        }
        if matches!(
            run.get("status").and_then(Value::as_str),
            Some("queued" | "running")
        ) {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run_id.is_empty()
            || project_id.is_empty()
            || self.hyperframes.registered_run_id == run_id
            || self.hyperframes.io.tasks.iter().any(|task| {
                task.kind == HyperFramesIoKind::RegisterRun
                    && task.run_id.as_deref() == Some(run_id)
            })
        {
            return;
        }
        self.hyperframes.registered_run_id = run_id.to_owned();
        self.start_hyperframes_registration(run.clone());
    }

    fn start_hyperframes_registration(&mut self, run: Value) {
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
        let generation = self.hyperframes.io.next_generation(
            HyperFramesIoKind::RegisterRun,
            &project_id,
            Some(&run_id),
        );
        let task = HyperFramesUiIoTask {
            generation,
            project_id,
            run_id: Some(run_id),
            kind: HyperFramesIoKind::RegisterRun,
            retry: Some(HyperFramesRetry::Registration(run.clone())),
            receiver: std::sync::mpsc::channel().1,
        };
        let known_project_ids = self
            .project_catalog
            .projects
            .iter()
            .map(|project| project.project_id.clone())
            .collect::<Vec<_>>();
        self.spawn_hyperframes_worker("hyperframes-register-run", task, move || {
            persist_hyperframes_run(&run, &known_project_ids)
                .map(HyperFramesUiIoResult::RegistrationSaved)
        });
    }

    pub(super) fn refresh_hyperframes_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.as_ref() else {
            return;
        };
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("hyperframes.render")
            || !matches!(status, "queued" | "running")
            || !run_id.starts_with("agent-run-")
            || project_id.is_empty()
            || project_id != self.shell.project_id
        {
            if !matches!(status, "queued" | "running")
                && self
                    .hyperframes
                    .io
                    .progress_context
                    .as_ref()
                    .is_some_and(|(_, progress_run_id)| progress_run_id == run_id)
            {
                self.hyperframes.io.progress_error = None;
            }
            return;
        }
        let context = (project_id.to_owned(), run_id.to_owned());
        if self.hyperframes.io.progress_context.as_ref() != Some(&context) {
            self.hyperframes.io.progress_context = Some(context.clone());
            self.hyperframes.progress = None;
            self.hyperframes.io.progress_error = None;
            self.hyperframes.progress_poll_at = Instant::now();
        }
        if Instant::now() < self.hyperframes.progress_poll_at
            || self.hyperframes.io.tasks.iter().any(|task| {
                task.kind == HyperFramesIoKind::ReadProgress
                    && task.project_id == project_id
                    && task.run_id.as_deref() == Some(run_id)
            })
        {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.hyperframes.progress_poll_at = Instant::now() + Duration::from_millis(400);
        let generation = self.hyperframes.io.next_generation(
            HyperFramesIoKind::ReadProgress,
            &project_id,
            Some(&run_id),
        );
        let project_id = project_id.to_owned();
        let run_id = run_id.to_owned();
        let task = HyperFramesUiIoTask {
            generation,
            project_id: project_id.clone(),
            run_id: Some(run_id.clone()),
            kind: HyperFramesIoKind::ReadProgress,
            retry: None,
            receiver: std::sync::mpsc::channel().1,
        };
        self.spawn_hyperframes_worker("hyperframes-read-progress", task, move || {
            read_hyperframes_progress(&project_id, &run_id).map(HyperFramesUiIoResult::Progress)
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn spawn_hyperframes_worker<F>(
        &mut self,
        name: &'static str,
        mut task: HyperFramesUiIoTask,
        work: F,
    ) where
        F: FnOnce() -> Result<HyperFramesUiIoResult, String> + Send + 'static,
    {
        let (sender, receiver) = std::sync::mpsc::channel();
        task.receiver = receiver;
        match std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let _ = sender.send(work());
            }) {
            Ok(_) => self.hyperframes.io.tasks.push(task),
            Err(error) => self.handle_hyperframes_worker_error(
                task,
                format!("Impossible de démarrer la tâche HyperFrames : {error}"),
            ),
        }
    }

    fn handle_hyperframes_worker_error(&mut self, task: HyperFramesUiIoTask, error: String) {
        match task.retry {
            Some(HyperFramesRetry::Registration(run)) => {
                self.hyperframes.io.retry_registration = Some(HyperFramesRegistrationRetry {
                    project_id: task.project_id.clone(),
                    run_id: task.run_id.clone().unwrap_or_default(),
                    run,
                    error: error.clone(),
                });
            }
            None if task.kind == HyperFramesIoKind::ReadProgress => {
                self.hyperframes.io.progress_error = Some(error.clone());
            }
            None => {}
        }
        let run_matches = task.run_id.as_deref().is_none_or(|run_id| {
            self.scripts.run.as_ref().is_some_and(|run| {
                run.get("runId").and_then(Value::as_str) == Some(run_id)
                    && run.get("projectId").and_then(Value::as_str)
                        == Some(task.project_id.as_str())
            })
        });
        if task.kind != HyperFramesIoKind::ReadProgress
            && task.project_id == self.shell.project_id
            && run_matches
        {
            self.hyperframes.error = Some(error);
        }
    }

    fn retry_hyperframes_registration(&mut self) {
        let Some(retry) = self.hyperframes.io.retry_registration.take() else {
            return;
        };
        if retry.project_id != self.shell.project_id {
            self.hyperframes.io.retry_registration = Some(retry);
            return;
        }
        self.hyperframes.error = None;
        self.start_hyperframes_registration(retry.run);
    }

    pub(super) fn render_hyperframes_status(&mut self, ui: &mut egui::Ui) {
        let has_status = self.hyperframes.error.is_some()
            || self.hyperframes.notice.is_some()
            || self.hyperframes.progress.is_some()
            || self.hyperframes.io.progress_error.is_some()
            || self
                .hyperframes
                .io
                .retry_registration
                .as_ref()
                .is_some_and(|retry| retry.project_id == self.shell.project_id);
        if !has_status {
            return;
        }

        ui.separator();
        ui.label(egui::RichText::new("ÉTAT HYPERFRAMES · STUDIO").small().strong());
        if let Some(notice) = &self.hyperframes.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(error) = &self.hyperframes.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(error) = &self.hyperframes.io.progress_error {
            ui.colored_label(
                crate::ui_theme::error(ui),
                format!("Lecture de la progression impossible : {error}"),
            );
        }
        if let Some(progress) = &self.hyperframes.progress {
            let fraction = progress
                .get("progress")
                .and_then(Value::as_f64)
                .unwrap_or_default()
                .clamp(0.0, 1.0) as f32;
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
            ui.small(format!(
                "{} · {}",
                progress
                    .get("phase")
                    .and_then(Value::as_str)
                    .unwrap_or("Rendu HyperFrames…"),
                progress
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("running")
            ));
        }
        if let Some(retry) = self
            .hyperframes
            .io
            .retry_registration
            .as_ref()
            .filter(|retry| retry.project_id == self.shell.project_id)
        {
            ui.colored_label(crate::ui_theme::error(ui), &retry.error);
            if ui.small_button("Réessayer l’inscription du résultat").clicked() {
                self.retry_hyperframes_registration();
            }
        }
    }

    pub(super) fn poll_hyperframes_ui_io(&mut self, ctx: &egui::Context) {
        let tasks = std::mem::take(&mut self.hyperframes.io.tasks);
        let mut pending = Vec::new();
        let mut completed = Vec::new();
        for task in tasks {
            match task.receiver.try_recv() {
                Ok(result) => completed.push((task, result)),
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(task),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => completed.push((
                    task,
                    Err(
                        "La tâche HyperFrames s’est terminée sans transmettre de résultat."
                            .to_owned(),
                    ),
                )),
            }
        }
        self.hyperframes.io.tasks = pending;
        if !self.hyperframes.io.tasks.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        for (task, result) in completed {
            if !self.hyperframes.io.is_current(&task) {
                continue;
            }
            let project_matches = task.project_id == self.shell.project_id;
            let current_run_matches = task.run_id.as_deref().is_none_or(|run_id| {
                self.scripts.run.as_ref().is_some_and(|run| {
                    run.get("runId").and_then(Value::as_str) == Some(run_id)
                        && run.get("projectId").and_then(Value::as_str)
                            == Some(task.project_id.as_str())
                })
            });
            match result {
                Err(error) => self.handle_hyperframes_worker_error(task, error),
                Ok(HyperFramesUiIoResult::RegistrationSaved(saved)) => {
                    if saved.project_id != task.project_id
                        || saved.run_id != task.run_id.as_deref().unwrap_or_default()
                    {
                        continue;
                    }
                    if self
                        .hyperframes
                        .io
                        .retry_registration
                        .as_ref()
                        .is_some_and(|retry| {
                            retry.project_id == saved.project_id && retry.run_id == saved.run_id
                        })
                    {
                        self.hyperframes.io.retry_registration = None;
                    }
                    if !project_matches {
                        continue;
                    }
                    self.shell.operations = saved.operations;
                    self.shell.artifacts = saved.artifacts;
                    if current_run_matches {
                        self.hyperframes.io.retry_registration = None;
                        self.hyperframes.error = saved.error.clone();
                        self.hyperframes.notice = Some(match saved.operation_status.as_str() {
                            "completed" if saved.script_id == "hyperframes.preflight" => "Précontrôle HyperFrames enregistré dans l’historique.".to_owned(),
                            "completed" => format!("Rendu HyperFrames enregistré : {} artefact(s) vérifié(s).", saved.artifact_count),
                            "blocked" => "Le précontrôle HyperFrames a relevé des blocages; consulte le rapport avant de continuer.".to_owned(),
                            _ => "L’exécution HyperFrames est enregistrée avec son état et son erreur.".to_owned(),
                        });
                        if saved.script_id == "hyperframes.render"
                            && saved.operation_status == "completed"
                        {
                            if let Some(artifact) = self
                                .hyperframes_mp4_artifact_for_run(&saved.project_id, &saved.run_id)
                            {
                                self.start_artifact_job(&artifact, ArtifactAction::Video);
                            }
                        }
                    }
                }
                Ok(HyperFramesUiIoResult::Progress(progress))
                    if project_matches && current_run_matches =>
                {
                    self.hyperframes.progress = progress;
                    self.hyperframes.io.progress_error = None;
                }
                Ok(HyperFramesUiIoResult::Progress(_)) => {}
            }
        }
    }

}
