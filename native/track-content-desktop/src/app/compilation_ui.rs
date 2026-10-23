//! Compilation job controls and compilation result handling.

use super::{
    ArtifactRecord, BTreeMap, Database, Digest, Duration, Instant, OperationRecord, PathBuf,
    Screen, TrackContentApp, Value, builtin_compilation_templates, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, project_tool_artifacts,
};
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

const COMPILATION_MAX_JOB_JSON_BYTES: u64 = 8 * 1024 * 1024;
const COMPILATION_MAX_RECEIPT_JSON_BYTES: u64 = 16 * 1024 * 1024;
const COMPILATION_MAX_REPORT_ARTIFACT_BYTES: u64 = 64 * 1024 * 1024;
const COMPILATION_MAX_ARTIFACTS_PER_RUN: usize = 256;
const COMPILATION_MAX_LOG_RECEIPT_BYTES: usize = 64 * 1024;

fn read_compilation_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "Impossible d’inspecter {label} {} : {error}",
            path.display()
        )
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{label} {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {label} {} : {error}", path.display()))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(max_bytes) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de lire {label} {} : {error}", path.display()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "{label} {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    Ok(bytes)
}

fn hash_compilation_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<(String, u64), String> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "Impossible d’inspecter {label} {} : {error}",
            path.display()
        )
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{label} {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {label} {} : {error}", path.display()))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    let mut total_bytes = 0_u64;
    loop {
        let count = reader
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de lire {label} {} : {error}", path.display()))?;
        if count == 0 {
            break;
        }
        total_bytes += count as u64;
        if total_bytes > max_bytes {
            return Err(format!(
                "{label} {} dépasse la limite de {max_bytes} octets.",
                path.display()
            ));
        }
        hasher.update(&buffer[..count]);
    }
    Ok((format!("{:x}", hasher.finalize()), total_bytes))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CompilationIoKind {
    LoadProject,
    PollJob,
    RegisterRun,
    SaveTemplate,
    RevealPath,
}

#[derive(Clone)]
struct CompilationIoContext {
    id: u64,
    kind: CompilationIoKind,
    project_id: String,
    active_project_id: String,
    project_generation: u64,
    input_signature: String,
    draft_id: String,
}

#[derive(Clone)]
struct CompilationProjectSnapshot {
    project_id: String,
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

#[derive(Clone)]
struct CompilationTemplateSaveRetry {
    template: Value,
    source_signature: String,
}

enum CompilationIoJob {
    LoadProject {
        project_id: String,
    },
    PollJob {
        draft_id: String,
    },
    RegisterRun {
        run: Value,
        project: Option<CompilationProjectSnapshot>,
    },
    SaveTemplate {
        template: Value,
    },
    RevealPath {
        path: PathBuf,
    },
}

enum CompilationIoOutput {
    ProjectLoaded {
        templates: Vec<Value>,
        operations: Vec<OperationRecord>,
        artifacts: Vec<ArtifactRecord>,
    },
    JobPolled(Option<Value>),
    RunRecorded {
        receipt: Option<Value>,
        operation_status: String,
        operation_error: Option<String>,
        operations: Vec<OperationRecord>,
        artifacts: Vec<ArtifactRecord>,
    },
    TemplateSaved(Value),
    PathRevealed,
}

struct CompilationIoRequest {
    context: CompilationIoContext,
    job: CompilationIoJob,
    repaint: Option<egui::Context>,
}

struct CompilationIoReply {
    context: CompilationIoContext,
    result: Result<CompilationIoOutput, String>,
}

pub(super) struct CompilationIoState {
    worker_tx: Option<Sender<CompilationIoRequest>>,
    worker_rx: Option<Receiver<CompilationIoReply>>,
    repaint: Option<egui::Context>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    load_in_flight: Option<CompilationIoContext>,
    load_failed_project_id: Option<String>,
    job_poll_in_flight: Option<CompilationIoContext>,
    run_in_flight: Option<(CompilationIoContext, Value)>,
    run_retry: Option<Value>,
    template_save_in_flight: Option<CompilationIoContext>,
    template_save_pending: Option<CompilationTemplateSaveRetry>,
    reveal_in_flight: Option<CompilationIoContext>,
}

impl Default for CompilationIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            repaint: None,
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            load_in_flight: None,
            load_failed_project_id: None,
            job_poll_in_flight: None,
            run_in_flight: None,
            run_retry: None,
            template_save_in_flight: None,
            template_save_pending: None,
            reveal_in_flight: None,
        }
    }
}

fn execute_compilation_io(
    context: &CompilationIoContext,
    job: CompilationIoJob,
) -> Result<CompilationIoOutput, String> {
    match job {
        CompilationIoJob::LoadProject { project_id } => {
            let mut templates = builtin_compilation_templates();
            let database = Database::open()?;
            if let Some(raw) = database.setting_text("compilation_custom_template")? {
                if let Ok(template) = serde_json::from_str::<Value>(&raw) {
                    if template.get("id").and_then(Value::as_str) == Some("my-compilation") {
                        templates.insert(0, template);
                    }
                }
            }
            let (operations, artifacts) = if project_id.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                (
                    database.list_operations(&project_id)?,
                    database.list_artifacts(&project_id)?,
                )
            };
            Ok(CompilationIoOutput::ProjectLoaded {
                templates,
                operations,
                artifacts,
            })
        }
        CompilationIoJob::PollJob { draft_id } => {
            let local_app_data = crate::desktop_data::local_root_os()
                .map(PathBuf::from)
                .ok_or_else(|| {
                    "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned()
                })?;
            let index_dir = local_app_data
                .join("TrackContent")
                .join("Desktop")
                .join("capcut-compilation")
                .join("jobs")
                .join("latest");
            let project_index =
                format!("{:x}", sha2::Sha256::digest(context.project_id.as_bytes()));
            let index_path = index_dir.join(format!("{project_index}.json"));
            match std::fs::metadata(&index_path) {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return Ok(CompilationIoOutput::JobPolled(None));
                }
                Err(error) => {
                    return Err(format!(
                        "Impossible d’inspecter l’index du job Compilation : {error}"
                    ));
                }
            }
            let bytes = read_compilation_file_limited(
                &index_path,
                COMPILATION_MAX_JOB_JSON_BYTES,
                "fichier JSON de job Compilation",
            )?;
            let candidate = serde_json::from_slice::<Value>(&bytes).map_err(|error| {
                format!(
                    "Le fichier de job Compilation {} n’est pas un JSON valide : {error}",
                    index_path.display()
                )
            })?;
            if candidate.get("projectId").and_then(Value::as_str)
                != Some(context.project_id.as_str())
                || candidate.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
            {
                return Ok(CompilationIoOutput::JobPolled(None));
            }
            Ok(CompilationIoOutput::JobPolled(Some(candidate)))
        }
        CompilationIoJob::RegisterRun { run, project } => {
            register_compilation_run(context, run, project)
        }
        CompilationIoJob::SaveTemplate { template } => {
            let serialized = serde_json::to_string(&template).map_err(|error| {
                format!("Sérialisation du modèle Compilation impossible : {error}")
            })?;
            Database::open()?.set_setting_text("compilation_custom_template", &serialized)?;
            Ok(CompilationIoOutput::TemplateSaved(template))
        }
        CompilationIoJob::RevealPath { path } => std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| CompilationIoOutput::PathRevealed)
            .map_err(|error| {
                format!("Impossible d’ouvrir l’Explorateur sur le brouillon lié : {error}")
            }),
    }
}

