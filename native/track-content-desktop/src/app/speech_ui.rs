//! Speech analysis, separation, and review UI.

use super::{
    ArtifactRecord, Database, Digest, Duration, OperationRecord, PathBuf, Receiver, Screen, Sha256,
    SystemTime, TrackContentApp, TryRecvError, UNIX_EPOCH, Value, egui,
    is_speech_preview_storage_path, json, local_desktop_artifact_path, parse_run_timestamp_ms,
};
use std::io::Read;

const SPEECH_REPORT_MAX_BYTES: u64 = 16 * 1024 * 1024;

fn read_speech_file_limited(
    path: &std::path::Path,
    max_bytes: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Métadonnées de {label} indisponibles : {error}"))?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{label} dépasse la limite de {} Mio.",
            max_bytes / (1024 * 1024)
        ));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Ouverture de {label} impossible : {error}"))?;
    let mut reader = file.take(max_bytes.saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len().min(max_bytes) as usize);
    reader
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Lecture de {label} impossible : {error}"))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "{label} dépasse la limite de {} Mio.",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

/// I/O started by the speech surface. Keeping receivers here lets the UI poll
/// each operation without holding a database or filesystem call inside egui.
#[derive(Default)]
pub(super) struct SpeechUiIoState {
    next_generation: u64,
    tasks: Vec<SpeechUiIoTask>,
    pending_preview: Option<PendingSpeechPreview>,
}

struct SpeechUiIoTask {
    generation: u64,
    project_id: String,
    draft_id: String,
    expected_revision: i64,
    kind: SpeechUiIoKind,
    review_fingerprint: Option<String>,
    source_media_id: Option<String>,
    timestamp_seconds: Option<f64>,
    receiver: Receiver<Result<SpeechUiIoResult, String>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpeechUiIoKind {
    ImportAnalysis,
    PrepareSeparationRequest,
    ExportRequest,
    ExportReport,
    SaveReview,
    SaveAnalysis,
    RecordSeparationFailure,
    SaveSeparationResult,
    LoadPreview,
}

fn write_new_speech_export(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!(
                "Impossible de créer {} sans remplacer un fichier existant : {error}",
                path.display()
            )
        })?;
    if let Err(error) = std::io::Write::write_all(&mut file, bytes).and_then(|()| file.sync_all()) {
        drop(file);
        return match std::fs::remove_file(path) {
            Ok(()) => Err(format!(
                "Écriture incomplète de {} : {error}",
                path.display()
            )),
            Err(cleanup) => Err(format!(
                "Écriture incomplète de {} : {error}; le fichier partiel n’a pas pu être supprimé : {cleanup}",
                path.display()
            )),
        };
    }
    Ok(())
}

enum SpeechUiIoResult {
    Cancelled,
    ImportedAnalysis {
        path: PathBuf,
        request: crate::speech::ReviewRequest,
    },
    Exported(PathBuf),
    SavedReview(crate::speech::SavedReview),
    AnalysisSaved(crate::speech::SavedAnalysis),
    SeparationFailureRecorded(String),
    SeparationRejected {
        run: Value,
        message: String,
    },
    SeparationSaved(SpeechSeparationSaved),
    SeparationRequestPrepared {
        path: PathBuf,
        sha256: String,
    },
    PreviewLoaded(egui::ColorImage),
}

struct SpeechSeparationSaved {
    projects: Vec<super::NativeProjectSummary>,
    operations: Vec<OperationRecord>,
    artifacts: Vec<ArtifactRecord>,
    project_id: String,
    source_draft_id: String,
    new_draft_id: String,
    new_source_media_id: String,
    project_title: String,
    expected_revision: i64,
    report_path: PathBuf,
    created_track_count: u64,
}

struct PendingSpeechPreview {
    project_id: String,
    draft_id: String,
    expected_revision: i64,
    source_media_id: String,
    timestamp_seconds: f64,
    image_path: PathBuf,
    image_sha256: String,
}

fn persist_speech_separation_result(
    run: &Value,
    receipt: &Value,
    project_id: &str,
    source_draft_id: &str,
    project_title: &str,
) -> Result<SpeechSeparationSaved, String> {
    let string = |key: &str| {
        receipt
            .get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
    };
    let new_draft_id = string("draftId").ok_or_else(|| {
        "Le reçu de séparation ne contient pas le draftId de la copie.".to_owned()
    })?;
    let operation_id = string("operationId").ok_or_else(|| {
        "Le reçu de séparation ne contient pas d’identifiant d’opération.".to_owned()
    })?;
    let report_ref = string("reportPath")
        .ok_or_else(|| "La séparation n’a pas produit de rapport Desktop vérifiable.".to_owned())?;
    let expected_sha256 = string("reportSha256").unwrap_or_default();
    let expected_title = run
        .pointer("/inputs/projectTitle")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let expected_source_media_id = run
        .pointer("/inputs/sourceMediaId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let source_sha256 = string("sourceSha256").unwrap_or_default();
    let expected_revision = run
        .pointer("/inputs/projectRevision")
        .and_then(Value::as_i64)
        .or_else(|| receipt.get("expectedRevision").and_then(Value::as_i64))
        .unwrap_or_default();
    let expected_copy_path = receipt
        .pointer("/copy/projectPath")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let report_check = (|| -> Result<(PathBuf, Vec<u8>), String> {
        if receipt.get("format").and_then(Value::as_str)
            != Some("track-content-speech-separation-output-v1")
            || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
            || receipt.get("capcutWritePerformed").and_then(Value::as_bool) != Some(true)
            || receipt.get("projectId").and_then(Value::as_str) != Some(project_id)
            || receipt.get("projectTitle").and_then(Value::as_str) != Some(project_title)
            || receipt.get("sourceDraftId").and_then(Value::as_str) != Some(source_draft_id)
            || new_draft_id == source_draft_id
            || expected_title != project_title
            || receipt.get("sourceMediaId").and_then(Value::as_str).is_none()
            || expected_source_media_id.is_empty()
            || receipt.pointer("/copy/title").and_then(Value::as_str) != Some(project_title)
            || receipt.pointer("/state/automationMode").and_then(Value::as_str)
                != Some("working-copy")
            || receipt.get("categoryCount").and_then(Value::as_u64).unwrap_or_default() < 3
            || receipt.get("createdTrackCount").and_then(Value::as_u64).unwrap_or_default() < 3
        {
            return Err("Le reçu de séparation ne correspond pas au projet, à la source liée ou à l’action autorisée.".to_owned());
        }
        if expected_sha256.len() != 64
            || !expected_sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Le SHA-256 du rapport de séparation est invalide.".to_owned());
        }
        let path = local_desktop_artifact_path(report_ref)?;
        let metadata = std::fs::symlink_metadata(&path)
            .map_err(|error| format!("Rapport de séparation inaccessible : {error}"))?;
        if metadata.file_type().is_symlink()
            || !metadata.is_file()
            || metadata.len() > 16 * 1024 * 1024
        {
            return Err("Le rapport de séparation doit être un fichier Desktop ordinaire inférieur à 16 Mio.".to_owned());
        }
        let bytes = read_speech_file_limited(
            &path,
            SPEECH_REPORT_MAX_BYTES,
            "rapport de séparation",
        )?;
        if format!("{:x}", Sha256::digest(&bytes)) != expected_sha256 {
            return Err("Le SHA-256 du rapport de séparation ne correspond pas au reçu.".to_owned());
        }
        let report: Value = serde_json::from_slice(&bytes)
            .map_err(|error| format!("Rapport de séparation JSON invalide : {error}"))?;
        let source_before = report
            .get("sourceTimelineSha256Before")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let source_after = report
            .get("sourceTimelineSha256After")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if report.get("format").and_then(Value::as_str)
            != Some("track-content-speech-separation-report-v1")
            || report.get("operationId").and_then(Value::as_str) != Some(operation_id)
            || report.get("projectId").and_then(Value::as_str) != Some(project_id)
            || report.get("projectTitle").and_then(Value::as_str) != Some(project_title)
            || report.get("sourceDraftId").and_then(Value::as_str) != Some(source_draft_id)
            || report.get("draftId").and_then(Value::as_str) != Some(new_draft_id)
            || report.get("expectedRevision").and_then(Value::as_i64) != Some(expected_revision)
            || report.get("sourceMediaId").and_then(Value::as_str)
                != receipt.get("sourceMediaId").and_then(Value::as_str)
            || report.get("sourceSha256").and_then(Value::as_str) != Some(source_sha256)
            || report.pointer("/applied/operation").and_then(Value::as_str) != Some("separate")
            || report.pointer("/applied/category_count").and_then(Value::as_u64).unwrap_or_default() < 3
            || report.pointer("/applied/existing_tracks_preserved").and_then(Value::as_bool)
                != Some(true)
            || report.pointer("/applied/created_track_count").and_then(Value::as_u64).unwrap_or_default() < 3
            || report.pointer("/preflight/source/result/preflight/ok").and_then(Value::as_bool)
                != Some(true)
            || report.pointer("/preflight/copy/result/preflight/ok").and_then(Value::as_bool)
                != Some(true)
            || source_before.is_empty()
            || source_before != source_after
            || expected_copy_path.is_empty()
            || report.pointer("/copy/path").and_then(Value::as_str) != Some(expected_copy_path)
        {
            return Err("Le rapport ne confirme pas trois pistes, le brouillon source intact et le titre exact de la copie.".to_owned());
        }
        Ok((path, bytes))
    })()
    .map_err(|error| {
        format!(
            "La copie {new_draft_id} existe, mais son rapport n’a pas été validé; la liaison Desktop reste sur le brouillon source. {error}"
        )
    })?;
    let (report_path, report_bytes) = report_check;
    let created_at_ms = run
        .get("startedAt")
        .and_then(parse_run_timestamp_ms)
        .or_else(|| run.get("completedAt").and_then(parse_run_timestamp_ms))
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
                .unwrap_or_default()
        });
    let completed_at_ms = run
        .get("completedAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or(created_at_ms);
    let started_at_ms = run
        .get("startedAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or(created_at_ms);
    let sha256 = format!("{:x}", Sha256::digest(&report_bytes));
    let artifact_id = format!("{operation_id}-report");
    let artifact = ArtifactRecord {
        artifact_id: artifact_id.clone(),
        project_id: project_id.to_owned(),
        tool_id: "speech".to_owned(),
        kind: "report".to_owned(),
        name: "speech-separation-report.json".to_owned(),
        mime_type: "application/json".to_owned(),
        storage_ref: report_path.display().to_string(),
        sha256: sha256.clone(),
        prompt: None,
        metadata: json!({"operationId":operation_id,"sourceDraftId":source_draft_id,"draftId":new_draft_id,"sourceSha256":source_sha256}),
        created_at_ms,
        updated_at_ms: completed_at_ms,
    };
    let new_source_media_id = receipt
        .get("sourceMediaId")
        .and_then(Value::as_str)
        .unwrap_or(expected_source_media_id)
        .to_owned();
    let operation = OperationRecord {
        operation_id: operation_id.to_owned(),
        project_id: project_id.to_owned(),
        draft_id: Some(new_draft_id.to_owned()),
        tool_id: "speech".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action":"separate-copy","mode":"separate","explicitDesktopConfirmation":true}),
        inputs: json!({"expectedDraftId":source_draft_id,"newDraftId":new_draft_id,"exactTitle":project_title,
            "sourceMediaId":expected_source_media_id,"sourceSha256":source_sha256,"expectedRevision":expected_revision}),
        outputs: json!({"linkedDraftId":new_draft_id,"copyPath":expected_copy_path,"backup":receipt.get("backup"),
            "rangeCount":receipt.get("rangeCount"),"categoryCount":receipt.get("categoryCount"),
            "createdTrackCount":receipt.get("createdTrackCount"),"sourceTimelineUnchanged":true,
            "reportPath":report_path.display().to_string(),"reportSha256":sha256,"artifactId":artifact_id}),
        error: None,
        created_at_ms,
        started_at_ms: Some(started_at_ms),
        completed_at_ms: Some(completed_at_ms),
        duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
    };
    let stored = Database::open().and_then(|mut database| {
        let current_project = database
            .list_projects()?
            .into_iter()
            .find(|project| project.project_id == project_id)
            .ok_or_else(|| "Le projet Desktop a disparu avant l’enregistrement de la copie.".to_owned())?;
        if current_project.current_revision != expected_revision {
            return Err("La révision Desktop a changé pendant la validation du rapport; la liaison n’a pas été remplacée.".to_owned());
        }
        database.replace_capcut_link_with_decision_and_artifacts(
            project_id,
            source_draft_id,
            new_draft_id,
            project_title,
            &operation,
            std::slice::from_ref(&artifact),
        )?;
        Ok((
            database.list_projects()?,
            database.list_operations(project_id)?,
            database.list_artifacts(project_id)?,
        ))
    });
    let (projects, operations, artifacts) = stored.map_err(|error| {
        format!(
            "La copie {new_draft_id} a été séparée, mais la liaison et son opération n’ont pas été inscrites dans SQLite : {error}. Dossier de copie : {expected_copy_path}"
        )
    })?;
    Ok(SpeechSeparationSaved {
        projects,
        operations,
        artifacts,
        project_id: project_id.to_owned(),
        source_draft_id: source_draft_id.to_owned(),
        new_draft_id: new_draft_id.to_owned(),
        new_source_media_id,
        project_title: project_title.to_owned(),
        expected_revision,
        report_path,
        created_track_count: receipt
            .get("createdTrackCount")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
    })
}

impl TrackContentApp {
    fn start_speech_io<F>(
        &mut self,
        kind: SpeechUiIoKind,
        project_id: String,
        draft_id: String,
        expected_revision: i64,
        review_fingerprint: Option<String>,
        source_media_id: Option<String>,
        timestamp_seconds: Option<f64>,
        repaint: Option<egui::Context>,
        work: F,
    ) where
        F: FnOnce() -> Result<SpeechUiIoResult, String> + Send + 'static,
    {
        self.speech.io.next_generation = self.speech.io.next_generation.wrapping_add(1).max(1);
        let generation = self.speech.io.next_generation;
        let (sender, receiver) = std::sync::mpsc::channel();
        let task = SpeechUiIoTask {
            generation,
            project_id,
            draft_id,
            expected_revision,
            kind,
            review_fingerprint,
            source_media_id,
            timestamp_seconds,
            receiver,
        };
        let spawn = std::thread::Builder::new()
            .name(format!("speech-ui-io-{generation}"))
            .spawn(move || {
                let _ = sender.send(work());
                if let Some(ctx) = repaint {
                    ctx.request_repaint();
                }
            });
        match spawn {
            Ok(_) => self.speech.io.tasks.push(task),
            Err(error) => {
                self.speech.error = Some(format!(
                    "Impossible de démarrer l’opération Paroles en arrière-plan : {error}"
                ));
            }
        }
    }

    fn poll_speech_io(&mut self, ctx: &egui::Context) {
        let tasks = std::mem::take(&mut self.speech.io.tasks);
        let mut pending = Vec::new();
        let mut completed = Vec::new();
        for task in tasks {
            match task.receiver.try_recv() {
                Ok(result) => completed.push((task, result)),
                Err(TryRecvError::Empty) => pending.push(task),
                Err(TryRecvError::Disconnected) => completed.push((
                    task,
                    Err("L’opération Paroles s’est arrêtée sans renvoyer de résultat.".to_owned()),
                )),
            }
        }
        self.speech.io.tasks = pending;
        if !self.speech.io.tasks.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        for (task, result) in completed {
            let active_project = self.shell.project_id == task.project_id;
            let active_context = active_project
                && self.shell.draft_id == task.draft_id
                && self
                    .project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == task.project_id)
                    .is_some_and(|project| project.current_revision == task.expected_revision);
            let context_required = !matches!(
                task.kind,
                SpeechUiIoKind::ExportRequest | SpeechUiIoKind::ExportReport
            );
            if context_required && !active_context {
                if active_project {
                    self.speech.error = Some(format!(
                        "Le résultat {} a été écarté, car le brouillon ou sa révision a changé pendant l’opération.",
                        task.generation
                    ));
                }
                continue;
            }
            match result {
                Err(error) => {
                    self.speech.notice = None;
                    match task.kind {
                        SpeechUiIoKind::LoadPreview => self.speech.preview_error = Some(error),
                        SpeechUiIoKind::SaveAnalysis => {
                            self.speech.error = Some(format!(
                                "Rapport d’analyse conservé mais non inscrit dans Desktop : {error}"
                            ));
                        }
                        _ => self.speech.error = Some(error),
                    }
                }
                Ok(SpeechUiIoResult::Cancelled) => {}
                Ok(SpeechUiIoResult::ImportedAnalysis { path, request }) => {
                    if self.speech.loaded_context
                        != format!(
                            "{}|{}|{}",
                            task.project_id, task.draft_id, task.expected_revision
                        )
                    {
                        self.speech.error = Some(
                            "Le rapport choisi n’a pas été importé : le contexte de revue a changé.".to_owned(),
                        );
                        continue;
                    }
                    let current_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                        .ok()
                        .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                    if task.review_fingerprint.is_some()
                        && task.review_fingerprint != current_fingerprint
                    {
                        self.speech.import_path = path.display().to_string();
                        self.speech.error = Some(
                            "Le rapport a été lu, mais le brouillon de revue a changé pendant le choix; ses modifications ont été préservées. Enregistre-les puis relance l’import.".to_owned(),
                        );
                        continue;
                    }
                    self.speech.import_path = path.display().to_string();
                    self.speech.selected_media_id =
                        request.source_media_id.clone().unwrap_or_default();
                    self.speech.preview_image = None;
                    self.speech.preview_texture = None;
                    self.speech.preview_error = None;
                    self.speech.preflight = None;
                    self.speech.review = request;
                    self.speech.notice = Some(format!(
                        "{} segment(s) importé(s). Vérifie la source et chaque décision avant l’export.",
                        self.speech.review.segments.len()
                    ));
                    self.speech.error = None;
                }
                Ok(SpeechUiIoResult::Exported(path)) => {
                    self.speech.error = None;
                    self.speech.notice = Some(format!(
                        "Export Paroles enregistré pour le projet {} : {}",
                        task.project_id,
                        path.display()
                    ));
                }
                Ok(SpeechUiIoResult::SavedReview(saved)) => {
                    let current_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                        .ok()
                        .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                    let same_draft = task.review_fingerprint.is_some()
                        && task.review_fingerprint == current_fingerprint;
                    self.refresh_operations();
                    self.speech.error = None;
                    self.speech.notice = Some(if same_draft {
                        format!(
                            "{} artefact(s) de revue enregistrés dans {} · opération {}.",
                            saved.artifacts.len(),
                            saved.result_dir.display(),
                            saved.operation.operation_id
                        )
                    } else {
                        format!(
                            "L’instantané de revue {} est enregistré dans {}; les modifications plus récentes restent dans le brouillon courant.",
                            saved.operation.operation_id,
                            saved.result_dir.display()
                        )
                    });
                }
                Ok(SpeechUiIoResult::AnalysisSaved(saved)) => {
                    self.speech.error = None;
                    let current_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                        .ok()
                        .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                    if task.review_fingerprint.is_some()
                        && task.review_fingerprint == current_fingerprint
                    {
                        self.speech.review = saved.request;
                        if let Some(source_media_id) = task.source_media_id {
                            self.speech.selected_media_id = source_media_id;
                        }
                        self.speech.import_path = saved.artifact.storage_ref.clone();
                        self.speech.preflight = None;
                        self.speech.notice = Some(format!(
                            "{} segment(s) analysé(s); le rapport est inscrit dans l’opération {}.",
                            self.speech.review.segments.len(),
                            saved.operation.operation_id
                        ));
                    } else {
                        self.speech.notice = Some(format!(
                            "L’analyse est enregistrée dans l’opération {}; le brouillon de revue modifié pendant le traitement a été préservé.",
                            saved.operation.operation_id
                        ));
                    }
                    self.refresh_operations();
                }
                Ok(SpeechUiIoResult::SeparationFailureRecorded(message)) => {
                    self.speech.error = Some(message);
                    if active_project {
                        self.refresh_operations();
                    }
                }
                Ok(SpeechUiIoResult::SeparationRejected { run, message }) => {
                    self.record_speech_separation_failure(&run, &message);
                }
                Ok(SpeechUiIoResult::SeparationRequestPrepared { path, sha256 }) => {
                    let current_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                        .ok()
                        .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                    if task.review_fingerprint.is_none()
                        || task.review_fingerprint != current_fingerprint
                    {
                        self.speech.error = Some(
                            "La revue a changé pendant l’écriture de la demande; le brouillon est préservé. Relance la préparation de la copie.".to_owned(),
                        );
                        self.speech.notice = None;
                        continue;
                    }
                    self.speech.action_request_sha256 = sha256.clone();
                    self.shell.module_action_id = "speech.separate-copy".to_owned();
                    self.scripts.selected_id = self.shell.module_action_id.clone();
                    self.scripts.inputs.clear();
                    self.sync_speech_script_inputs();
                    self.scripts
                        .inputs
                        .insert("reviewRequestPath".to_owned(), path.display().to_string());
                    self.scripts
                        .inputs
                        .insert("reviewRequestSha256".to_owned(), sha256);
                    self.scripts.plan = None;
                    let inputs = self
                        .scripts
                        .inputs
                        .iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect::<serde_json::Map<_, _>>();
                    self.send_script_request(
                        "module-action.plan",
                        "plan",
                        json!({ "script_id": "speech.separate-copy", "inputs": inputs }),
                    );
                    self.speech.error = None;
                    self.speech.notice = Some(
                        "Demande de séparation vérifiée et écrite. Préparation du précontrôle en cours…".to_owned(),
                    );
                }
                Ok(SpeechUiIoResult::SeparationSaved(saved)) => {
                    if saved.project_id != task.project_id || saved.source_draft_id != task.draft_id
                    {
                        self.speech.error = Some(
                            "Le résultat de séparation ne correspond plus au projet et au brouillon actifs.".to_owned(),
                        );
                        continue;
                    }
                    let current_review_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                        .ok()
                        .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                    let review_unchanged =
                        task.review_fingerprint.as_ref() == current_review_fingerprint.as_ref();
                    self.project_catalog.projects = saved.projects;
                    self.speech.review.draft_id = saved.new_draft_id.clone();
                    self.speech.review.source_media_id = Some(saved.new_source_media_id.clone());
                    self.speech.selected_media_id = saved.new_source_media_id;
                    self.speech.preview_image = None;
                    self.speech.preview_texture = None;
                    self.speech.preview_error = None;
                    self.speech.import_path = saved.report_path.display().to_string();
                    self.speech.loaded_context = format!(
                        "{}|{}|{}",
                        saved.project_id, saved.new_draft_id, saved.expected_revision
                    );
                    self.speech.sources.clear();
                    self.speech.preflight = None;
                    self.speech.action_request_sha256.clear();
                    self.shell.module_action_id.clear();
                    self.scripts.selected_id.clear();
                    self.scripts.plan = None;
                    self.speech.error = None;
                    self.speech.notice = Some(if review_unchanged {
                        format!(
                            "Séparation vérifiée : {} piste(s) créées sur la copie « {} ». La liaison pointe maintenant vers {} et le rapport est dans Opérations et résultats.",
                            saved.created_track_count, saved.project_title, saved.new_draft_id
                        )
                    } else {
                        format!(
                            "Séparation vérifiée sur {}. La liaison pointe vers {}; les modifications de revue faites pendant le traitement ont été préservées. Vérifie-les avant une nouvelle action.",
                            saved.project_title, saved.new_draft_id
                        )
                    });
                    self.shell.operations = saved.operations;
                    self.shell.artifacts = saved.artifacts;
                    self.refresh_operations();
                }
                Ok(SpeechUiIoResult::PreviewLoaded(image)) => {
                    let Some(source_media_id) = task.source_media_id else {
                        continue;
                    };
                    let timestamp = task.timestamp_seconds.unwrap_or_default();
                    if self.speech.selected_media_id != source_media_id
                        || (self.speech.preview_timestamp - timestamp).abs() > 0.001
                    {
                        continue;
                    }
                    self.speech.preview_image =
                        Some((source_media_id, (timestamp * 1000.0).round() as u64, image));
                    self.speech.preview_texture = None;
                    self.speech.preview_error = None;
                    self.speech.notice = Some(format!(
                        "Image du brouillon CapCut chargée au repère {timestamp:.3} s."
                    ));
                }
            }
        }
    }

    fn start_pending_speech_preview(&mut self, ctx: &egui::Context) {
        let Some(preview) = self.speech.io.pending_preview.take() else {
            return;
        };
        let active_project = self.shell.project_id == preview.project_id
            && self.shell.draft_id == preview.draft_id
            && self.speech.selected_media_id == preview.source_media_id
            && self.speech.review.expected_revision == preview.expected_revision;
        if !active_project {
            return;
        }
        if !is_speech_preview_storage_path(&preview.image_path, &preview.project_id) {
            self.speech.preview_error = Some(
                "Le chemin du fichier temporaire ne correspond pas au cache d’aperçu de ce projet Desktop.".to_owned(),
            );
            return;
        }
        let project_id = preview.project_id.clone();
        let image_path = preview.image_path.clone();
        let image_sha256 = preview.image_sha256.clone();
        self.start_speech_io(
            SpeechUiIoKind::LoadPreview,
            preview.project_id,
            preview.draft_id,
            preview.expected_revision,
            None,
            Some(preview.source_media_id),
            Some(preview.timestamp_seconds),
            Some(ctx.clone()),
            move || {
                let loaded = crate::artifact_access::image(
                    &image_path.to_string_lossy(),
                    &image_sha256,
                );
                match loaded {
                    Ok((canonical_path, image))
                        if is_speech_preview_storage_path(&canonical_path, &project_id) =>
                    {
                        let cleanup = std::fs::remove_file(&canonical_path).err();
                        if image.size[0] > 320 || image.size[1] > 320 {
                            Err("L’aperçu décodé dépasse les dimensions maximales de 320 × 320 pixels.".to_owned())
                        } else if let Some(error) = cleanup {
                            Err(format!("Image chargée, mais le fichier temporaire n’a pas pu être supprimé : {error}"))
                        } else {
                            Ok(SpeechUiIoResult::PreviewLoaded(image))
                        }
                    }
                    Ok(_) => {
                        let _ = std::fs::remove_file(&image_path);
                        Err("Le fichier d’aperçu résout vers un emplacement Desktop inattendu.".to_owned())
                    }
                    Err(error) => {
                        let cleanup = std::fs::remove_file(&image_path).err();
                        Err(if let Some(cleanup) = cleanup {
                            format!("{error}; nettoyage du fichier temporaire impossible : {cleanup}")
                        } else {
                            error
                        })
                    }
                }
            },
        );
    }

    fn import_speech_analysis(&mut self, ctx: &egui::Context) {
        self.speech.error = None;
        self.speech.notice = None;
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.speech.error =
                Some("Sélectionne un projet natif avant d’importer une analyse speech.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|draft_id| !draft_id.trim().is_empty())
        else {
            self.speech.error =
                Some("Le projet natif ne possède pas de draftId CapCut lié.".to_owned());
            return;
        };
        let project_id = project.project_id.clone();
        let draft_id = draft_id.to_owned();
        let revision = project.current_revision;
        let import_project_id = project_id.clone();
        let import_draft_id = draft_id.clone();
        let review_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
            .ok()
            .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
        if review_fingerprint.is_none() {
            self.speech.error =
                Some("Impossible de figer le brouillon de revue avant l’import.".to_owned());
            return;
        }
        self.start_speech_io(
            SpeechUiIoKind::ImportAnalysis,
            project_id,
            draft_id,
            revision,
            review_fingerprint,
            None,
            None,
            Some(ctx.clone()),
            move || {
                let Some(path) = rfd::FileDialog::new()
                    .set_title("Importer un rapport d’analyse speech")
                    .add_filter("Rapport JSON", &["json"])
                    .pick_file()
                else {
                    return Ok(SpeechUiIoResult::Cancelled);
                };
                let metadata = std::fs::symlink_metadata(&path)
                    .map_err(|error| format!("Rapport d’analyse inaccessible : {error}"))?;
                if metadata.file_type().is_symlink()
                    || !metadata.is_file()
                    || metadata.len() > 16 * 1024 * 1024
                {
                    return Err(
                        "Le rapport doit être un fichier ordinaire de 16 Mio maximum.".to_owned(),
                    );
                }
                let bytes = read_speech_file_limited(
                    &path,
                    SPEECH_REPORT_MAX_BYTES,
                    "rapport de séparation",
                )?;
                let value = serde_json::from_slice::<Value>(&bytes)
                    .map_err(|error| format!("Le rapport JSON est invalide : {error}"))?;
                let request = crate::speech::ReviewRequest::from_analysis_json(
                    &value,
                    &import_project_id,
                    &import_draft_id,
                    revision,
                    "",
                )?;
                Ok(SpeechUiIoResult::ImportedAnalysis { path, request })
            },
        );
    }

    fn start_speech_export(
        &mut self,
        ctx: &egui::Context,
        kind: SpeechUiIoKind,
        title: &'static str,
        file_name: &'static str,
        bytes: Vec<u8>,
    ) {
        let review = &self.speech.review;
        let project_id = review.project_id.clone();
        let draft_id = review.draft_id.clone();
        let expected_revision = review.expected_revision;
        let generation = self.speech.io.next_generation.wrapping_add(1).max(1);
        self.start_speech_io(
            kind,
            project_id,
            draft_id,
            expected_revision,
            Some(format!("export-{generation}")),
            None,
            None,
            Some(ctx.clone()),
            move || {
                let Some(path) = rfd::FileDialog::new()
                    .set_title(title)
                    .set_file_name(file_name)
                    .save_file()
                else {
                    return Ok(SpeechUiIoResult::Cancelled);
                };
                write_new_speech_export(&path, &bytes).map_err(|error| {
                    format!("Écriture de l’export Paroles impossible : {error}")
                })?;
                Ok(SpeechUiIoResult::Exported(path))
            },
        );
    }

    pub(super) fn process_speech_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "speech.sources"
                | "speech.preview-frame"
                | "speech.preflight"
                | "speech.analyze"
                | "speech.separate-copy"
        ) {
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
        if run_id.is_empty() || !self.speech.registered_runs.insert(run_id.to_owned()) {
            return;
        }
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let source_media_id = inputs
            .get("sourceMediaId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let current_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id);
        let link_still_matches = current_project.is_some_and(|project| {
            project.draft_id.as_deref() == Some(draft_id)
                && project.title
                    == inputs
                        .get("projectTitle")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        if status != "completed" {
            let message = run
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("L’action Paroles a échoué.")
                .to_owned();
            if script_id == "speech.separate-copy" {
                self.record_speech_separation_failure(run, &message);
                return;
            }
            if script_id == "speech.preview-frame" {
                if self.shell.project_id == project_id {
                    self.speech.preview_error = Some(message);
                }
                return;
            }
            if self.shell.project_id == project_id {
                self.speech.error = Some(message);
            }
            return;
        }
        let receipt = run
            .get("logs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .rev()
            .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
            .find_map(|entry| {
                entry
                    .get("message")
                    .and_then(Value::as_str)
                    .and_then(|line| serde_json::from_str::<Value>(line).ok())
            });
        let Some(receipt) = receipt else {
            if script_id == "speech.separate-copy" {
                self.record_speech_separation_failure(run, "La séparation s’est terminée sans reçu JSON vérifiable; la liaison Desktop n’a pas été remplacée.");
                return;
            }
            if self.shell.project_id == project_id {
                self.speech.error =
                    Some("L’action Paroles s’est terminée sans reçu JSON vérifiable.".to_owned());
            }
            return;
        };
        if !link_still_matches {
            if script_id == "speech.separate-copy" {
                self.record_speech_separation_failure(run, "Le lien ou le titre CapCut a changé pendant la séparation; le résultat n’a pas remplacé la liaison Desktop.");
                return;
            }
            if self.shell.project_id == project_id {
                self.speech.error = Some("Le lien ou le titre CapCut a changé depuis le lancement; ce résultat n’est pas chargé dans la revue.".to_owned());
            }
            return;
        }
        match script_id {
            "speech.separate-copy" => {
                self.save_speech_separation_result(
                    &run,
                    &receipt,
                    project_id,
                    draft_id,
                    inputs
                        .get("projectTitle")
                        .and_then(Value::as_str)
                        .unwrap_or_default(),
                );
            }
            "speech.preview-frame" => {
                let requested_timestamp = inputs
                    .get("timestampSeconds")
                    .and_then(Value::as_str)
                    .and_then(|value| value.parse::<f64>().ok());
                let received_timestamp = receipt.get("timestampSeconds").and_then(Value::as_f64);
                let image_path = receipt
                    .get("imagePath")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let image_sha256 = receipt
                    .get("imageSha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-speech-frame-preview-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && receipt.get("mimeType").and_then(Value::as_str) == Some("image/jpeg")
                    && receipt.get("capcutWritePerformed").and_then(Value::as_bool) == Some(false)
                    && requested_timestamp
                        .zip(received_timestamp)
                        .is_some_and(|(requested, received)| (requested - received).abs() < 0.001)
                    && !image_path.is_empty()
                    && image_sha256.len() == 64
                    && image_sha256.bytes().all(|byte| byte.is_ascii_hexdigit());
                if !valid
                    || self.shell.project_id != project_id
                    || self.speech.selected_media_id != source_media_id
                {
                    if self.shell.project_id == project_id {
                        self.speech.preview_error = Some("L’aperçu reçu ne correspond plus au projet, au brouillon, à la source ou au repère sélectionné.".to_owned());
                    }
                    return;
                }
                let image_path_buf = PathBuf::from(image_path);
                if !is_speech_preview_storage_path(&image_path_buf, project_id) {
                    self.speech.preview_error = Some("Le chemin du fichier temporaire ne correspond pas au cache d’aperçu de ce projet Desktop.".to_owned());
                    return;
                }
                self.speech.io.pending_preview = Some(PendingSpeechPreview {
                    project_id: project_id.to_owned(),
                    draft_id: draft_id.to_owned(),
                    expected_revision: self.speech.review.expected_revision,
                    source_media_id: source_media_id.to_owned(),
                    timestamp_seconds: received_timestamp.unwrap_or_default(),
                    image_path: image_path_buf,
                    image_sha256: image_sha256.to_owned(),
                });
            }
            "speech.sources" => {
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-speech-sources-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("projectTitle").and_then(Value::as_str)
                        == inputs.get("projectTitle").and_then(Value::as_str)
                    && receipt.get("sources").and_then(Value::as_array).is_some();
                if !valid {
                    self.speech.error = Some("L’inventaire reçu ne correspond pas au projet Desktop et à son brouillon lié.".to_owned());
                    return;
                }
                self.speech.sources = receipt
                    .get("sources")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.speech.preview_image = None;
                self.speech.preview_texture = None;
                self.speech.preview_error = None;
                self.speech.preflight = None;
                self.speech.error = None;
                self.speech.notice = Some(format!(
                    "{} vidéo(s) trouvée(s) dans le brouillon CapCut lié.",
                    self.speech.sources.len()
                ));
            }
            "speech.preflight" => {
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-speech-preflight-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && receipt.get("sensitivity").and_then(Value::as_str)
                        == inputs.get("sensitivity").and_then(Value::as_str)
                    && receipt.get("keepAmbiguous").and_then(Value::as_bool)
                        == inputs
                            .get("keepAmbiguous")
                            .and_then(Value::as_str)
                            .map(|value| value == "true")
                    && receipt.get("mergeShortGaps").and_then(Value::as_bool)
                        == inputs
                            .get("mergeShortGaps")
                            .and_then(Value::as_str)
                            .map(|value| value == "true");
                if !valid {
                    self.speech.preflight = None;
                    self.speech.error = Some("Le précontrôle reçu ne correspond plus au projet, à la vidéo ou aux réglages actifs.".to_owned());
                    return;
                }
                self.speech.preflight = Some(receipt.clone());
                self.speech.error = None;
                if receipt.get("ready").and_then(Value::as_bool) == Some(true) {
                    self.speech.notice = Some("Précontrôle prêt. Le lancement de l’analyse réservera séparément les ressources du scheduler.".to_owned());
                } else {
                    self.speech.error = Some(
                        receipt
                            .get("blockers")
                            .and_then(Value::as_array)
                            .map(|items| {
                                items
                                    .iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                            .filter(|message| !message.is_empty())
                            .unwrap_or_else(|| "Le précontrôle bloque l’analyse.".to_owned()),
                    );
                }
            }
            "speech.analyze" => {
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-speech-analysis-output-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str) == Some(project_id)
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id)
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id);
                if !valid {
                    self.speech.error = Some(
                        "Le reçu d’analyse ne correspond pas au projet et à la vidéo choisis."
                            .to_owned(),
                    );
                    return;
                }
                let started = run.get("startedAt").and_then(parse_run_timestamp_ms);
                let completed = run.get("completedAt").and_then(parse_run_timestamp_ms);
                let expected_revision = current_project
                    .map(|project| project.current_revision)
                    .unwrap_or_default();
                let receipt = receipt.clone();
                let project_id = project_id.to_owned();
                let draft_id = draft_id.to_owned();
                let source_media_id = source_media_id.to_owned();
                let review_fingerprint = serde_json::to_vec_pretty(&self.speech.review)
                    .ok()
                    .map(|bytes| format!("{:x}", Sha256::digest(bytes)));
                self.start_speech_io(
                    SpeechUiIoKind::SaveAnalysis,
                    project_id,
                    draft_id,
                    expected_revision,
                    review_fingerprint,
                    Some(source_media_id),
                    None,
                    None,
                    move || {
                        crate::speech::save_analysis_output(&receipt, started, completed)
                            .map(SpeechUiIoResult::AnalysisSaved)
                            .map_err(|error| error.to_string())
                    },
                );
            }
            _ => {}
        }
    }

    pub(super) fn sync_speech_script_inputs(&mut self) {
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let active_draft = active
            .as_ref()
            .and_then(|project| project.draft_id.clone())
            .unwrap_or_default();
        let active_revision = active
            .as_ref()
            .map(|project| project.current_revision)
            .unwrap_or_default();
        let context = format!(
            "{}|{}|{}",
            self.shell.project_id, active_draft, active_revision
        );
        if self.speech.loaded_context != context {
            self.speech.loaded_context = context;
            self.speech.sources.clear();
            self.speech.selected_media_id.clear();
            self.speech.preview_image = None;
            self.speech.preview_texture = None;
            self.speech.preview_error = None;
            self.speech.preflight = None;
            if self.speech.review.project_id != self.shell.project_id
                || self.speech.review.draft_id != active_draft
                || self.speech.review.expected_revision != active_revision
            {
                self.speech.review = crate::speech::ReviewRequest::empty();
                self.speech.import_path.clear();
            }
            if self.shell.module_action_id == "speech.separate-copy" {
                self.scripts.plan = None;
                self.shell.module_action_id.clear();
                self.scripts.selected_id.clear();
                self.scripts.inputs.remove("reviewRequestPath");
                self.scripts.inputs.remove("reviewRequestSha256");
            }
            if self.shell.module_action_id.starts_with("speech.") {
                self.scripts.plan = None;
            }
            self.speech.action_request_sha256.clear();
        }
        for key in [
            "projectId",
            "draftId",
            "projectTitle",
            "sourceMediaId",
            "timestampSeconds",
            "sensitivity",
            "keepAmbiguous",
            "mergeShortGaps",
        ] {
            self.scripts.inputs.remove(key);
        }
        let active_title = active
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_default();
        self.scripts
            .inputs
            .insert("projectId".to_owned(), self.shell.project_id.clone());
        self.scripts
            .inputs
            .insert("draftId".to_owned(), active_draft);
        self.scripts
            .inputs
            .insert("projectTitle".to_owned(), active_title);
        if !matches!(
            self.shell.module_action_id.as_str(),
            "speech.sources" | "speech.preview-frame"
        ) {
            self.scripts.inputs.insert(
                "sourceMediaId".to_owned(),
                self.speech.selected_media_id.clone(),
            );
            self.scripts.inputs.insert(
                "sensitivity".to_owned(),
                self.speech.review.sensitivity.clone(),
            );
            self.scripts.inputs.insert(
                "keepAmbiguous".to_owned(),
                self.speech.review.keep_ambiguous.to_string(),
            );
            self.scripts.inputs.insert(
                "mergeShortGaps".to_owned(),
                self.speech.review.merge_short_gaps.to_string(),
            );
        }
        if self.shell.module_action_id == "speech.preview-frame" {
            self.scripts.inputs.insert(
                "sourceMediaId".to_owned(),
                self.speech.selected_media_id.clone(),
            );
            self.scripts.inputs.insert(
                "timestampSeconds".to_owned(),
                format!("{:.3}", self.speech.preview_timestamp.max(0.0)),
            );
        }
    }

    fn plan_speech_action(&mut self, script_id: &str) {
        self.shell.module_action_id = script_id.to_owned();
        self.scripts.selected_id = script_id.to_owned();
        self.scripts.inputs.clear();
        self.sync_speech_script_inputs();
        self.scripts.plan = None;
        let inputs = self
            .scripts
            .inputs
            .iter()
            .map(|(key, value)| (key.clone(), json!(value)))
            .collect::<serde_json::Map<_, _>>();
        self.send_script_request(
            "module-action.plan",
            "plan",
            json!({ "script_id": script_id, "inputs": inputs }),
        );
    }

    fn plan_speech_separation_copy_action(&mut self, ctx: &egui::Context) {
        self.speech.error = None;
        self.speech.notice =
            Some("Validation de la revue et écriture de la demande en arrière-plan…".to_owned());
        self.shell.module_action_id = "speech.separate-copy".to_owned();
        self.scripts.selected_id = self.shell.module_action_id.clone();
        self.scripts.inputs.clear();
        self.sync_speech_script_inputs();
        self.scripts.plan = None;
        self.speech.action_request_sha256.clear();
        let review = self.speech.review.clone();
        let Some(review_fingerprint) = serde_json::to_vec_pretty(&review)
            .ok()
            .map(|bytes| format!("{:x}", Sha256::digest(bytes)))
        else {
            self.speech.error = Some(
                "Impossible de figer le brouillon avant la préparation de la copie.".to_owned(),
            );
            self.speech.notice = None;
            return;
        };
        self.start_speech_io(
            SpeechUiIoKind::PrepareSeparationRequest,
            review.project_id.clone(),
            review.draft_id.clone(),
            review.expected_revision,
            Some(review_fingerprint),
            None,
            None,
            Some(ctx.clone()),
            move || {
                crate::speech::write_separation_action_request(&review).map(|(path, sha256)| {
                    SpeechUiIoResult::SeparationRequestPrepared { path, sha256 }
                })
            },
        );
    }

    fn invalidate_stale_speech_separation_plan(&mut self) {
        if self.shell.module_action_id != "speech.separate-copy"
            || self.speech.action_request_sha256.is_empty()
        {
            return;
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&self.speech.review) else {
            return;
        };
        let current = format!("{:x}", Sha256::digest(bytes));
        if current == self.speech.action_request_sha256 {
            return;
        }
        self.shell.module_action_id.clear();
        self.scripts.selected_id.clear();
        self.scripts.plan = None;
        self.scripts.inputs.remove("reviewRequestPath");
        self.scripts.inputs.remove("reviewRequestSha256");
        self.speech.action_request_sha256.clear();
        self.speech.error = Some("La revue a changé depuis la préparation; relance le précontrôle depuis le bouton de séparation.".to_owned());
    }

    pub(super) fn speech_analysis_preflight_matches(&self) -> bool {
        let Some(preflight) = &self.speech.preflight else {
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
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(project.project_id.as_str())
            && preflight.get("draftId").and_then(Value::as_str) == project.draft_id.as_deref()
            && preflight.get("expectedRevision").and_then(Value::as_i64)
                == Some(project.current_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str)
                == Some(self.speech.selected_media_id.as_str())
            && preflight.get("sensitivity").and_then(Value::as_str)
                == Some(self.speech.review.sensitivity.as_str())
            && preflight.get("keepAmbiguous").and_then(Value::as_bool)
                == Some(self.speech.review.keep_ambiguous)
            && preflight.get("mergeShortGaps").and_then(Value::as_bool)
                == Some(self.speech.review.merge_short_gaps)
    }

    fn save_speech_review(&mut self, ctx: &egui::Context) {
        self.speech.error = None;
        self.speech.notice = None;
        let review = self.speech.review.clone();
        let Ok(fingerprint_bytes) = serde_json::to_vec_pretty(&review) else {
            self.speech.error =
                Some("Impossible de figer la revue avant son enregistrement.".to_owned());
            return;
        };
        let fingerprint = format!("{:x}", Sha256::digest(fingerprint_bytes));
        let project_id = review.project_id.clone();
        let draft_id = review.draft_id.clone();
        let expected_revision = review.expected_revision;
        self.start_speech_io(
            SpeechUiIoKind::SaveReview,
            project_id,
            draft_id,
            expected_revision,
            Some(fingerprint),
            review.source_media_id.clone(),
            None,
            Some(ctx.clone()),
            move || {
                crate::speech::save_outputs(&review)
                    .map(SpeechUiIoResult::SavedReview)
                    .map_err(|error| format!("Enregistrement de la revue impossible : {error}"))
            },
        );
    }

    fn record_speech_separation_failure(&mut self, run: &Value, message: &str) {
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let project_id = inputs
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if project_id.is_empty() || draft_id.is_empty() {
            return;
        }
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        let started_at_ms = run
            .get("startedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(now_ms);
        let completed_at_ms = run
            .get("completedAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or(now_ms);
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or("unknown-run");
        let operation = OperationRecord {
            operation_id: format!("speech-separation-failed-{run_id}"),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "speech".to_owned(),
            status: "failed".to_owned(),
            settings: json!({"action":"separate-copy","explicitDesktopConfirmation":true}),
            inputs,
            outputs: json!({"linkChanged":false,"sourceDraftTimelineWritten":false,"workingCopyMayExist":true}),
            error: Some(message.to_owned()),
            created_at_ms: started_at_ms,
            started_at_ms: Some(started_at_ms),
            completed_at_ms: Some(completed_at_ms),
            duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
        };
        let operation_project_id = project_id.clone();
        let operation_draft_id = draft_id.clone();
        let expected_revision = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| project.current_revision)
            .unwrap_or_default();
        let message = message.to_owned();
        self.speech.notice =
            Some("Inscription de l’échec dans Opérations et résultats…".to_owned());
        self.start_speech_io(
            SpeechUiIoKind::RecordSeparationFailure,
            operation_project_id,
            operation_draft_id,
            expected_revision,
            None,
            None,
            None,
            None,
            move || {
                Database::open()
                    .and_then(|mut database| database.save_operation_record(&operation))
                    .map(|()| SpeechUiIoResult::SeparationFailureRecorded(message.clone()))
                    .map_err(|error| {
                        format!(
                            "{message} L’opération d’échec n’a pas pu être inscrite dans SQLite : {error}"
                        )
                    })
            },
        );
    }

    fn save_speech_separation_result(
        &mut self,
        run: &Value,
        receipt: &Value,
        project_id: &str,
        source_draft_id: &str,
        project_title: &str,
    ) {
        let run = run.clone();
        let failed_run = run.clone();
        let receipt = receipt.clone();
        let project_id = project_id.to_owned();
        let source_draft_id = source_draft_id.to_owned();
        let project_title = project_title.to_owned();
        let request_fingerprint = run
            .pointer("/inputs/reviewRequestSha256")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let expected_revision = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| project.current_revision)
            .unwrap_or_default();
        self.speech.error = None;
        self.speech.notice =
            Some("Validation du rapport et enregistrement de la copie en arrière-plan…".to_owned());
        self.start_speech_io(
            SpeechUiIoKind::SaveSeparationResult,
            project_id.clone(),
            source_draft_id.clone(),
            expected_revision,
            request_fingerprint,
            None,
            None,
            None,
            move || match persist_speech_separation_result(
                &run,
                &receipt,
                &project_id,
                &source_draft_id,
                &project_title,
            ) {
                Ok(saved) => Ok(SpeechUiIoResult::SeparationSaved(saved)),
                Err(message) => Ok(SpeechUiIoResult::SeparationRejected {
                    run: failed_run,
                    message,
                }),
            },
        );
    }
    pub(super) fn speech_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_speech_io(ui.ctx());
        self.start_pending_speech_preview(ui.ctx());
        self.sync_speech_script_inputs();
        let speech_io_busy = !self.speech.io.tasks.is_empty();
        if let Some((media_id, timestamp_ms, image)) = self.speech.preview_image.take() {
            if image.size[0] <= 320 && image.size[1] <= 320 {
                let texture = ui.ctx().load_texture(
                    format!("speech-frame-preview-{media_id}-{timestamp_ms}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.speech.preview_texture = Some((media_id, timestamp_ms, texture));
                self.speech.preview_error = None;
            } else {
                self.speech.preview_texture = None;
                self.speech.preview_error = Some(
                    "L’aperçu décodé dépasse les dimensions maximales de 320 × 320 pixels."
                        .to_owned(),
                );
            }
        }
        ui.heading("Paroles et transcription");
        if speech_io_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.small("Lecture ou écriture en cours en arrière-plan…");
            });
        }
        ui.label("Choisis une vidéo du brouillon lié, précontrôle le moteur local, analyse les paroles puis révise chaque plage avant d’enregistrer les résultats.");
        ui.add_space(8.0);
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte explicite").strong());
            ui.label(format!(
                "projectId : {}",
                if self.shell.project_id.is_empty() {
                    "aucun"
                } else {
                    self.shell.project_id.as_str()
                }
            ));
            ui.label(format!(
                "draftId : {}",
                if self.shell.draft_id.is_empty() {
                    "aucune liaison"
                } else {
                    self.shell.draft_id.as_str()
                }
            ));
            if let Some(project) = &active {
                ui.small(format!(
                    "{} · révision {} · titre CapCut {}",
                    project.title,
                    project.current_revision,
                    if project.capcut_title.as_deref() == Some(project.title.as_str()) {
                        "exact"
                    } else {
                        "à corriger"
                    }
                ));
            }
            if ui.button("Changer le projet actif…").clicked() {
                self.shell.screen = Screen::Projects;
            }
        });

        let mut inspect_sources = false;
        let mut preflight_analysis = false;
        let mut start_analysis_form = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Actualiser les vidéos CapCut liées").clicked() {
                inspect_sources = true;
            }
            if ui
                .add_enabled(
                    !self.speech.selected_media_id.is_empty(),
                    egui::Button::new("Précontrôler l’analyse"),
                )
                .clicked()
            {
                preflight_analysis = true;
            }
            if ui
                .add_enabled(
                    !self.speech.selected_media_id.is_empty(),
                    egui::Button::new("Préparer le lancement de l’analyse"),
                )
                .clicked()
            {
                start_analysis_form = true;
            }
            if ui
                .add_enabled(
                    !speech_io_busy,
                    egui::Button::new("Importer une analyse JSON…"),
                )
                .clicked()
            {
                self.import_speech_analysis(ui.ctx());
            }
            if !self.speech.import_path.is_empty() {
                ui.label(format!(
                    "Rapport : {}",
                    PathBuf::from(&self.speech.import_path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("JSON")
                ));
                if ui.small_button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(self.speech.import_path.clone());
                }
            }
        });
        if inspect_sources {
            self.plan_speech_action("speech.sources");
        }
        if preflight_analysis {
            self.plan_speech_action("speech.preflight");
        }
        if start_analysis_form {
            self.plan_speech_action("speech.analyze");
        }

        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "Vidéos du projet CapCut lié · {}",
                    self.speech.sources.len()
                ))
                .strong(),
            );
            if self.speech.sources.is_empty() {
                ui.small("Actualise les vidéos pour charger les sources du brouillon lié. Aucune vidéo externe n’est acceptée par cette analyse.");
            }
            let sources = self.speech.sources.clone();
            egui::ScrollArea::vertical()
                .max_height(190.0)
                .show(ui, |ui| {
                    for source in &sources {
                        let media_id = source
                            .get("mediaId")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let file_name = source
                            .get("fileName")
                            .and_then(Value::as_str)
                            .unwrap_or("Vidéo CapCut");
                        let duration = source
                            .get("duration")
                            .and_then(Value::as_f64)
                            .unwrap_or_default();
                        let width = source
                            .get("width")
                            .and_then(Value::as_u64)
                            .unwrap_or_default();
                        let height = source
                            .get("height")
                            .and_then(Value::as_u64)
                            .unwrap_or_default();
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .selectable_label(
                                    self.speech.selected_media_id == media_id,
                                    file_name,
                                )
                                .clicked()
                            {
                                if self.speech.selected_media_id != media_id {
                                    self.speech.preview_image = None;
                                    self.speech.preview_texture = None;
                                    self.speech.preview_error = None;
                                }
                                self.speech.selected_media_id = media_id.to_owned();
                                self.speech.preflight = None;
                            }
                            ui.small(format!(
                                "{duration:.2} s · {width}×{height} · {} occurrence(s)",
                                source
                                    .get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or_default()
                            ));
                            if !media_id.is_empty() && ui.small_button("Copier mediaId").clicked() {
                                ui.ctx().copy_text(media_id.to_owned());
                            }
                        });
                    }
                });
            if let Some(source) = self.speech.sources.iter().find(|item| {
                item.get("mediaId").and_then(Value::as_str)
                    == Some(self.speech.selected_media_id.as_str())
            }) {
                ui.small(format!(
                    "Sélection : {} · mediaId {}",
                    source
                        .get("fileName")
                        .and_then(Value::as_str)
                        .unwrap_or("Vidéo"),
                    self.speech.selected_media_id
                ));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Copie locale de la vidéo pour la revue");
            ui.monospace(if self.speech.review.source_path.is_empty() {
                "pas encore créée"
            } else {
                &self.speech.review.source_path
            });
        });
        ui.horizontal(|ui| {
            ui.label("Sensibilité");
            egui::ComboBox::from_id_salt("native-speech-sensitivity")
                .selected_text(self.speech.review.sensitivity.as_str())
                .show_ui(ui, |ui| {
                    for value in ["prudent", "normal", "agressif"] {
                        ui.selectable_value(
                            &mut self.speech.review.sensitivity,
                            value.to_owned(),
                            value,
                        );
                    }
                });
            ui.checkbox(
                &mut self.speech.review.keep_ambiguous,
                "Conserver les segments ambigus",
            );
            ui.checkbox(
                &mut self.speech.review.merge_short_gaps,
                "Fusionner les silences courts",
            );
        });
        ui.small("Les réglages s’appliquent au prochain précontrôle et à l’analyse. La lecture du rapport importé reste distincte de l’analyse locale.");
        if let Some(preflight) = &self.speech.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                let ready = preflight.get("ready").and_then(Value::as_bool) == Some(true);
                ui.label(
                    egui::RichText::new(if ready {
                        "Précontrôle moteur/source/espace prêt"
                    } else {
                        "Précontrôle bloquant"
                    })
                    .strong(),
                );
                if let Some(engine) = preflight.get("engine") {
                    let whisper = engine.get("ready").and_then(Value::as_bool) == Some(true);
                    let ffmpeg = engine.get("ffmpeg").and_then(Value::as_bool) == Some(true);
                    let version = engine
                        .get("analysisVersion")
                        .and_then(Value::as_str)
                        .unwrap_or("version inconnue");
                    ui.small(format!(
                        "Whisper {} · FFmpeg {} · analyse {version}",
                        if whisper { "prêt" } else { "indisponible" },
                        if ffmpeg { "prêt" } else { "indisponible" }
                    ));
                    if let Some(optional) = engine.get("optionalTools").and_then(Value::as_object) {
                        let labels = optional
                            .iter()
                            .map(|(name, value)| {
                                format!(
                                    "{name} {}",
                                    if value.as_bool() == Some(true) {
                                        "prêt"
                                    } else {
                                        "absent"
                                    }
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" · ");
                        ui.small(format!("Assistants locaux : {labels}"));
                    }
                }
                let source_mib = preflight
                    .get("sourceBytes")
                    .and_then(Value::as_u64)
                    .unwrap_or_default() as f64
                    / (1024.0 * 1024.0);
                let free_mib = preflight
                    .get("freeBytes")
                    .and_then(Value::as_u64)
                    .unwrap_or_default() as f64
                    / (1024.0 * 1024.0);
                ui.small(format!(
                    "Source : {} · {:.1} Mio · bibliothèque Desktop : {:.0} Mio libres",
                    preflight
                        .get("sourceName")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    source_mib,
                    free_mib
                ));
                for blocker in preflight
                    .get("blockers")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                }
                for warning in preflight
                    .get("warnings")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.colored_label(crate::ui_theme::warning(ui), warning);
                }
            });
        }

        let preflight = self.speech.review.preflight();
        let separation_plan = self.speech.review.separation_ranges();
        let context_matches = active.as_ref().is_some_and(|project| {
            project.project_id == self.speech.review.project_id
                && project.draft_id.as_deref() == Some(self.speech.review.draft_id.as_str())
                && project.current_revision == self.speech.review.expected_revision
                && self
                    .speech
                    .review
                    .source_media_id
                    .as_deref()
                    .is_none_or(|media_id| media_id == self.speech.selected_media_id)
        });
        ui.add_space(8.0);
        ui.columns(2, |columns| {
            columns[0].group(|ui| {
                ui.label(egui::RichText::new(if preflight.ready && context_matches { "Précontrôle prêt" } else { "Précontrôle bloquant" }).strong());
                ui.label(format!("{:.3} s · {} segment(s) à retirer · {} à conserver · {:.3} s préparées", self.speech.review.duration_seconds, preflight.remove_count, preflight.keep_count, preflight.removed_duration_seconds));
                if !context_matches { ui.colored_label(crate::ui_theme::error(ui), "Le projet actif, le brouillon lié ou sa révision ne correspond pas au contexte importé."); }
                for blocker in &preflight.blockers { ui.colored_label(crate::ui_theme::error(ui), blocker); }
            });
            columns[1].group(|ui| {
                ui.label(egui::RichText::new("Empreinte et action").strong());
                ui.label(format!("SHA-256 source : {}", self.speech.review.source_sha256.as_deref().unwrap_or("absente")));
                ui.small("Une empreinte fournie est recalculée sur la vidéo avant l’enregistrement.");
                ui.small("Cette revue n’écrit jamais dans le brouillon CapCut.");
            });
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Séparation sur copie · plan en lecture seule").strong());
            match &separation_plan {
                Ok(ranges) => {
                    ui.label(format!(
                        "{} plage(s) parlée(s) classée(s); le reste reste dans la catégorie RESTE.",
                        ranges.len()
                    ));
                    if ui
                        .add_enabled(
                            context_matches,
                            egui::Button::new("Copier le plan de séparation JSON"),
                        )
                        .clicked()
                    {
                        let plan = json!({
                            "format": "track-content-speech-separation-plan-v1",
                            "schemaVersion": 1,
                            "projectId": &self.speech.review.project_id,
                            "draftId": &self.speech.review.draft_id,
                            "expectedRevision": self.speech.review.expected_revision,
                            "sourceMediaId": &self.speech.review.source_media_id,
                            "sourceSha256": &self.speech.review.source_sha256,
                            "ranges": ranges,
                            "capcutWritePerformed": false,
                        });
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(&plan).unwrap_or_default());
                    }
                    ui.small("Ce plan reprend uniquement les plages marquées « retirer » et leur contexte visuel confirmé; il n’écrit pas dans CapCut.");
                }
                Err(reason) => {
                    ui.colored_label(crate::ui_theme::warning(ui), reason);
                }
            }
        });
        for warning in &preflight.warnings {
            ui.colored_label(crate::ui_theme::warning(ui), warning);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label("Rechercher dans les segments");
            ui.add(egui::TextEdit::singleline(&mut self.speech.search).desired_width(280.0));
            if ui.button("Copier la demande CLI JSON").clicked() {
                ui.ctx().copy_text(
                    serde_json::to_string_pretty(&self.speech.review).unwrap_or_default(),
                );
            }
            if ui
                .add_enabled(
                    !speech_io_busy,
                    egui::Button::new("Enregistrer la demande CLI…"),
                )
                .clicked()
            {
                match serde_json::to_vec_pretty(&self.speech.review) {
                    Ok(bytes) => self.start_speech_export(
                        ui.ctx(),
                        SpeechUiIoKind::ExportRequest,
                        "Enregistrer la demande speech CLI",
                        "speech-review-request.json",
                        bytes,
                    ),
                    Err(error) => {
                        self.speech.error = Some(format!(
                            "Sérialisation de la demande CLI impossible : {error}"
                        ));
                    }
                }
            }
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Contexte visuel du segment").strong());
            if let Some((media_id, timestamp_ms, texture)) = &self.speech.preview_texture {
                if media_id == &self.speech.selected_media_id {
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::new((texture.id(), texture.size_vec2()))
                            .fit_to_exact_size(egui::vec2(240.0, 240.0)));
                        ui.vertical(|ui| {
                            let file_name = self.speech.sources.iter()
                                .find(|source| source.get("mediaId").and_then(Value::as_str) == Some(media_id.as_str()))
                                .and_then(|source| source.get("fileName"))
                                .and_then(Value::as_str)
                                .unwrap_or("Vidéo CapCut");
                            ui.label(format!("{file_name} · {:.3} s", *timestamp_ms as f64 / 1000.0));
                            ui.small("Image extraite de la vidéo choisie dans le brouillon lié; aucune piste CapCut n’a été modifiée.");
                        });
                    });
                }
            } else if let Some(error) = &self.speech.preview_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            } else {
                ui.small("Dans le tableau, choisis « Voir » sur un segment pour afficher l’image correspondante de la vidéo liée.");
            }
        });
        let query = self.speech.search.trim().to_lowercase();
        let mut remove_ids = Vec::new();
        let mut preview_segment_timestamp = None;
        let selected_source_available = self.speech.sources.iter().any(|source| {
            source.get("mediaId").and_then(Value::as_str)
                == Some(self.speech.selected_media_id.as_str())
        });
        egui::ScrollArea::vertical()
            .max_height(350.0)
            .show(ui, |ui| {
                egui::Grid::new("native-speech-review-segments")
                    .striped(true)
                    .min_col_width(54.0)
                    .show(ui, |ui| {
                        ui.strong("Début s");
                        ui.strong("Fin s");
                        ui.strong("Décision");
                        ui.strong("Contexte visuel");
                        ui.strong("Image");
                        ui.strong("Confiance");
                        ui.strong("Texte / motif");
                        ui.strong("");
                        ui.end_row();
                        for segment in &mut self.speech.review.segments {
                            if !query.is_empty()
                                && !segment.text.to_lowercase().contains(&query)
                                && !segment.reason.to_lowercase().contains(&query)
                                && !segment.segment_id.to_lowercase().contains(&query)
                                && !segment
                                    .visual_context
                                    .label()
                                    .to_lowercase()
                                    .contains(&query)
                            {
                                continue;
                            }
                            ui.add(
                                egui::DragValue::new(&mut segment.start_seconds)
                                    .speed(0.05)
                                    .range(0.0..=self.speech.review.duration_seconds)
                                    .fixed_decimals(3),
                            );
                            ui.add(
                                egui::DragValue::new(&mut segment.end_seconds)
                                    .speed(0.05)
                                    .range(0.0..=self.speech.review.duration_seconds)
                                    .fixed_decimals(3),
                            );
                            egui::ComboBox::from_id_salt(format!(
                                "speech-decision-{}",
                                segment.segment_id
                            ))
                            .selected_text(segment.decision.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut segment.decision,
                                    crate::speech::Decision::Remove,
                                    "retirer",
                                );
                                ui.selectable_value(
                                    &mut segment.decision,
                                    crate::speech::Decision::Keep,
                                    "conserver",
                                );
                            });
                            ui.label(segment.visual_context.label());
                            if ui
                                .add_enabled(selected_source_available, egui::Button::new("Voir"))
                                .clicked()
                            {
                                preview_segment_timestamp =
                                    Some((segment.start_seconds + segment.end_seconds) / 2.0);
                            }
                            ui.label(
                                segment
                                    .confidence
                                    .map(|value| format!("{value:.2}"))
                                    .unwrap_or_else(|| "—".to_owned()),
                            );
                            ui.vertical(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut segment.text)
                                        .desired_width(300.0)
                                        .hint_text("Texte transcrit"),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut segment.reason)
                                        .desired_width(300.0)
                                        .hint_text("Motif"),
                                );
                            });
                            if ui.small_button("Supprimer").clicked() {
                                remove_ids.push(segment.segment_id.clone());
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(timestamp) = preview_segment_timestamp {
            self.speech.preview_timestamp = timestamp.max(0.0);
            self.speech.preview_image = None;
            self.speech.preview_texture = None;
            self.speech.preview_error = None;
            self.plan_speech_action("speech.preview-frame");
        }
        if !remove_ids.is_empty() {
            self.speech
                .review
                .segments
                .retain(|segment| !remove_ids.contains(&segment.segment_id));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Copier le rapport JSON").clicked() {
                ui.ctx().copy_text(
                    serde_json::to_string_pretty(&self.speech.review.report()).unwrap_or_default(),
                );
            }
            if ui.button("Copier le plan Markdown").clicked() {
                ui.ctx().copy_text(self.speech.review.markdown());
            }
            if ui
                .add_enabled(
                    !speech_io_busy,
                    egui::Button::new("Télécharger le rapport de revue…"),
                )
                .clicked()
            {
                match serde_json::to_vec_pretty(&self.speech.review.report()) {
                    Ok(bytes) => self.start_speech_export(
                        ui.ctx(),
                        SpeechUiIoKind::ExportReport,
                        "Enregistrer le rapport speech",
                        "speech-review-report.json",
                        bytes,
                    ),
                    Err(error) => {
                        self.speech.error =
                            Some(format!("Sérialisation du rapport impossible : {error}"));
                    }
                }
            }
            if ui
                .add_enabled(
                    preflight.ready && context_matches && !speech_io_busy,
                    egui::Button::new("Enregistrer la revue dans Opérations et résultats"),
                )
                .clicked()
            {
                self.save_speech_review(ui.ctx());
            }
        });
        self.invalidate_stale_speech_separation_plan();
        let separation_ready = context_matches
            && preflight.ready
            && separation_plan
                .as_ref()
                .is_ok_and(|ranges| !ranges.is_empty())
            && self.speech.review.analysis_version == crate::speech::ANALYSIS_VERSION
            && self
                .speech
                .review
                .source_sha256
                .as_deref()
                .is_some_and(|hash| hash.len() == 64)
            && self.speech.review.source_media_id.as_deref()
                == Some(self.speech.selected_media_id.as_str());
        let exact_title = active
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_default();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Séparer sur une copie CapCut").strong());
            ui.small(format!("Desktop précontrôlera « {exact_title} », créera une copie portant ce titre exact et appliquera trois pistes sur cette copie. Le brouillon source sera vérifié intact; la liaison changera après validation du rapport."));
            if ui
                .add_enabled(
                    separation_ready && !speech_io_busy,
                    egui::Button::new("Préparer la copie et le précontrôle CapCut"),
                )
                .clicked()
            {
                self.plan_speech_separation_copy_action(ui.ctx());
            }
            if !separation_ready {
                ui.small("Une liaison exacte, une revue valide, une analyse récente, un mediaId et son SHA-256 sont requis.");
            }
        });
        if let Some(error) = &self.speech.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.speech.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if !self.speech.review.project_id.is_empty() {
            ui.add_space(6.0);
            ui.label(format!(
                "Contexte importé : projectId {} · draftId {} · révision {}",
                self.speech.review.project_id,
                self.speech.review.draft_id,
                self.speech.review.expected_revision
            ));
        }
        self.render_module_action_shortcuts(ui, "speech");
    }
}