fn register_compilation_run(
    _context: &CompilationIoContext,
    run: Value,
    project_snapshot: Option<CompilationProjectSnapshot>,
) -> Result<CompilationIoOutput, String> {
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
        .unwrap_or_default()
        .to_owned();
    let draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if run_id.is_empty() || project_id.is_empty() || draft_id.is_empty() {
        return Err(
            "Le résultat Compilation ne fournit pas un runId, projectId et draftId valides."
                .to_owned(),
        );
    }
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let failure = (|| -> Result<(Option<Value>, Vec<ArtifactRecord>), String> {
        let mut summary = None;
        for entry in run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        {
            let Some(text) = entry.get("message").and_then(Value::as_str) else {
                continue;
            };
            let text = text.trim();
            if text.len() > COMPILATION_MAX_LOG_RECEIPT_BYTES {
                if text.starts_with('{') {
                    return Err(format!(
                        "Le résumé JSON du résultat Compilation dépasse la limite de {COMPILATION_MAX_LOG_RECEIPT_BYTES} octets."
                    ));
                }
                continue;
            }
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                summary = Some(value);
                break;
            }
        }
        let Some(summary) = summary else {
            if status == "failed" || status == "cancelled" {
                return Ok((None, Vec::new()));
            }
            return Err(run
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Le script Compilation n’a pas produit de reçu JSON.")
                .to_owned());
        };
        if summary.get("format").and_then(Value::as_str)
            != Some("track-content-compilation-cli-receipt")
            || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
            || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
            || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
        {
            return Err(
                "Le reçu résumé Compilation ne correspond pas au projectId/draftId actif."
                    .to_owned(),
            );
        }
        let summary_path = summary
            .get("receiptPath")
            .and_then(Value::as_str)
            .ok_or_else(|| "Le reçu Compilation n’indique pas son fichier Desktop.".to_owned())?;
        let receipt_path = local_desktop_artifact_path(summary_path)?;
        let bytes = read_compilation_file_limited(
            &receipt_path,
            COMPILATION_MAX_RECEIPT_JSON_BYTES,
            "reçu JSON Compilation",
        )?;
        let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
        if sha
            != summary
                .get("sha256")
                .and_then(Value::as_str)
                .unwrap_or_default()
            || Some(bytes.len() as u64) != summary.get("sizeBytes").and_then(Value::as_u64)
        {
            return Err("L’empreinte ou la taille du reçu Compilation est invalide.".to_owned());
        }
        let receipt: Value = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Le reçu Compilation n’est pas du JSON valide : {error}"))?;
        if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
            || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
            || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        {
            return Err(
                "Le reçu complet Compilation vise un autre projet ou brouillon.".to_owned(),
            );
        }
        let expected_format = match script_id {
            "capcut.compilation-inspect" => "track-content-compilation-inspect",
            "capcut.compilation-preflight" => "track-content-compilation-preflight",
            "capcut.compilation-run" => "track-content-compilation-run",
            _ => return Err("Commande Compilation inconnue.".to_owned()),
        };
        if receipt.get("format").and_then(Value::as_str) != Some(expected_format) {
            return Err(format!(
                "Le reçu ne respecte pas le contrat attendu ({expected_format})."
            ));
        }
        let expected_title = run
            .pointer("/inputs/projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let project = project_snapshot
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .ok_or_else(|| "Le projet natif Compilation n’existe plus.".to_owned())?;
        if project.draft_id.as_deref() != Some(draft_id.as_str())
            || project.title != expected_title
            || project.capcut_title.as_deref() != Some(expected_title)
        {
            return Err("La liaison CapCut a changé depuis le lancement; le reçu n’est pas enregistré comme résultat actif.".to_owned());
        }
        if script_id == "capcut.compilation-run"
            && receipt.get("status").and_then(Value::as_str) == Some("completed")
        {
            let target = receipt.get("target").ok_or_else(|| {
                "Le résultat Compilation ne confirme pas le brouillon cible.".to_owned()
            })?;
            if target.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || target.get("name").and_then(Value::as_str) != Some(expected_title)
                || receipt.pointer("/audit/sameDraft").and_then(Value::as_bool) != Some(true)
                || receipt
                    .pointer("/audit/existingTracksPreserved")
                    .and_then(Value::as_bool)
                    != Some(true)
                || receipt
                    .pointer("/audit/appendedTrack")
                    .and_then(Value::as_str)
                    != receipt.get("outputTitle").and_then(Value::as_str)
                || receipt
                    .pointer("/audit/mirrorsInSync")
                    .and_then(Value::as_bool)
                    != Some(true)
            {
                return Err("L’ajout Compilation n’a pas passé la vérification du brouillon lié, des pistes existantes et des miroirs.".to_owned());
            }
        }
        let artifact_items = receipt
            .get("artifacts")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if artifact_items.len() > COMPILATION_MAX_ARTIFACTS_PER_RUN {
            return Err(format!(
                "Le reçu Compilation contient {} artefacts; la limite est de {COMPILATION_MAX_ARTIFACTS_PER_RUN}.",
                artifact_items.len()
            ));
        }
        let mut artifacts = Vec::with_capacity(artifact_items.len() + 1);
        for (index, item) in artifact_items.iter().enumerate() {
            let storage_ref = item
                .get("storageRef")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!(
                        "L’artefact Compilation {} ne fournit aucun chemin Desktop.",
                        index + 1
                    )
                })?;
            let path = local_desktop_artifact_path(storage_ref)?;
            let (actual_sha, artifact_size) = hash_compilation_file_limited(
                &path,
                COMPILATION_MAX_REPORT_ARTIFACT_BYTES,
                "rapport JSON Compilation",
            )?;
            if actual_sha
                != item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                || Some(artifact_size) != item.get("sizeBytes").and_then(Value::as_u64)
            {
                return Err(format!(
                    "L’empreinte de l’artefact Compilation {} est invalide.",
                    index + 1
                ));
            }
            artifacts.push(ArtifactRecord {
                artifact_id: format!("compilation-agent-{run_id}-{index}"),
                project_id: project_id.clone(),
                tool_id: "compilation".to_owned(),
                kind: item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("report")
                    .to_owned(),
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Rapport Compilation")
                    .to_owned(),
                mime_type: item
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/json")
                    .to_owned(),
                storage_ref: path.display().to_string(),
                sha256: actual_sha,
                prompt: None,
                metadata: item
                    .get("metadata")
                    .cloned()
                    .unwrap_or_else(|| json!({"agentRunId":run_id})),
                created_at_ms,
                updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
            });
        }
        artifacts.push(ArtifactRecord {
            artifact_id: format!("compilation-agent-{run_id}-receipt"),
            project_id: project_id.clone(),
            tool_id: "compilation".to_owned(),
            kind: "report".to_owned(),
            name: format!("Reçu complet · {script_id}"),
            mime_type: "application/json".to_owned(),
            storage_ref: receipt_path.display().to_string(),
            sha256: sha,
            prompt: None,
            metadata: json!({"scriptId":script_id,"agentRunId":run_id}),
            created_at_ms,
            updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
        });
        Ok((Some(receipt), artifacts))
    })();
    let (receipt, artifacts, failure_message) = match failure {
        Ok((receipt, artifacts)) => (receipt, artifacts, None),
        Err(error) => (None, Vec::new(), Some(error)),
    };
    let receipt_status = receipt
        .as_ref()
        .and_then(|value| value.get("status"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let operation_status = if receipt_status == "blocked" {
        "blocked"
    } else if status == "cancelled" {
        "cancelled"
    } else if status != "completed" || failure_message.is_some() {
        "failed"
    } else {
        "completed"
    };
    let output = receipt.clone().unwrap_or_else(|| {
        json!({
            "scriptId":script_id,"status":operation_status,
            "error":failure_message.as_deref().or_else(|| run.get("error").and_then(Value::as_str)),
            "logs":run.get("logs").cloned().unwrap_or_else(|| json!([])),
        })
    });
    let operation = OperationRecord {
        operation_id: format!("compilation-agent-{run_id}"),
        project_id: project_id.clone(),
        draft_id: Some(draft_id),
        tool_id: "compilation".to_owned(),
        status: operation_status.to_owned(),
        settings: json!({"scriptId":script_id}),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: output,
        error: (operation_status == "failed"
            || operation_status == "blocked"
            || operation_status == "cancelled")
            .then(|| {
                failure_message
                    .clone()
                    .or_else(|| {
                        receipt.as_ref().and_then(|value| {
                            value
                                .get("blockers")
                                .and_then(Value::as_array)
                                .map(|items| {
                                    items
                                        .iter()
                                        .filter_map(Value::as_str)
                                        .collect::<Vec<_>>()
                                        .join("; ")
                                })
                        })
                    })
                    .or_else(|| run.get("error").and_then(Value::as_str).map(str::to_owned))
            })
            .flatten(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let operation_status = operation.status.clone();
    let operation_error = operation.error.clone();
    let mut database = Database::open()?;
    if artifacts.is_empty() {
        database.save_operation_record(&operation)?;
    } else {
        database.save_operation_and_artifacts(&operation, &artifacts)?;
    }
    Ok(CompilationIoOutput::RunRecorded {
        receipt,
        operation_status,
        operation_error,
        operations: database.list_operations(&project_id)?,
        artifacts: database.list_artifacts(&project_id)?,
    })
}

impl TrackContentApp {
    fn ensure_compilation_worker(&mut self) -> Result<(), String> {
        if self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| io.worker_tx.is_some() && io.worker_rx.is_some())
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<CompilationIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<CompilationIoReply>();
        std::thread::Builder::new()
            .name("compilation-persistence".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let context = request.context;
                    let result = execute_compilation_io(&context, request.job);
                    let repaint = request.repaint;
                    if reply_tx
                        .send(CompilationIoReply { context, result })
                        .is_err()
                    {
                        break;
                    }
                    if let Some(repaint) = repaint {
                        repaint.request_repaint();
                    }
                }
            })
            .map_err(|error| format!("Impossible de démarrer le worker Compilation : {error}"))?;
        let io = self
            .compilation
            .io
            .get_or_insert_with(CompilationIoState::default);
        io.worker_tx = Some(request_tx);
        io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn set_compilation_active_context(&mut self, repaint: Option<egui::Context>) -> bool {
        let active_project_id = self.shell.project_id.clone();
        let io = self
            .compilation
            .io
            .get_or_insert_with(CompilationIoState::default);
        let changed = io.active_project_id != active_project_id;
        if changed {
            io.active_project_id = active_project_id;
            io.project_generation = io.project_generation.wrapping_add(1);
            io.load_in_flight = None;
            io.load_failed_project_id = None;
            io.job_poll_in_flight = None;
        }
        if let Some(repaint) = repaint {
            io.repaint = Some(repaint);
        }
        changed
    }

    fn enqueue_compilation_io(
        &mut self,
        kind: CompilationIoKind,
        project_id: String,
        draft_id: String,
        input_signature: String,
        job: CompilationIoJob,
    ) -> Result<CompilationIoContext, String> {
        self.ensure_compilation_worker()?;
        self.set_compilation_active_context(None);
        let io = self
            .compilation
            .io
            .get_or_insert_with(CompilationIoState::default);
        let context = CompilationIoContext {
            id: io.next_id,
            kind,
            project_id,
            active_project_id: io.active_project_id.clone(),
            project_generation: io.project_generation,
            input_signature,
            draft_id,
        };
        io.next_id = io.next_id.wrapping_add(1).max(1);
        let request = CompilationIoRequest {
            context: context.clone(),
            job,
            repaint: io.repaint.clone(),
        };
        let sender = io
            .worker_tx
            .as_ref()
            .cloned()
            .ok_or_else(|| "Le worker Compilation est indisponible.".to_owned())?;
        sender
            .send(request)
            .map_err(|_| "Le worker Compilation s’est arrêté avant la demande.".to_owned())?;
        Ok(context)
    }

    fn compilation_action_inputs(&self) -> Option<BTreeMap<String, String>> {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)?;
        Some(BTreeMap::from([
            ("projectId".to_owned(), project.project_id.clone()),
            (
                "draftId".to_owned(),
                project.draft_id.clone().unwrap_or_default(),
            ),
            ("projectTitle".to_owned(), project.title.clone()),
            (
                "mediaIds".to_owned(),
                serde_json::to_string(&self.compilation.selected_ids)
                    .unwrap_or_else(|_| "[]".to_owned()),
            ),
            ("duration".to_owned(), self.compilation.duration.to_string()),
            (
                "outputTitle".to_owned(),
                self.compilation.output_title.clone(),
            ),
            (
                "templateJson".to_owned(),
                serde_json::to_string(&self.compilation.template)
                    .unwrap_or_else(|_| "{}".to_owned()),
            ),
        ]))
    }

    fn current_compilation_input_signature(&self) -> String {
        self.compilation_action_inputs()
            .and_then(|inputs| serde_json::to_string(&inputs).ok())
            .unwrap_or_default()
    }

    fn sync_compilation_inputs(&mut self, ctx: &egui::Context) {
        let project_changed = self.set_compilation_active_context(Some(ctx.clone()));
        if project_changed {
            self.compilation.loaded_project_id.clear();
            self.compilation.report = None;
            self.compilation.preflight = None;
            self.compilation.job = None;
            self.compilation.job_poll_at = Instant::now();
            self.compilation.selected_ids.clear();
            self.compilation.result = None;
            self.compilation.registered_run_id.clear();
            self.compilation.output_title = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id)
                .map(|_| "Compilation".to_owned())
                .unwrap_or_default();
            self.compilation.templates = builtin_compilation_templates();
            self.compilation.template = self
                .compilation
                .templates
                .first()
                .cloned()
                .unwrap_or(Value::Null);
            self.compilation.duration = 30;
            self.compilation.error = None;
            self.compilation.notice = None;
        }
        if self.shell.project_id.is_empty()
            || self.compilation.loaded_project_id == self.shell.project_id
        {
            return;
        }
        let (loading, failed) = self
            .compilation
            .io
            .as_ref()
            .map(|io| {
                (
                    io.load_in_flight.is_some(),
                    io.load_failed_project_id.as_deref() == Some(self.shell.project_id.as_str()),
                )
            })
            .unwrap_or_default();
        if loading || failed {
            return;
        }
        let project_id = self.shell.project_id.clone();
        match self.enqueue_compilation_io(
            CompilationIoKind::LoadProject,
            project_id.clone(),
            String::new(),
            String::new(),
            CompilationIoJob::LoadProject {
                project_id: project_id.clone(),
            },
        ) {
            Ok(context) => {
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .load_in_flight = Some(context);
                self.compilation.notice = Some(format!(
                    "Chargement des résultats Compilation du projet {project_id}…"
                ));
            }
            Err(error) => {
                self.compilation.error = Some(error);
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .load_failed_project_id = Some(project_id);
            }
        }
    }

    pub(super) fn poll_compilation_job(&mut self, ctx: &egui::Context) {
        self.set_compilation_active_context(Some(ctx.clone()));
        if self.shell.project_id.is_empty()
            || self.compilation.loaded_project_id != self.shell.project_id
            || Instant::now() < self.compilation.job_poll_at
        {
            return;
        }
        if self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| io.job_poll_in_flight.is_some())
        {
            return;
        }
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let draft_id = project
            .and_then(|project| project.draft_id.clone())
            .unwrap_or_default();
        let project_id = self.shell.project_id.clone();
        self.compilation.job_poll_at = Instant::now() + Duration::from_millis(900);
        match self.enqueue_compilation_io(
            CompilationIoKind::PollJob,
            project_id.clone(),
            draft_id.clone(),
            String::new(),
            CompilationIoJob::PollJob { draft_id },
        ) {
            Ok(context) => {
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .job_poll_in_flight = Some(context)
            }
            Err(error) => {
                self.compilation.error =
                    Some(format!("Lecture du job Compilation impossible : {error}"))
            }
        }
    }

    fn poll_compilation_io(&mut self, ctx: &egui::Context) {
        self.set_compilation_active_context(Some(ctx.clone()));
        let mut replies = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = self
            .compilation
            .io
            .as_ref()
            .and_then(|io| io.worker_rx.as_ref())
        {
            loop {
                match receiver.try_recv() {
                    Ok(reply) => replies.push(reply),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for reply in replies {
            self.apply_compilation_io_reply(reply);
        }
        if disconnected {
            if let Some(io) = self.compilation.io.as_mut() {
                io.worker_tx = None;
                io.worker_rx = None;
                io.load_in_flight = None;
                io.job_poll_in_flight = None;
                io.template_save_in_flight = None;
                io.reveal_in_flight = None;
                if let Some((_, run)) = io.run_in_flight.take() {
                    io.run_retry = Some(run);
                }
            }
            self.compilation.error = Some("Le worker Compilation s’est arrêté; les opérations non confirmées peuvent être relancées.".to_owned());
        }
        if self.compilation.io.as_ref().is_some_and(|io| {
            io.load_in_flight.is_some()
                || io.job_poll_in_flight.is_some()
                || io.run_in_flight.is_some()
                || io.template_save_in_flight.is_some()
                || io.reveal_in_flight.is_some()
        }) {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    fn apply_compilation_io_reply(&mut self, reply: CompilationIoReply) {
        let context = reply.context;
        let matching_run = self
            .compilation
            .io
            .as_ref()
            .and_then(|io| io.run_in_flight.as_ref())
            .filter(|(active, _)| active.id == context.id)
            .map(|(_, run)| run.clone());
        let matches_request = self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| match context.kind {
                CompilationIoKind::LoadProject => io
                    .load_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id),
                CompilationIoKind::PollJob => io
                    .job_poll_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id),
                CompilationIoKind::RegisterRun => io
                    .run_in_flight
                    .as_ref()
                    .is_some_and(|(active, _)| active.id == context.id),
                CompilationIoKind::SaveTemplate => io
                    .template_save_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id),
                CompilationIoKind::RevealPath => io
                    .reveal_in_flight
                    .as_ref()
                    .is_some_and(|active| active.id == context.id),
            });
        if !matches_request {
            return;
        }
        match context.kind {
            CompilationIoKind::LoadProject => {
                self.compilation.io.as_mut().unwrap().load_in_flight = None
            }
            CompilationIoKind::PollJob => {
                self.compilation.io.as_mut().unwrap().job_poll_in_flight = None
            }
            CompilationIoKind::RegisterRun => {
                self.compilation.io.as_mut().unwrap().run_in_flight = None
            }
            CompilationIoKind::SaveTemplate => {
                self.compilation
                    .io
                    .as_mut()
                    .unwrap()
                    .template_save_in_flight = None
            }
            CompilationIoKind::RevealPath => {
                self.compilation.io.as_mut().unwrap().reveal_in_flight = None
            }
        }
        let is_current_project = context.active_project_id == self.shell.project_id
            && context.project_id == self.shell.project_id
            && self
                .compilation
                .io
                .as_ref()
                .is_some_and(|io| io.project_generation == context.project_generation);
        let is_current_inputs = match context.kind {
            CompilationIoKind::RegisterRun => {
                context.input_signature == self.current_compilation_input_signature()
            }
            CompilationIoKind::SaveTemplate => {
                context.input_signature
                    == serde_json::to_string(&self.compilation.template).unwrap_or_default()
            }
            CompilationIoKind::RevealPath => self
                .compilation
                .result
                .as_ref()
                .and_then(|result| result.pointer("/target/projectPath"))
                .and_then(Value::as_str)
                .is_some_and(|path| path == context.input_signature),
            CompilationIoKind::LoadProject | CompilationIoKind::PollJob => true,
        };
        match reply.result {
            Ok(CompilationIoOutput::ProjectLoaded {
                templates,
                operations,
                artifacts,
            }) if context.kind == CompilationIoKind::LoadProject => {
                if !is_current_project {
                    return;
                }
                self.compilation.templates = templates;
                self.compilation.template = self
                    .compilation
                    .templates
                    .first()
                    .cloned()
                    .unwrap_or(Value::Null);
                self.compilation.loaded_project_id = context.project_id;
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
                self.compilation.error = None;
                self.compilation.notice = None;
            }
            Ok(CompilationIoOutput::JobPolled(job))
                if context.kind == CompilationIoKind::PollJob =>
            {
                if is_current_project
                    && context.draft_id
                        == self
                            .project_catalog
                            .projects
                            .iter()
                            .find(|project| project.project_id == context.project_id)
                            .and_then(|project| project.draft_id.clone())
                            .unwrap_or_default()
                {
                    self.compilation.job = job;
                    self.compilation.error = None;
                }
            }
            Ok(CompilationIoOutput::TemplateSaved(template))
                if context.kind == CompilationIoKind::SaveTemplate =>
            {
                if let Some(io) = self.compilation.io.as_mut() {
                    io.template_save_pending = None;
                }
                if !is_current_project {
                    return;
                }
                self.compilation.templates.retain(|item| {
                    item.get("id").and_then(Value::as_str) != Some("my-compilation")
                });
                self.compilation.templates.insert(0, template.clone());
                if is_current_inputs {
                    self.compilation.template = template;
                }
                self.compilation.error = None;
                self.compilation.notice = Some(if is_current_inputs {
                    "Modèle personnalisé enregistré sur cet ordinateur.".to_owned()
                } else {
                    "La version précédente du modèle a été enregistrée; tes modifications plus récentes sont conservées. Enregistre-les pour les rendre persistantes.".to_owned()
                });
            }
            Ok(CompilationIoOutput::PathRevealed)
                if context.kind == CompilationIoKind::RevealPath =>
            {
                if is_current_project && is_current_inputs {
                    self.compilation.error = None;
                }
            }
            Ok(CompilationIoOutput::RunRecorded {
                receipt,
                operation_status,
                operation_error,
                operations,
                artifacts,
            }) if context.kind == CompilationIoKind::RegisterRun => {
                let run = matching_run;
                let run_id = run
                    .as_ref()
                    .and_then(|run| run.get("runId").and_then(Value::as_str))
                    .unwrap_or_default()
                    .to_owned();
                self.compilation.registered_run_id = run_id;
                if let Some(io) = self.compilation.io.as_mut() {
                    io.run_retry = None;
                }
                if !is_current_project || !is_current_inputs {
                    return;
                }
                self.shell.operations = operations;
                self.shell.artifacts = artifacts;
                let Some(receipt) = receipt else {
                    self.compilation.error = operation_error
                        .or_else(|| {
                            run.as_ref().and_then(|run| {
                                run.get("error").and_then(Value::as_str).map(str::to_owned)
                            })
                        })
                        .or_else(|| {
                            Some(
                                "Le script Compilation n’a pas produit de reçu exploitable."
                                    .to_owned(),
                            )
                        });
                    self.compilation.notice = None;
                    return;
                };
                let script_id = run
                    .as_ref()
                    .and_then(|run| run.get("scriptId").and_then(Value::as_str))
                    .unwrap_or_default();
                let receipt_status = receipt
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match script_id {
                    "capcut.compilation-inspect" => {
                        self.compilation.report = receipt.get("report").cloned();
                        self.compilation.preflight = None;
                        if let Some(media) =
                            receipt.pointer("/report/media").and_then(Value::as_array)
                        {
                            self.compilation.selected_ids = media
                                .iter()
                                .filter(|item| {
                                    item.get("available").and_then(Value::as_bool) == Some(true)
                                        && item.get("readable").and_then(Value::as_bool)
                                            == Some(true)
                                        && item
                                            .get("occurrences")
                                            .and_then(Value::as_array)
                                            .is_some_and(|items| {
                                                items.iter().any(|occurrence| {
                                                    occurrence
                                                        .get("visible")
                                                        .and_then(Value::as_bool)
                                                        != Some(false)
                                                        && occurrence
                                                            .get("sourceDuration")
                                                            .and_then(Value::as_f64)
                                                            .unwrap_or(0.0)
                                                            > 0.0
                                                })
                                            })
                                })
                                .filter_map(|item| {
                                    item.get("mediaId")
                                        .and_then(Value::as_str)
                                        .map(str::to_owned)
                                })
                                .collect();
                        }
                        self.compilation.notice = Some("Inspection CapCut enregistrée. Vérifie les sources puis précontrôle la sélection.".to_owned());
                    }
                    "capcut.compilation-preflight" => {
                        self.compilation.preflight = Some(receipt.clone());
                        self.compilation.notice = Some(if receipt_status == "ready" {
                            "Précontrôle prêt. Confirme ensuite l’ajout au brouillon lié."
                                .to_owned()
                        } else {
                            "Le précontrôle a détecté des blocages; corrige-les puis relance-le."
                                .to_owned()
                        });
                    }
                    "capcut.compilation-run" if receipt_status == "completed" => {
                        self.compilation.result = Some(receipt.clone());
                        self.compilation.notice = Some("La piste de compilation a été ajoutée au brouillon CapCut lié; les pistes existantes sont préservées.".to_owned());
                    }
                    _ => {
                        self.compilation.notice =
                            Some("Résultat Compilation enregistré dans l’historique.".to_owned());
                    }
                }
                self.compilation.error =
                    if operation_status == "failed" || operation_status == "cancelled" {
                        operation_error
                    } else {
                        None
                    };
            }
            Err(error) => match context.kind {
                CompilationIoKind::LoadProject => {
                    if is_current_project {
                        if let Some(io) = self.compilation.io.as_mut() {
                            io.load_failed_project_id = Some(context.project_id);
                        }
                        self.compilation.error = Some(format!(
                            "Chargement des données Compilation impossible : {error}"
                        ));
                    }
                }
                CompilationIoKind::PollJob => {
                    if is_current_project {
                        self.compilation.error =
                            Some(format!("Lecture du job Compilation impossible : {error}"));
                    }
                }
                CompilationIoKind::RegisterRun => {
                    if is_current_project && is_current_inputs {
                        self.compilation.error = Some(format!(
                            "Le résultat Compilation n’a pas été enregistré dans SQLite : {error}. Réessaie l’inscription."
                        ));
                    }
                }
                CompilationIoKind::SaveTemplate => {
                    if is_current_project {
                        self.compilation.error = Some(format!(
                            "Le modèle n’a pas été enregistré : {error}. Réessaie depuis le panneau du modèle."
                        ));
                    }
                }
                CompilationIoKind::RevealPath => {
                    if is_current_project && is_current_inputs {
                        self.compilation.error = Some(error);
                    }
                }
            },
            Ok(_) => {}
        }
    }

    fn retry_compilation_load(&mut self) {
        if let Some(io) = self.compilation.io.as_mut() {
            io.load_failed_project_id = None;
        }
        self.compilation.error = None;
    }

    fn retry_compilation_run(&mut self) {
        let run = self
            .compilation
            .io
            .as_mut()
            .and_then(|io| io.run_retry.take());
        if let Some(run) = run {
            self.enqueue_compilation_run(run);
        }
    }

    fn enqueue_compilation_run(&mut self, run: Value) {
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty() || project_id.is_empty() {
            self.compilation.error = Some(
                "Impossible d’enregistrer le résultat Compilation : runId ou projectId absent."
                    .to_owned(),
            );
            return;
        }
        if self.compilation.registered_run_id == run_id {
            return;
        }
        if self
            .compilation
            .io
            .as_ref()
            .and_then(|io| io.run_in_flight.as_ref())
            .is_some_and(|(_, pending)| {
                pending.get("runId").and_then(Value::as_str) == Some(run_id.as_str())
            })
        {
            return;
        }
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let input_signature =
            serde_json::to_string(run.get("inputs").unwrap_or(&Value::Null)).unwrap_or_default();
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| CompilationProjectSnapshot {
                project_id: project.project_id.clone(),
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        match self.enqueue_compilation_io(
            CompilationIoKind::RegisterRun,
            project_id.clone(),
            draft_id,
            input_signature,
            CompilationIoJob::RegisterRun {
                run: run.clone(),
                project,
            },
        ) {
            Ok(context) => {
                let io = self
                    .compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default);
                io.run_retry = Some(run.clone());
                io.run_in_flight = Some((context, run));
                self.compilation.error = None;
                self.compilation.notice = Some("Vérification du reçu et enregistrement du résultat Compilation en arrière-plan…".to_owned());
            }
            Err(error) => {
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .run_retry = Some(run);
                self.compilation.error = Some(error);
            }
        }
    }

    fn retry_compilation_template_save(&mut self) {
        let pending = self
            .compilation
            .io
            .as_ref()
            .and_then(|io| io.template_save_pending.clone());
        if let Some(pending) = pending {
            self.enqueue_compilation_template_save(pending.template, pending.source_signature);
        }
    }

    fn queue_compilation_template_save(&mut self, template: Value, source_template: Value) {
        let source_signature = serde_json::to_string(&source_template).unwrap_or_default();
        self.enqueue_compilation_template_save(template, source_signature);
    }

    fn enqueue_compilation_template_save(&mut self, template: Value, source_signature: String) {
        if self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| io.template_save_in_flight.is_some())
        {
            return;
        }
        let project_id = self.shell.project_id.clone();
        match self.enqueue_compilation_io(
            CompilationIoKind::SaveTemplate,
            project_id,
            String::new(),
            source_signature.clone(),
            CompilationIoJob::SaveTemplate {
                template: template.clone(),
            },
        ) {
            Ok(context) => {
                let io = self
                    .compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default);
                io.template_save_in_flight = Some(context);
                io.template_save_pending = Some(CompilationTemplateSaveRetry {
                    template,
                    source_signature: source_signature.clone(),
                });
                self.compilation.error = None;
                self.compilation.notice =
                    Some("Enregistrement du modèle personnalisé en arrière-plan…".to_owned());
            }
            Err(error) => {
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .template_save_pending = Some(CompilationTemplateSaveRetry {
                    template,
                    source_signature: source_signature.clone(),
                });
                self.compilation.error = Some(error);
            }
        }
    }

    fn queue_compilation_reveal(&mut self, path: PathBuf) {
        if self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| io.reveal_in_flight.is_some())
        {
            return;
        }
        let project_id = self.shell.project_id.clone();
        let path_signature = path.to_string_lossy().into_owned();
        match self.enqueue_compilation_io(
            CompilationIoKind::RevealPath,
            project_id,
            String::new(),
            path_signature,
            CompilationIoJob::RevealPath { path },
        ) {
            Ok(context) => {
                self.compilation
                    .io
                    .get_or_insert_with(CompilationIoState::default)
                    .reveal_in_flight = Some(context)
            }
            Err(error) => self.compilation.error = Some(error),
        }
    }

    fn start_compilation_action(&mut self, action: &str) {
        if self.compilation.loaded_project_id != self.shell.project_id {
            self.compilation.error = Some("Attends le chargement des données du projet avant de lancer une action Compilation.".to_owned());
            return;
        }
        if self.scripts.run.as_ref().is_some_and(|run| {
            run.get("scriptId")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with("capcut.compilation-"))
                && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
        }) {
            self.compilation.error = Some("Une action Compilation est en cours; attends son résultat ou annule-la dans le panneau du script.".to_owned());
            return;
        }
        let script_id = match action {
            "inspect" => "capcut.compilation-inspect",
            "preflight" => "capcut.compilation-preflight",
            "run" => "capcut.compilation-run",
            _ => {
                self.compilation.error = Some("Action Compilation inconnue.".to_owned());
                return;
            }
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            self.compilation.error =
                Some("Choisis un projet natif avant d’inspecter CapCut.".to_owned());
            return;
        };
        let draft_id = project.draft_id.clone().unwrap_or_default();
        if draft_id.is_empty() || project.capcut_title.as_deref() != Some(project.title.as_str()) {
            self.compilation.error = Some(
                "L’action exige un brouillon lié unique et un titre Studio/CapCut identique."
                    .to_owned(),
            );
            return;
        }
        if action == "run" && !self.compilation_preflight_matches_current() {
            self.compilation.error = Some("Relance le précontrôle après la dernière modification avant d’ajouter la piste au brouillon lié.".to_owned());
            return;
        }
        let Some(values) = self.compilation_action_inputs() else {
            self.compilation.error = Some(
                "Les paramètres Compilation ne correspondent plus au projet actif.".to_owned(),
            );
            return;
        };
        if values.get("draftId").map(String::as_str) != Some(draft_id.as_str()) {
            self.compilation.error = Some(
                "Le draftId du projet a changé; recharge les données avant de continuer."
                    .to_owned(),
            );
            return;
        }
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.inputs = values.clone();
        self.scripts.plan = None;
        self.scripts.run = None;
        self.compilation.error = None;
        if action != "run" {
            self.compilation.preflight = None;
        }
        self.compilation.notice = Some(match action {
            "inspect" => "Préparation de l’inspection CapCut…".to_owned(),
            "preflight" => "Préparation du précontrôle Compilation…".to_owned(),
            _ => "Préparation de l’ajout au brouillon CapCut lié…".to_owned(),
        });
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": values }),
        );
    }

    pub(super) fn compilation_preflight_matches_current(&self) -> bool {
        let Some(preflight) = &self.compilation.preflight else {
            return false;
        };
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
        else {
            return false;
        };
        preflight.get("status").and_then(Value::as_str) == Some("ready")
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("duration").and_then(Value::as_u64)
                == Some(self.compilation.duration as u64)
            && preflight.get("outputTitle").and_then(Value::as_str)
                == Some(self.compilation.output_title.as_str())
            && preflight.get("template") == Some(&self.compilation.template)
            && preflight
                .get("mediaIds")
                .and_then(Value::as_array)
                .is_some_and(|ids| {
                    ids.iter().filter_map(Value::as_str).eq(self
                        .compilation
                        .selected_ids
                        .iter()
                        .map(String::as_str))
                })
    }

    pub(super) fn process_compilation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.compilation-") || matches!(status, "queued" | "running") {
            return;
        }
        self.enqueue_compilation_run(run.clone());
    }
    pub(super) fn compilation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_compilation_io(ui.ctx());
        self.sync_compilation_inputs(ui.ctx());
        self.poll_compilation_job(ui.ctx());
        if !self.shell.project_id.is_empty()
            && self.compilation.loaded_project_id != self.shell.project_id
        {
            ui.heading("Compilation rapide");
            if let Some(error) = &self.compilation.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            let load_failed = self.compilation.io.as_ref().is_some_and(|io| {
                io.load_failed_project_id.as_deref() == Some(self.shell.project_id.as_str())
            });
            if load_failed {
                if ui.button("Réessayer le chargement Compilation").clicked() {
                    self.retry_compilation_load();
                }
            } else {
                ui.spinner();
                ui.label("Chargement des modèles, opérations et résultats du projet…");
            }
            return;
        }
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("ATELIER · CAPCUT")
                        .size(10.0)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                );
                ui.heading("Compilation rapide");
                ui.label(
                    egui::RichText::new(
                        "Compose une piste à partir des plans visibles du brouillon lié.",
                    )
                    .color(ui.visuals().weak_text_color()),
                );
            });
        });
        ui.add_space(10.0);
        let project_context = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                let draft_id = project.draft_id.clone().unwrap_or_default();
                let can_inspect = !draft_id.is_empty()
                    && project.capcut_title.as_deref() == Some(project.title.as_str());
                (
                    project.project_id.clone(),
                    draft_id,
                    project.title.clone(),
                    project
                        .capcut_title
                        .clone()
                        .unwrap_or_else(|| "—".to_owned()),
                    can_inspect,
                )
            });
        let can_inspect = project_context.as_ref().is_some_and(|context| context.4);
        if let Some((project_id, draft_id, title, capcut_title, _)) = &project_context {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("PROJET ACTIF")
                                .size(10.0)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        ui.label(egui::RichText::new(title).size(19.0).strong());
                        ui.small(format!("projectId · {project_id}"));
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("LIAISON CAPCUT")
                                .size(10.0)
                                .strong()
                                .color(if can_inspect {
                                    crate::ui_theme::success(ui)
                                } else {
                                    crate::ui_theme::warning(ui)
                                }),
                        );
                        ui.label(if draft_id.is_empty() {
                            "Aucun brouillon lié"
                        } else {
                            "Brouillon CapCut lié"
                        });
                        ui.small(format!(
                            "draftId · {}",
                            if draft_id.is_empty() {
                                "aucun"
                            } else {
                                draft_id
                            }
                        ));
                        ui.small(format!("Titre Studio · {title}"));
                        ui.small(format!("Titre CapCut · {capcut_title}"));
                    });
                });
                if !can_inspect {
                    ui.add_space(8.0);
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        "La compilation exige un draftId non vide et un titre CapCut identique.",
                    );
                    if ui.button("Vérifier la liaison dans Projets…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                }
            });
        } else {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.set_min_height(255.0);
                let wide = ui.available_width() >= 900.0;
                if wide {
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui.label(
                                egui::RichText::new("CONTEXTE REQUIS")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::warning(ui)),
                            );
                            ui.add_space(6.0);
                            ui.heading("Projet et brouillon requis");
                            ui.label(
                                "Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.",
                            );
                            ui.add_space(16.0);
                            if ui.button("Choisir un projet natif…").clicked() {
                                self.shell.screen = Screen::Projects;
                            }
                        });
                        columns[1].vertical(|ui| {
                            ui.label(
                                egui::RichText::new("LIAISON NÉCESSAIRE")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.strong("Projet natif");
                            ui.weak("Brouillon CapCut lié");
                            ui.weak("Titres Studio et CapCut identiques");
                            ui.add_space(12.0);
                            ui.small(
                                "Les commandes d’inspection restent désactivées tant que cette liaison n’est pas vérifiée.",
                            );
                        });
                    });
                } else {
                    ui.label(
                        egui::RichText::new("CONTEXTE REQUIS")
                            .size(10.0)
                            .strong()
                            .color(crate::ui_theme::warning(ui)),
                    );
                    ui.heading("Projet et brouillon requis");
                    ui.label(
                        "Inspecte un brouillon CapCut lié à un projet natif avant de choisir les plans ou de lancer la compilation.",
                    );
                    if ui.button("Choisir un projet natif…").clicked() {
                        self.shell.screen = Screen::Projects;
                    }
                    ui.separator();
                    ui.label(
                        "Liaison nécessaire · projet natif, brouillon lié, titres identiques.",
                    );
                }
            });
        }

        if self.compilation.report.is_none() {
            ui.add_space(10.0);
            if project_context.is_some() {
                if ui.available_width() >= 900.0 {
                    ui.columns(2, |columns| {
                        crate::ui_theme::workspace_panel(&mut columns[0], |ui| {
                            ui.set_min_height(245.0);
                            ui.label(
                                egui::RichText::new("01 · INSPECTION CAPCUT")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.heading("Brouillon lié");
                            ui.label(
                                "L’inspection est en lecture seule. Elle charge l’inventaire du brouillon CapCut associé.",
                            );
                            ui.add_space(16.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        can_inspect,
                                        egui::Button::new("Inspecter le draft et ses médias"),
                                    )
                                    .clicked()
                                {
                                    self.start_compilation_action("inspect");
                                }
                                if ui
                                    .add_enabled(
                                        false,
                                        egui::Button::new("Actualiser l’inspection"),
                                    )
                                    .clicked()
                                {
                                    self.start_compilation_action("inspect");
                                }
                            });
                            if !can_inspect {
                                ui.add_space(10.0);
                                ui.colored_label(
                                    crate::ui_theme::warning(ui),
                                    "Vérifie le draftId et l’égalité exacte des titres dans Projets.",
                                );
                            } else {
                                ui.add_space(8.0);
                                ui.small("L’actualisation devient disponible après réception d’un premier rapport.");
                            }
                        });
                        crate::ui_theme::workspace_panel(&mut columns[1], |ui| {
                            ui.set_min_height(245.0);
                            ui.label(
                                egui::RichText::new("02 · INVENTAIRE")
                                    .size(10.0)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.add_space(8.0);
                            ui.heading("CapCut · lecture seule");
                            ui.separator();
                            ui.add_space(16.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("▤").size(26.0));
                                ui.vertical(|ui| {
                                    ui.strong("Aucun rapport chargé");
                                    ui.small("L’inventaire apparaîtra après une inspection réelle.");
                                });
                            });
                            ui.add_space(18.0);
                            ui.small("Les commandes de sélection, de modèle et de précontrôle apparaîtront avec le rapport.");
                        });
                    });
                } else {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(egui::RichText::new("01 · INSPECTION CAPCUT").strong());
                        ui.heading("Brouillon lié");
                        ui.label("L’inspection est en lecture seule. Elle charge l’inventaire du brouillon CapCut associé.");
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    can_inspect,
                                    egui::Button::new("Inspecter le draft et ses médias"),
                                )
                                .clicked()
                            {
                                self.start_compilation_action("inspect");
                            }
                            ui.add_enabled(false, egui::Button::new("Actualiser l’inspection"));
                        });
                    });
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(egui::RichText::new("02 · INVENTAIRE").strong());
                        ui.heading("CapCut · lecture seule");
                        ui.strong("Aucun rapport chargé");
                        ui.small("L’inventaire apparaîtra après une inspection réelle.");
                    });
                }
            } else {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(egui::RichText::new("INSPECTION").strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(
                            false,
                            egui::Button::new("Inspecter le draft et ses médias"),
                        );
                        ui.add_enabled(false, egui::Button::new("Actualiser l’inspection"));
                        ui.weak("Liaison CapCut exacte requise pour activer l’inspection.");
                    });
                });
            }
        } else {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        can_inspect,
                        egui::Button::new("Inspecter le draft et ses médias"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("inspect");
                }
                if ui
                    .add_enabled(can_inspect, egui::Button::new("Actualiser l’inspection"))
                    .clicked()
                {
                    self.start_compilation_action("inspect");
                }
            });
        }

        if let Some(report) = self.compilation.report.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Inventaire CapCut · lecture seule").strong());
                ui.label(format!(
                    "{} · {} · {:.2} s · {} fps · {}×{}",
                    report
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("Projet CapCut"),
                    report
                        .get("draftId")
                        .and_then(Value::as_str)
                        .unwrap_or("draftId absent"),
                    report
                        .get("duration")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                    report.get("fps").and_then(Value::as_f64).unwrap_or(30.0),
                    report.get("width").and_then(Value::as_u64).unwrap_or(0),
                    report.get("height").and_then(Value::as_u64).unwrap_or(0)
                ));
                let media: Vec<Value> = report
                    .get("media")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let available_count = media
                    .iter()
                    .filter(|item| {
                        item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                            && item
                                .get("occurrences")
                                .and_then(Value::as_array)
                                .is_some_and(|occurrences| {
                                    occurrences.iter().any(|occurrence| {
                                        occurrence.get("visible").and_then(Value::as_bool)
                                            != Some(false)
                                            && occurrence
                                                .get("sourceDuration")
                                                .and_then(Value::as_f64)
                                                .unwrap_or(0.0)
                                                > 0.0
                                    })
                                })
                    })
                    .count();
                ui.label(format!("{available_count} vidéo(s) lisible(s) avec portions visibles · la sélection est explicite."));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.compilation.selected_ids = media
                            .iter()
                            .filter(|item| {
                                item.get("available").and_then(Value::as_bool) == Some(true)
                                    && item.get("readable").and_then(Value::as_bool) == Some(true)
                                    && item
                                        .get("occurrences")
                                        .and_then(Value::as_array)
                                        .is_some_and(|occurrences| {
                                            occurrences.iter().any(|occurrence| {
                                                occurrence.get("visible").and_then(Value::as_bool)
                                                    != Some(false)
                                                    && occurrence
                                                        .get("sourceDuration")
                                                        .and_then(Value::as_f64)
                                                        .unwrap_or(0.0)
                                                        > 0.0
                                            })
                                        })
                            })
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        self.compilation.preflight = None;
                    }
                    if ui.button("Vider la sélection").clicked() {
                        self.compilation.selected_ids.clear();
                        self.compilation.preflight = None;
                    }
                });
                egui::ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for item in &media {
                        let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else { continue };
                        let id = media_id.to_owned();
                        let usable = item.get("available").and_then(Value::as_bool) == Some(true)
                            && item.get("readable").and_then(Value::as_bool) == Some(true)
                            && item.get("occurrences").and_then(Value::as_array).is_some_and(|occurrences| occurrences.iter().any(|occurrence| {
                                occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                                    && occurrence.get("sourceDuration").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
                            }));
                        let mut selected = self.compilation.selected_ids.contains(&id);
                        let label = format!("{} · {:.2} s · {} portion(s) · {}×{}",
                            item.get("name").and_then(Value::as_str).unwrap_or("Média sans nom"),
                            item.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
                            item.get("occurrenceCount").and_then(Value::as_u64).unwrap_or(0),
                            item.get("width").and_then(Value::as_u64).unwrap_or(0), item.get("height").and_then(Value::as_u64).unwrap_or(0));
                        ui.horizontal(|ui| {
                            let response = ui.add_enabled(usable, egui::Checkbox::new(&mut selected, label));
                            if !usable { response.on_hover_text("Cette source n’est pas lisible ou ne possède aucune portion visible."); }
                            if selected != self.compilation.selected_ids.contains(&id) {
                                if selected { self.compilation.selected_ids.push(id.clone()); }
                                else { self.compilation.selected_ids.retain(|value| value != &id); }
                                self.compilation.preflight = None;
                            }
                            if let Some(index) = self.compilation.selected_ids.iter().position(|value| value == &id) {
                                if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { self.compilation.selected_ids.swap(index, index - 1); self.compilation.preflight = None; }
                                if ui.add_enabled(index + 1 < self.compilation.selected_ids.len(), egui::Button::new("↓")).clicked() { self.compilation.selected_ids.swap(index, index + 1); self.compilation.preflight = None; }
                            }
                        });
                    }
                });
                ui.small(format!(
                    "Ordre de sortie : {}",
                    self.compilation
                        .selected_ids
                        .iter()
                        .enumerate()
                        .map(|(index, id)| {
                            let name = media
                                .iter()
                                .find(|item| {
                                    item.get("mediaId").and_then(Value::as_str) == Some(id.as_str())
                                })
                                .and_then(|item| item.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or(id);
                            format!("{}. {name}", index + 1)
                        })
                        .collect::<Vec<_>>()
                        .join(" -> ")
                ));
            });

            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Modèle de montage").strong());
                ui.horizontal_wrapped(|ui| {
                    for template in self.compilation.templates.clone() {
                        let id = template
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("custom");
                        let name = template
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Modèle");
                        let selected =
                            self.compilation.template.get("id").and_then(Value::as_str) == Some(id);
                        if ui.selectable_label(selected, name).clicked() {
                            self.compilation.template = template;
                            self.compilation.preflight = None;
                        }
                    }
                });
                let mut template_name = self
                    .compilation
                    .template
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Mon modèle")
                    .to_owned();
                let mut clip_seconds = self
                    .compilation
                    .template
                    .get("clipSeconds")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.5);
                let mut rhythm = self
                    .compilation
                    .template
                    .get("rhythm")
                    .and_then(Value::as_str)
                    .unwrap_or("steady")
                    .to_owned();
                let mut transition = self
                    .compilation
                    .template
                    .get("transition")
                    .and_then(Value::as_str)
                    .unwrap_or("cut")
                    .to_owned();
                let mut template_changed = false;
                ui.horizontal(|ui| {
                    ui.label("Nom");
                    template_changed |= ui.text_edit_singleline(&mut template_name).changed();
                    ui.label("Durée par plan");
                    template_changed |= ui
                        .add(
                            egui::DragValue::new(&mut clip_seconds)
                                .range(0.6..=4.0)
                                .speed(0.05)
                                .suffix(" s"),
                        )
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("Rythme");
                    egui::ComboBox::from_id_salt("compilation-rhythm")
                        .selected_text(match rhythm.as_str() {
                            "alternating" => "Alterné",
                            "build" => "Progressif",
                            _ => "Régulier",
                        })
                        .show_ui(ui, |ui| {
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "steady".to_owned(), "Régulier")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "alternating".to_owned(), "Alterné")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut rhythm, "build".to_owned(), "Progressif")
                                .changed();
                        });
                    ui.label("Transition");
                    egui::ComboBox::from_id_salt("compilation-transition")
                        .selected_text(match transition.as_str() {
                            "flash" => "Flash",
                            "border" => "Contour",
                            _ => "Coupe",
                        })
                        .show_ui(ui, |ui| {
                            template_changed |= ui
                                .selectable_value(&mut transition, "cut".to_owned(), "Coupe")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut transition, "flash".to_owned(), "Flash")
                                .changed();
                            template_changed |= ui
                                .selectable_value(&mut transition, "border".to_owned(), "Contour")
                                .changed();
                        });
                });
                if template_changed {
                    if let Some(object) = self.compilation.template.as_object_mut() {
                        object.insert("name".to_owned(), json!(template_name));
                        object.insert(
                            "clipSeconds".to_owned(),
                            json!(clip_seconds.clamp(0.6, 4.0)),
                        );
                        object.insert("rhythm".to_owned(), json!(rhythm));
                        object.insert("transition".to_owned(), json!(transition));
                    }
                    self.compilation.preflight = None;
                }
                let mut save_template = false;
                if ui.button("Enregistrer mon modèle").clicked() {
                    save_template = true;
                }
                if save_template {
                    let mut saved = self.compilation.template.clone();
                    if let Some(object) = saved.as_object_mut() {
                        object.insert("id".to_owned(), json!("my-compilation"));
                        object.insert("kind".to_owned(), json!("custom"));
                        object.insert("name".to_owned(), json!(template_name.trim()));
                    }
                    self.queue_compilation_template_save(saved, self.compilation.template.clone());
                }
            });

            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Sortie").strong());
                ui.horizontal(|ui| {
                    ui.label("Durée");
                    egui::ComboBox::from_id_salt("compilation-duration")
                        .selected_text(format!("{} secondes", self.compilation.duration))
                        .show_ui(ui, |ui| {
                            for duration in [15_u32, 30, 45, 60] {
                                if ui
                                    .selectable_value(
                                        &mut self.compilation.duration,
                                        duration,
                                        format!("{duration} secondes"),
                                    )
                                    .changed()
                                {
                                    self.compilation.preflight = None;
                                }
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label("Nom de la piste");
                    if ui
                        .text_edit_singleline(&mut self.compilation.output_title)
                        .changed()
                    {
                        self.compilation.preflight = None;
                    }
                });
                ui.small("La compilation est ajoutée en fin de timeline dans le brouillon CapCut lié. Les pistes existantes restent en place.");
            });

            let selection_ready = !self.compilation.selected_ids.is_empty()
                && !self.compilation.output_title.trim().is_empty();
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        selection_ready,
                        egui::Button::new("Précontrôler sélection, CapCut et ressources"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("preflight");
                }
                if ui
                    .add_enabled(
                        self.compilation_preflight_matches_current(),
                        egui::Button::new("Ajouter au brouillon lié"),
                    )
                    .clicked()
                {
                    self.start_compilation_action("run");
                }
                if ui.button("Afficher les opérations du projet >").clicked() {
                    self.shell.operations_search = "compilation".to_owned();
                    self.shell.screen = Screen::History;
                    self.refresh_operations();
                }
            });
            if let Some(preflight) = &self.compilation.preflight {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(format!(
                        "Précontrôle : {} · sélection {} · segments {} · cible {:.1} s",
                        preflight
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        preflight
                            .get("selectedMedia")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len),
                        preflight
                            .get("segments")
                            .and_then(Value::as_array)
                            .map_or(0, Vec::len),
                        preflight
                            .get("timelineDuration")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0)
                    ));
                    if let Some(blockers) = preflight.get("blockers").and_then(Value::as_array) {
                        for blocker in blockers.iter().filter_map(Value::as_str) {
                            ui.colored_label(crate::ui_theme::warning(ui), blocker);
                        }
                    }
                    if let Some(resources) = preflight.get("resources") {
                        ui.small(format!(
                            "Ressources et disques : {}",
                            serde_json::to_string(resources).unwrap_or_default()
                        ));
                    }
                    if ui.button("Copier le rapport de précontrôle").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(preflight).unwrap_or_default());
                    }
                });
            }
        }

        if let Some(error) = &self.compilation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        let template_retry = self.compilation.io.as_ref().is_some_and(|io| {
            io.template_save_in_flight.is_none() && io.template_save_pending.is_some()
        });
        if template_retry
            && ui
                .small_button("Réessayer la sauvegarde du modèle")
                .clicked()
        {
            self.retry_compilation_template_save();
        }
        let run_retry = self
            .compilation
            .io
            .as_ref()
            .is_some_and(|io| io.run_in_flight.is_none() && io.run_retry.is_some());
        if run_retry
            && ui
                .small_button("Réessayer l’inscription du résultat Compilation")
                .clicked()
        {
            self.retry_compilation_run();
        }
        if let Some(notice) = &self.compilation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(job) = self.compilation.job.clone() {
            let job_status = job
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("inconnu");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Job Compilation durable").strong());
                ui.label(format!(
                    "{} · {} · {}",
                    job.get("jobId").and_then(Value::as_str).unwrap_or("—"),
                    job_status,
                    job.get("phase").and_then(Value::as_str).unwrap_or("—")
                ));
                let progress = job
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(progress).show_percentage());
                if let Some(error) = job
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                if matches!(job_status, "queued" | "running" | "Annulation demandée") {
                    ui.small("L’état est relu depuis le stockage Desktop pendant l’exécution; Annuler reste disponible dans le panneau du script agent.");
                }
            });
        }
        if let Some(result) = self.compilation.result.clone() {
            let target = result.get("target").cloned().unwrap_or(Value::Null);
            let appended_track = result
                .pointer("/audit/appendedTrack")
                .and_then(Value::as_str)
                .unwrap_or("Compilation");
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Compilation ajoutée au projet CapCut lié").strong());
                ui.label(format!(
                    "Piste : {appended_track} · draftId {}",
                    target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copier le nom de la piste").clicked() {
                        ui.ctx().copy_text(appended_track.to_owned());
                    }
                    if let Some(path) = target.get("projectPath").and_then(Value::as_str) {
                        if ui.button("Ouvrir le dossier du brouillon lié").clicked() {
                            self.queue_compilation_reveal(PathBuf::from(path));
                        }
                    }
                    if ui.button("Copier le reçu Compilation").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(&result).unwrap_or_default());
                    }
                });
            });
        }

        ui.add_space(10.0);
        let compilation_ops: Vec<OperationRecord> = self
            .shell
            .operations
            .iter()
            .filter(|operation| {
                operation.project_id == self.shell.project_id && operation.tool_id == "compilation"
            })
            .cloned()
            .collect();
        if !compilation_ops.is_empty() {
            ui.collapsing("Historique Compilation", |ui| {
                for operation in &compilation_ops {
                    crate::ui_theme::workspace_panel(ui, |ui| {
                        ui.label(format!(
                            "{} · {} · {}",
                            operation.status, operation.operation_id, operation.created_at_ms
                        ));
                        if let Some(error) = &operation.error {
                            ui.colored_label(crate::ui_theme::error(ui), error);
                        }
                        if let Some(target) = operation.outputs.get("target") {
                            ui.label(format!(
                                "Piste {} · draftId {}",
                                operation
                                    .outputs
                                    .pointer("/audit/appendedTrack")
                                    .and_then(Value::as_str)
                                    .unwrap_or("—"),
                                target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                            ));
                        }
                    });
                }
            });
        }
        let compilation_artifacts =
            project_tool_artifacts(&self.shell.artifacts, &self.shell.project_id, "compilation");
        if !compilation_artifacts.is_empty() {
            ui.collapsing("Rapports et reçus", |ui| {
                for artifact in &compilation_artifacts {
                    ui.horizontal_wrapped(|ui| {
                        self.module_artifact_actions(ui, artifact);
                    });
                }
            });
        }
        self.artifact_video_preview_screen(ui);
        if !self.shell.module_action_id.is_empty()
            && crate::tool_catalog::available_script_ids("compilation")
                .contains(&self.shell.module_action_id.as_str())
        {
            ui.add_space(8.0);
            self.render_module_action_form(ui, "compilation");
        }
    }
}
