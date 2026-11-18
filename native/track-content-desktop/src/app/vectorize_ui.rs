//! Vectorize source selection, run handling, and previews.

use super::{
    ArtifactAction, ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OperationRecord,
    PathBuf, Read, Screen, Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms, vectorize_preview_matches_artifact,
};

const MAX_VECTORIZE_STDOUT_JSON_BYTES: usize = 4 * 1024 * 1024;
const MAX_VECTORIZE_PROGRESS_BYTES: u64 = 16 * 1024;
const MAX_VECTORIZE_RECEIPT_BYTES: u64 = 64 * 1024;
const MAX_VECTORIZE_SOURCE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_VECTORIZE_REPORT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_VECTORIZE_SVG_BYTES: u64 = 128 * 1024 * 1024;
const MAX_VECTORIZE_MP4_BYTES: u64 = 128 * 1024 * 1024;
const MAX_VECTORIZE_POSE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_VECTORIZE_TOTAL_ARTIFACT_BYTES: u64 = 768 * 1024 * 1024;

fn read_vectorize_file_bounded(
    path: &std::path::Path,
    limit: u64,
    label: &str,
) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {label} : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de lire les métadonnées de {label} : {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{label} n’est pas un fichier ordinaire."));
    }
    if metadata.len() > limit {
        return Err(format!("{label} dépasse la limite de {limit} octets."));
    }

    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de lire {label} : {error}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!(
            "{label} a dépassé la limite de {limit} octets pendant sa lecture."
        ));
    }
    Ok(bytes)
}

fn vectorize_artifact_limit(name: &str) -> Option<u64> {
    if name.starts_with("source.") {
        Some(MAX_VECTORIZE_SOURCE_BYTES)
    } else if name == "report.json" {
        Some(MAX_VECTORIZE_REPORT_BYTES)
    } else if name == "output.mp4" {
        Some(MAX_VECTORIZE_MP4_BYTES)
    } else if name.starts_with("pose-") && name.ends_with(".png") {
        Some(MAX_VECTORIZE_POSE_BYTES)
    } else if name.ends_with(".svg") {
        Some(MAX_VECTORIZE_SVG_BYTES)
    } else {
        None
    }
}

fn hash_vectorize_artifact(
    path: &std::path::Path,
    name: &str,
    expected_size: u64,
    limit: u64,
) -> Result<(u64, String), String> {
    if expected_size > limit {
        return Err(format!(
            "L’artefact Vectorize {name} dépasse sa limite de {limit} octets."
        ));
    }
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir l’artefact Vectorize {name} : {error}"))?;
    let metadata = file.metadata().map_err(|error| {
        format!("Impossible de lire les métadonnées de l’artefact Vectorize {name} : {error}")
    })?;
    if !metadata.is_file() {
        return Err(format!(
            "L’artefact Vectorize {name} n’est pas un fichier ordinaire."
        ));
    }
    if metadata.len() != expected_size {
        return Err(format!(
            "La taille de l’artefact Vectorize {name} ne correspond pas à son reçu."
        ));
    }

    let mut digest = Sha256::new();
    let mut read_bytes = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            format!("Lecture interrompue pendant la vérification de Vectorize {name} : {error}")
        })?;
        if count == 0 {
            break;
        }
        read_bytes = read_bytes.saturating_add(count as u64);
        if read_bytes > limit || read_bytes > expected_size {
            return Err(format!(
                "L’artefact Vectorize {name} a dépassé sa taille autorisée pendant le hachage."
            ));
        }
        digest.update(&buffer[..count]);
    }
    if read_bytes != expected_size {
        return Err(format!(
            "La taille de l’artefact Vectorize {name} a changé pendant le hachage."
        ));
    }
    Ok((read_bytes, format!("{:x}", digest.finalize())))
}

fn vectorize_stdout_json(run: &Value) -> Result<Option<Value>, String> {
    let mut oversized = false;
    let parsed = run
        .get("logs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
        .find_map(|entry| {
            let line = entry.get("message").and_then(Value::as_str)?;
            if line.len() > MAX_VECTORIZE_STDOUT_JSON_BYTES {
                oversized = true;
                return None;
            }
            serde_json::from_str::<Value>(line).ok()
        });
    if parsed.is_some() {
        Ok(parsed)
    } else if oversized {
        Err(format!(
            "Le message JSON stdout Vectorize dépasse la limite de {} octets.",
            MAX_VECTORIZE_STDOUT_JSON_BYTES
        ))
    } else {
        Ok(None)
    }
}

#[derive(Default)]
pub(super) struct VectorizeUiIoState {
    next_generation: u64,
    latest_generation: std::collections::HashMap<VectorizeIoKey, u64>,
    tasks: Vec<VectorizeUiIoTask>,
    retry_registration: std::collections::HashMap<(String, String), Value>,
    registration_errors: std::collections::HashMap<(String, String), String>,
    retry_sources: Option<(String, Value, i64)>,
    preview_pending: Option<(String, String, u64)>,
    preview_error: Option<(String, String, String)>,
    progress_pending: Option<(String, String, u64)>,
    progress_error: Option<(String, String, String)>,
    repaint_context: Option<egui::Context>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VectorizeIoKind {
    RegisterSources,
    RegisterRun,
    Preview,
    Progress,
    RevealArtifact,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct VectorizeIoKey {
    kind: VectorizeIoKind,
    project_id: String,
    item_id: Option<String>,
}

struct VectorizeUiIoTask {
    generation: u64,
    context_key: String,
    key: VectorizeIoKey,
    receiver: std::sync::mpsc::Receiver<Result<VectorizeUiIoResult, String>>,
}

enum VectorizeUiIoResult {
    Registration {
        project_id: String,
        run_id: Option<String>,
        script_id: String,
        operation_status: String,
        operation_error: Option<String>,
        receipt: Option<Value>,
        operations: Vec<OperationRecord>,
        artifacts: Vec<ArtifactRecord>,
    },
    SourcesRegistered {
        project_id: String,
        operations: Vec<OperationRecord>,
        artifacts: Vec<ArtifactRecord>,
    },
    Preview {
        media_id: String,
        image: image::RgbaImage,
    },
    Progress(Option<Value>),
    Revealed,
}

impl VectorizeUiIoState {
    fn next_generation(&mut self, key: VectorizeIoKey) -> u64 {
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        self.latest_generation.insert(key, self.next_generation);
        self.next_generation
    }

    fn is_current(&self, task: &VectorizeUiIoTask) -> bool {
        self.latest_generation.get(&task.key) == Some(&task.generation)
    }
}

impl TrackContentApp {
    fn spawn_vectorize_io<F>(
        &mut self,
        ctx: &egui::Context,
        key: VectorizeIoKey,
        context_key: String,
        worker_name: &'static str,
        work: F,
    ) -> u64
    where
        F: FnOnce() -> Result<VectorizeUiIoResult, String> + Send + 'static,
    {
        let generation = self.vectorize.io.next_generation(key.clone());
        let (sender, receiver) = std::sync::mpsc::channel();
        let repaint = ctx.clone();
        let spawn = std::thread::Builder::new()
            .name(worker_name.to_owned())
            .spawn(move || {
                let result = work();
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        let receiver = match spawn {
            Ok(_) => receiver,
            Err(error) => {
                let (sender, receiver) = std::sync::mpsc::channel();
                let _ = sender.send(Err(format!(
                    "Le worker {worker_name} n’a pas pu démarrer : {error}"
                )));
                receiver
            }
        };
        self.vectorize.io.tasks.push(VectorizeUiIoTask {
            generation,
            context_key,
            key,
            receiver,
        });
        generation
    }

    fn current_vectorize_context_key(&self) -> String {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .map(|project| {
                format!(
                    "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
                    project.project_id,
                    project.draft_id.as_deref().unwrap_or_default(),
                    project.title,
                    project.capcut_title.as_deref().unwrap_or_default(),
                    project.current_revision
                )
            })
            .unwrap_or_else(|| self.shell.project_id.clone())
    }

    fn retry_vectorize_sources_registration(&mut self) {
        let Some((project_id, report, duration_ms)) = self.vectorize.io.retry_sources.clone()
        else {
            return;
        };
        if project_id != self.shell.project_id {
            return;
        }
        self.record_vectorize_sources_operation(&report, duration_ms);
        self.vectorize.error = None;
    }

    fn retry_vectorize_run_registration(&mut self, project_id: &str, run_id: &str) {
        let retry_key = (project_id.to_owned(), run_id.to_owned());
        let Some(run) = self
            .vectorize
            .io
            .retry_registration
            .get(&retry_key)
            .cloned()
        else {
            return;
        };
        if project_id != self.shell.project_id {
            return;
        }
        self.vectorize.io.registration_errors.remove(&retry_key);
        self.vectorize.registered_runs.remove(run_id);
        self.process_vectorize_script_result(&run);
    }

    fn reveal_vectorize_artifact(&mut self, artifact: &ArtifactRecord, ctx: &egui::Context) {
        let project_id = self.shell.project_id.clone();
        let artifact_id = artifact.artifact_id.clone();
        let storage_ref = artifact.storage_ref.clone();
        let context_key = self.current_vectorize_context_key();
        let key = VectorizeIoKey {
            kind: VectorizeIoKind::RevealArtifact,
            project_id: project_id.clone(),
            item_id: Some(artifact_id),
        };
        self.spawn_vectorize_io(
            ctx,
            key,
            context_key,
            "vectorize-reveal-artifact",
            move || {
                let path = local_desktop_artifact_path(&storage_ref)?;
                let mut command = std::process::Command::new("explorer.exe");
                command.arg("/select,").arg(path);
                command.spawn().map_err(|error| {
                    format!("Impossible d’ouvrir l’Explorateur sur le résultat Vectorize : {error}")
                })?;
                Ok(VectorizeUiIoResult::Revealed)
            },
        );
    }

    fn poll_vectorize_ui_io(&mut self, ctx: &egui::Context) {
        self.vectorize.io.repaint_context = Some(ctx.clone());
        let tasks = std::mem::take(&mut self.vectorize.io.tasks);
        let mut pending = Vec::new();
        let mut completed = Vec::new();
        for task in tasks {
            match task.receiver.try_recv() {
                Ok(result) => completed.push((task, result)),
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(task),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => completed.push((
                    task,
                    Err(
                        "Le worker Vectorize s’est arrêté sans transmettre de résultat.".to_owned(),
                    ),
                )),
            }
        }
        self.vectorize.io.tasks = pending;
        if !self.vectorize.io.tasks.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        let context_key = self.current_vectorize_context_key();
        for (task, result) in completed {
            if self
                .vectorize
                .io
                .preview_pending
                .as_ref()
                .is_some_and(|(_, _, generation)| *generation == task.generation)
            {
                self.vectorize.io.preview_pending = None;
            }
            if self
                .vectorize
                .io
                .progress_pending
                .as_ref()
                .is_some_and(|(_, _, generation)| *generation == task.generation)
            {
                self.vectorize.io.progress_pending = None;
            }
            if !self.vectorize.io.is_current(&task) {
                continue;
            }
            let project_matches = task.key.project_id == self.shell.project_id;
            let context_matches = task.context_key == context_key;
            match result {
                Err(error) => match task.key.kind {
                    VectorizeIoKind::RegisterSources
                        if project_matches
                            && context_matches
                            && self.vectorize.io.retry_sources.as_ref().is_some_and(
                                |(project_id, report, _)| {
                                    project_id == &task.key.project_id
                                        && report.get("checkedAt").and_then(Value::as_str)
                                            == task.key.item_id.as_deref()
                                },
                            ) =>
                    {
                        self.vectorize.error = Some(format!(
                            "Images inspectées, mais leur opération n’a pas été inscrite dans Opérations et résultats : {error}"
                        ));
                    }
                    VectorizeIoKind::RegisterRun => {
                        if let Some(run_id) = task.key.item_id.as_ref() {
                            self.vectorize.io.registration_errors.insert(
                                (task.key.project_id.clone(), run_id.clone()),
                                format!("Le résultat Vectorize n’a pas été inscrit dans Opérations et résultats : {error}"),
                            );
                        }
                        if project_matches && context_matches {
                            self.vectorize.error = Some(format!(
                                "Le résultat Vectorize n’a pas été inscrit dans Opérations et résultats : {error}"
                            ));
                        }
                    }
                    VectorizeIoKind::Preview if project_matches && context_matches => {
                        if let Some(media_id) = task.key.item_id.clone() {
                            self.vectorize.io.preview_pending = None;
                            self.vectorize.io.preview_error =
                                Some((task.key.project_id, media_id, error.clone()));
                            self.vectorize.error = Some(error);
                        }
                    }
                    VectorizeIoKind::Progress if project_matches && context_matches => {
                        self.vectorize.io.progress_pending = None;
                        self.vectorize.io.progress_error = Some((
                            task.key.project_id,
                            task.key.item_id.unwrap_or_default(),
                            error,
                        ));
                    }
                    VectorizeIoKind::RevealArtifact if project_matches && context_matches => {
                        self.vectorize.error = Some(error);
                    }
                    _ => {}
                },
                Ok(VectorizeUiIoResult::SourcesRegistered {
                    project_id,
                    operations,
                    artifacts,
                }) => {
                    if project_id != task.key.project_id {
                        continue;
                    }
                    if self.vectorize.io.retry_sources.as_ref().is_some_and(
                        |(retry_project, report, _)| {
                            retry_project == &project_id
                                && report.get("checkedAt").and_then(Value::as_str)
                                    == task.key.item_id.as_deref()
                        },
                    ) {
                        self.vectorize.io.retry_sources = None;
                    }
                    if project_id == self.shell.project_id && context_matches {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                        self.vectorize.error = None;
                    }
                }
                Ok(VectorizeUiIoResult::Registration {
                    project_id,
                    run_id,
                    script_id,
                    operation_status,
                    operation_error,
                    receipt,
                    operations,
                    artifacts,
                }) => {
                    if project_id != task.key.project_id
                        || run_id.as_deref() != task.key.item_id.as_deref()
                    {
                        if let Some(task_run_id) = task.key.item_id.as_ref() {
                            self.vectorize.io.registration_errors.insert(
                                (task.key.project_id.clone(), task_run_id.clone()),
                                "Le résultat Vectorize reçu ne correspond pas au projet/run demandé.".to_owned(),
                            );
                        }
                        continue;
                    }
                    if project_matches && context_matches {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                        let retry_key = (project_id.clone(), run_id.clone().unwrap_or_default());
                        if operation_status == "failed" {
                            self.vectorize.io.registration_errors.insert(
                                retry_key,
                                operation_error.clone().unwrap_or_else(|| {
                                    "Le résultat Vectorize a été inscrit avec le statut failed."
                                        .to_owned()
                                }),
                            );
                        } else {
                            self.vectorize.io.retry_registration.remove(&retry_key);
                            self.vectorize.io.registration_errors.remove(&retry_key);
                        }
                        if let Some(receipt) = receipt.as_ref() {
                            match script_id.as_str() {
                                "vectorize.preflight" if operation_status == "completed" => {
                                    self.vectorize.preflight = Some(receipt.clone());
                                    self.vectorize.notice = Some(
                                        if receipt.get("ready").and_then(Value::as_bool)
                                            == Some(true)
                                        {
                                            "Précontrôle Vectorize prêt; le rendu reste soumis à confirmation Desktop.".to_owned()
                                        } else {
                                            "Le précontrôle Vectorize a trouvé des blocages; aucun rendu n’a démarré.".to_owned()
                                        },
                                    );
                                }
                                "vectorize.run" if operation_status == "completed" => {
                                    if self.artifacts.image_project == project_id
                                        && self.artifacts.image_preview_tool_id == "vectorize"
                                        && self
                                            .artifacts
                                            .image_preview
                                            .as_ref()
                                            .is_some_and(|(name, _)| name == "optimized.svg")
                                    {
                                        self.artifacts.image_preview = None;
                                        self.artifacts.image_project.clear();
                                        self.artifacts.image_preview_artifact_id.clear();
                                        self.artifacts.image_preview_tool_id.clear();
                                    }
                                    self.vectorize.job_id = receipt
                                        .get("jobId")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                        .to_owned();
                                    self.vectorize.result = Some(receipt.clone());
                                    self.vectorize.notice = Some("SVG, MP4 et images de référence vérifiés puis inscrits dans Opérations et résultats.".to_owned());
                                }
                                "vectorize.export" if operation_status == "completed" => {
                                    let created =
                                        receipt.pointer("/result/created").and_then(Value::as_bool)
                                            == Some(true);
                                    self.vectorize.notice = Some(if created {
                                        "Nouvelle piste Vectorize ajoutée et vérifiée; les pistes existantes restent intactes.".to_owned()
                                    } else {
                                        "La piste Vectorize existe déjà; l’export idempotent n’a rien ajouté.".to_owned()
                                    });
                                }
                                _ => {}
                            }
                        }
                        self.vectorize.error = operation_error;
                    } else if let Some(run_id) = run_id {
                        let retry_key = (project_id, run_id);
                        self.vectorize.io.registration_errors.insert(
                            retry_key,
                            "Résultat enregistré, mais le contexte Vectorize a changé avant le rechargement de l’écran; réessayez l’inscription depuis le projet d’origine.".to_owned(),
                        );
                    }
                }
                Ok(VectorizeUiIoResult::Preview { media_id, image })
                    if project_matches
                        && context_matches
                        && self.vectorize.selected_media_id == media_id =>
                {
                    let size = [image.width() as usize, image.height() as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                    let texture = ctx.load_texture(
                        format!("vectorize-source-{media_id}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.vectorize.preview = Some((media_id.clone(), texture));
                    self.vectorize.io.preview_pending = None;
                    self.vectorize.io.preview_error = None;
                    self.vectorize.error = None;
                }
                Ok(VectorizeUiIoResult::Preview { .. }) => {}
                Ok(VectorizeUiIoResult::Progress(progress))
                    if project_matches && context_matches =>
                {
                    self.vectorize.io.progress_pending = None;
                    self.vectorize.io.progress_error = None;
                    if let Some(progress) = progress {
                        self.vectorize.progress = Some(progress);
                    }
                }
                Ok(VectorizeUiIoResult::Progress(_)) => {}
                Ok(VectorizeUiIoResult::Revealed) if project_matches && context_matches => {
                    self.vectorize.error = None;
                }
                Ok(VectorizeUiIoResult::Revealed) => {}
            }
        }
    }
}

fn save_vectorize_sources_operation(
    report: &Value,
    duration_ms: i64,
) -> Result<(Vec<OperationRecord>, Vec<ArtifactRecord>), String> {
    let Some(project_id) = report.get("projectId").and_then(Value::as_str) else {
        return Err("Le rapport de ressources Vectorize ne contient pas de projectId.".to_owned());
    };
    let draft_id = report
        .get("draftId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let images = report
        .get("images")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
        .map(|image| {
            json!({
                "mediaId": image.get("mediaId"),
                "fileName": image.get("fileName"),
                "width": image.get("width"),
                "height": image.get("height"),
                "available": image.get("available"),
            })
        })
        .collect::<Vec<_>>();
    let fallback_now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let completed_at_ms = report
        .get("checkedAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or(fallback_now_ms);
    let operation_key = format!(
        "{}\u{1f}{}\u{1f}{}",
        project_id,
        report
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default(),
        report
            .get("fingerprint")
            .and_then(Value::as_str)
            .unwrap_or_default()
    );
    let operation = OperationRecord {
        operation_id: format!(
            "vectorize-sources-{:x}",
            Sha256::digest(operation_key.as_bytes())
        ),
        project_id: project_id.to_owned(),
        draft_id: Some(draft_id.clone()),
        tool_id: "vectorize".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action": "list-capcut-images"}),
        inputs: json!({"draftId": draft_id, "projectTitle": report.get("projectTitle")}),
        outputs: json!({
            "schemaVersion": 1,
            "fingerprint": report.get("fingerprint"),
            "checkedAt": report.get("checkedAt"),
            "photoCount": images.len(),
            "availablePhotoCount": images.iter().filter(|image| image.get("available").and_then(Value::as_bool) == Some(true)).count(),
            "images": images,
        }),
        error: None,
        created_at_ms: completed_at_ms,
        started_at_ms: Some(completed_at_ms.saturating_sub(duration_ms.max(0))),
        completed_at_ms: Some(completed_at_ms),
        duration_ms: Some(duration_ms.max(0)),
    };
    let mut database = Database::open().map_err(|error| error.to_string())?;
    database
        .save_operation_record(&operation)
        .map_err(|error| error.to_string())?;
    let operations = database
        .list_operations(project_id)
        .map_err(|error| error.to_string())?;
    let artifacts = database
        .list_artifacts(project_id)
        .map_err(|error| error.to_string())?;
    Ok((operations, artifacts))
}

fn read_vectorize_progress(
    desktop_root: &std::path::Path,
    progress_path: &std::path::Path,
    project_id: &str,
    run_id: &str,
    inputs: &Value,
) -> Result<Option<Value>, String> {
    let file_info = match std::fs::symlink_metadata(progress_path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "Impossible de lire les métadonnées de progression Vectorize : {error}"
            ));
        }
    };
    if !file_info.is_file() || file_info.file_type().is_symlink() {
        return Err(
            "Le fichier de progression Vectorize n’est pas un fichier ordinaire.".to_owned(),
        );
    }
    let root = desktop_root.canonicalize().map_err(|error| {
        format!("Impossible de résoudre le dossier Desktop pour la progression Vectorize : {error}")
    })?;
    let file = progress_path.canonicalize().map_err(|error| {
        format!("Impossible de résoudre le fichier de progression Vectorize : {error}")
    })?;
    if !file.starts_with(root) {
        return Err("Le fichier de progression Vectorize sort du dossier Desktop.".to_owned());
    }
    let bytes = read_vectorize_file_bounded(
        &file,
        MAX_VECTORIZE_PROGRESS_BYTES,
        "Le fichier de progression Vectorize",
    )?;
    let contents = String::from_utf8(bytes)
        .map_err(|error| format!("La progression Vectorize n’est pas un texte UTF-8 : {error}"))?;
    let value = serde_json::from_str::<Value>(&contents).map_err(|error| {
        format!("Le fichier de progression Vectorize n’est pas un JSON valide : {error}")
    })?;
    let expected_revision = inputs
        .get("expectedRevision")
        .and_then(Value::as_str)
        .and_then(|text| text.parse::<i64>().ok());
    if value.get("schemaVersion").and_then(Value::as_u64) == Some(1)
        && value.get("toolId").and_then(Value::as_str) == Some("vectorize")
        && value.get("projectId").and_then(Value::as_str) == Some(project_id)
        && value.get("draftId").and_then(Value::as_str)
            == inputs.get("draftId").and_then(Value::as_str)
        && value.get("expectedRevision").and_then(Value::as_i64) == expected_revision
        && value.get("runId").and_then(Value::as_str) == Some(run_id)
        && value.get("sourceMediaId").and_then(Value::as_str)
            == inputs.get("sourceMediaId").and_then(Value::as_str)
        && value.get("profile").and_then(Value::as_str)
            == inputs.get("profile").and_then(Value::as_str)
    {
        Ok(Some(value))
    } else {
        Err("La progression Vectorize ne correspond pas au projet, au run et aux paramètres actifs.".to_owned())
    }
}

impl TrackContentApp {
    fn request_vectorize_sources(&mut self) {
        let Some(project) = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned()
        else {
            self.vectorize.error =
                Some("Choisis un projet Desktop avant d’inspecter ses images CapCut.".to_owned());
            return;
        };
        let Some(draft_id) = project
            .draft_id
            .as_deref()
            .filter(|draft_id| !draft_id.trim().is_empty())
        else {
            self.vectorize.error = Some("Ce projet n’a pas de brouillon CapCut lié.".to_owned());
            return;
        };
        if project.capcut_title.as_deref() != Some(project.title.as_str())
            || self.shell.draft_id != draft_id
        {
            self.vectorize.error = Some("Inspection bloquée : le titre Studio et CapCut doit être identique et le draftId doit être celui de la liaison persistante.".to_owned());
            return;
        }
        let Some(bridge) = &self.scripts.bridge else {
            self.vectorize.error = Some(
                "Le moteur local du registre et des adaptateurs n’est pas disponible.".to_owned(),
            );
            return;
        };
        self.vectorize.error = None;
        self.vectorize.notice = None;
        self.vectorize.loading = true;
        self.vectorize.request_started_at = Some(Instant::now());
        if let Err(error) = bridge.send(json!({
            "id": "vectorize.sources",
            "command": "vectorize.sources",
            "project_id": project.project_id,
            "draft_id": draft_id,
            "project_title": project.title,
        })) {
            self.vectorize.loading = false;
            self.vectorize.request_started_at = None;
            self.vectorize.error = Some(error);
        }
    }

    pub(super) fn record_vectorize_sources_operation(&mut self, report: &Value, duration_ms: i64) {
        let Some(project_id) = report
            .get("projectId")
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return;
        };
        let report = report.clone();
        let duration_ms = duration_ms.max(0);
        let context_key = self.current_vectorize_context_key();
        let key = VectorizeIoKey {
            kind: VectorizeIoKind::RegisterSources,
            project_id: project_id.clone(),
            item_id: report
                .get("checkedAt")
                .and_then(Value::as_str)
                .map(str::to_owned),
        };
        self.vectorize.io.retry_sources = Some((project_id.clone(), report.clone(), duration_ms));
        let context = self
            .vectorize
            .io
            .repaint_context
            .clone()
            .unwrap_or_default();
        self.spawn_vectorize_io(
            &context,
            key,
            context_key,
            "vectorize-sources-register",
            move || {
                let (operations, artifacts) =
                    save_vectorize_sources_operation(&report, duration_ms)?;
                Ok(VectorizeUiIoResult::SourcesRegistered {
                    project_id,
                    operations,
                    artifacts,
                })
            },
        );
    }

    pub(super) fn process_vectorize_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "vectorize.preflight" | "vectorize.run" | "vectorize.export"
        ) {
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
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty()
            || project_id.is_empty()
            || project_id == "desktop-global"
            || !self.vectorize.registered_runs.insert(run_id.to_owned())
        {
            return;
        }
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let expected_revision = inputs
            .get("expectedRevision")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<i64>().ok());
        let project_title = inputs
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let link_matches = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .is_some_and(|project| {
                project.draft_id.as_deref() == Some(draft_id)
                    && project.title == project_title
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
                    && Some(project.current_revision) == expected_revision
            });
        let run = run.clone();
        let run_id = run_id.to_owned();
        let context_key = self.current_vectorize_context_key();
        let key = VectorizeIoKey {
            kind: VectorizeIoKind::RegisterRun,
            project_id: project_id.clone(),
            item_id: Some(run_id.clone()),
        };
        self.vectorize
            .io
            .retry_registration
            .insert((project_id, run_id), run.clone());
        let context = self
            .vectorize
            .io
            .repaint_context
            .clone()
            .unwrap_or_default();
        self.spawn_vectorize_io(
            &context,
            key,
            context_key,
            "vectorize-run-register",
            move || Self::persist_vectorize_script_result(&run, link_matches),
        );
    }

    fn persist_vectorize_script_result(
        run: &Value,
        link_matches: bool,
    ) -> Result<VectorizeUiIoResult, String> {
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
        let inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let draft_id = inputs
            .get("draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let project_title = inputs
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let expected_revision = inputs
            .get("expectedRevision")
            .and_then(Value::as_str)
            .and_then(|value| value.parse::<i64>().ok());
        let profile = inputs
            .get("profile")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let source_media_id = inputs
            .get("sourceMediaId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let prompt = inputs
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let link_matches = link_matches;
        let mut receipt_error = None;
        let stdout_receipt = match vectorize_stdout_json(run) {
            Ok(receipt) => receipt,
            Err(error) => {
                receipt_error = Some(error);
                None
            }
        };
        let receipt = stdout_receipt.and_then(|value| {
            if value.get("format").and_then(Value::as_str)
                != Some("track-content-vectorize-result-pointer-v1")
            {
                return Some(value);
            }
            if value.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || value.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || value.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
            {
                receipt_error = Some("Le pointeur du reçu Vectorize n’est pas rattaché au projet et au brouillon du run.".to_owned());
                return None;
            }
            let Some(storage_ref) = value.get("receiptPath").and_then(Value::as_str) else {
                receipt_error = Some("Le pointeur Vectorize ne contient pas de chemin de reçu.".to_owned());
                return None;
            };
            let path = match local_desktop_artifact_path(storage_ref) {
                Ok(path) => path,
                Err(error) => {
                    receipt_error = Some(format!("Impossible de résoudre le reçu Vectorize : {error}"));
                    return None;
                }
            };
            let bytes = match read_vectorize_file_bounded(
                &path,
                MAX_VECTORIZE_RECEIPT_BYTES,
                "Le reçu Vectorize",
            ) {
                Ok(bytes) => bytes,
                Err(error) => {
                    receipt_error = Some(error);
                    return None;
                }
            };
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(receipt) => Some(receipt),
                Err(error) => {
                    receipt_error = Some(format!("Le reçu Vectorize n’est pas un JSON valide : {error}"));
                    None
                }
            }
        });
        let created_at_ms = run
            .get("createdAt")
            .and_then(parse_run_timestamp_ms)
            .unwrap_or_default();
        let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
        let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
        let mut operation_status = if status == "completed" {
            "completed"
        } else {
            "failed"
        };
        let mut operation_error = run.get("error").and_then(Value::as_str).map(str::to_owned);
        let mut artifacts = Vec::new();

        if status == "completed" && !link_matches {
            operation_status = "failed";
            operation_error = Some(
                "Le projet actif ou sa liaison CapCut a changé pendant Vectorize; résultat rejeté."
                    .to_owned(),
            );
        }
        if status == "completed" && receipt.is_none() {
            operation_status = "failed";
            operation_error = Some(receipt_error.unwrap_or_else(|| {
                "La commande Vectorize s’est terminée sans reçu JSON vérifiable.".to_owned()
            }));
        }
        if let Some(receipt) = receipt
            .as_ref()
            .filter(|_| status == "completed" && operation_status != "failed")
        {
            if script_id == "vectorize.preflight" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-vectorize-preflight-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("projectId").and_then(Value::as_str)
                        == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("promptSha256").and_then(Value::as_str)
                        == Some(expected_prompt_hash.as_str());
                if !valid {
                    operation_status = "failed";
                    operation_error = Some(
                        "Le préflight Vectorize ne correspond pas aux paramètres Desktop affichés."
                            .to_owned(),
                    );
                }
            } else if script_id == "vectorize.run" {
                let expected_prompt_hash = format!("{:x}", Sha256::digest(prompt.as_bytes()));
                let job_id = receipt
                    .get("jobId")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let source_name = match receipt.get("sourceMimeType").and_then(Value::as_str) {
                    Some("image/jpeg") => "source.jpg",
                    Some("image/webp") => "source.webp",
                    _ => "source.png",
                };
                let expected_names: BTreeSet<String> = [
                    source_name,
                    "traced.svg",
                    "cleaned.svg",
                    "optimized.svg",
                    "output.mp4",
                    "report.json",
                ]
                .into_iter()
                .map(str::to_owned)
                .chain((1..=9).map(|index| format!("pose-{index}.png")))
                .collect();
                let project_key = format!("{:x}", Sha256::digest(project_id.as_bytes()));
                let expected_directory = crate::desktop_data::local_root_os()
                    .map(PathBuf::from)
                    .map(|root| {
                        root.join("TrackContent")
                            .join("Desktop")
                            .join("artifacts")
                            .join("vectorize")
                            .join(&project_key[..24])
                            .join(job_id)
                    });
                let expected_directory = expected_directory
                    .as_ref()
                    .and_then(|path| path.canonicalize().ok());
                let receipt_directory = receipt
                    .get("resultDirectory")
                    .and_then(Value::as_str)
                    .and_then(|path| PathBuf::from(path).canonicalize().ok());
                let result_directory_matches =
                    expected_directory.is_some() && expected_directory == receipt_directory;
                let mut seen = BTreeSet::new();
                let output_items = receipt.get("artifacts").and_then(Value::as_array);
                let identity_valid = receipt.get("format").and_then(Value::as_str)
                    == Some("track-content-vectorize-result-v1")
                    && receipt.get("schemaVersion").and_then(Value::as_u64) == Some(1)
                    && receipt.get("status").and_then(Value::as_str) == Some("completed")
                    && receipt.get("projectId").and_then(Value::as_str)
                        == Some(project_id.as_str())
                    && receipt.get("draftId").and_then(Value::as_str) == Some(draft_id.as_str())
                    && receipt.get("projectTitle").and_then(Value::as_str) == Some(project_title)
                    && receipt.get("expectedRevision").and_then(Value::as_i64) == expected_revision
                    && receipt.get("sourceMediaId").and_then(Value::as_str)
                        == Some(source_media_id)
                    && matches!(
                        receipt.get("sourceMimeType").and_then(Value::as_str),
                        Some("image/png" | "image/jpeg" | "image/webp")
                    )
                    && receipt.get("profile").and_then(Value::as_str) == Some(profile)
                    && receipt.get("prompt").and_then(Value::as_str) == Some(prompt)
                    && receipt.get("promptSha256").and_then(Value::as_str)
                        == Some(expected_prompt_hash.as_str())
                    && job_id.len() == 36
                    && job_id
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
                    && receipt
                        .get("sourceSha256")
                        .and_then(Value::as_str)
                        .is_some_and(|hash| {
                            hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                        })
                    && result_directory_matches;
                if !identity_valid
                    || output_items.is_none_or(|items| items.len() != expected_names.len())
                {
                    operation_status = "failed";
                    operation_error = Some("Le reçu Vectorize est incomplet ou n’est pas rattaché au projet, au brouillon, au profil et au prompt actifs.".to_owned());
                } else if let (Some(items), Some(expected_directory)) =
                    (output_items, expected_directory.as_ref())
                {
                    let mut total_artifact_bytes = 0u64;
                    for (index, item) in items.iter().enumerate() {
                        if operation_status == "failed" {
                            break;
                        }
                        let storage_ref = item
                            .get("storageRef")
                            .and_then(Value::as_str)
                            .unwrap_or_default();
                        let name = item.get("name").and_then(Value::as_str).unwrap_or_default();
                        let artifact_path = match local_desktop_artifact_path(storage_ref) {
                            Ok(path) => path,
                            Err(error) => {
                                operation_error = Some(error);
                                operation_status = "failed";
                                break;
                            }
                        };
                        let expected_kind = if name.ends_with(".mp4") {
                            "video"
                        } else if name.ends_with(".svg") {
                            "vector"
                        } else if [".png", ".jpg", ".webp"]
                            .iter()
                            .any(|extension| name.ends_with(extension))
                        {
                            "image"
                        } else {
                            "report"
                        };
                        let expected_mime = if name.ends_with(".mp4") {
                            "video/mp4"
                        } else if name.ends_with(".svg") {
                            "image/svg+xml"
                        } else if name.ends_with(".jpg") {
                            "image/jpeg"
                        } else if name.ends_with(".webp") {
                            "image/webp"
                        } else if name.ends_with(".png") {
                            "image/png"
                        } else {
                            "application/json"
                        };
                        if !expected_names.contains(name)
                            || !seen.insert(name.to_owned())
                            || artifact_path.parent() != Some(expected_directory.as_path())
                            || artifact_path.file_name().and_then(|value| value.to_str())
                                != Some(name)
                            || item.get("kind").and_then(Value::as_str) != Some(expected_kind)
                            || item.get("mimeType").and_then(Value::as_str) != Some(expected_mime)
                        {
                            operation_error = Some(format!(
                                "L’artefact Vectorize {} est hors du dossier attendu ou possède un type inattendu.",
                                index + 1
                            ));
                            operation_status = "failed";
                            break;
                        }
                        let Some(limit) = vectorize_artifact_limit(name) else {
                            operation_error = Some(format!(
                                "Aucune limite de lecture Vectorize n’est définie pour l’artefact {name}."
                            ));
                            operation_status = "failed";
                            break;
                        };
                        let Some(expected_size) = item.get("sizeBytes").and_then(Value::as_u64)
                        else {
                            operation_error = Some(format!(
                                "Le reçu Vectorize ne précise pas la taille de l’artefact {name}."
                            ));
                            operation_status = "failed";
                            break;
                        };
                        let Some(next_total) = total_artifact_bytes.checked_add(expected_size)
                        else {
                            operation_error = Some(
                                "La taille totale des artefacts Vectorize dépasse la capacité de vérification.".to_owned(),
                            );
                            operation_status = "failed";
                            break;
                        };
                        if next_total > MAX_VECTORIZE_TOTAL_ARTIFACT_BYTES {
                            operation_error = Some(format!(
                                "Les artefacts Vectorize dépassent la limite totale de {} Mio.",
                                MAX_VECTORIZE_TOTAL_ARTIFACT_BYTES / (1024 * 1024)
                            ));
                            operation_status = "failed";
                            break;
                        }
                        total_artifact_bytes = next_total;
                        let (actual_size, actual_sha) = match hash_vectorize_artifact(
                            &artifact_path,
                            name,
                            expected_size,
                            limit,
                        ) {
                            Ok(result) => result,
                            Err(error) => {
                                operation_error = Some(error);
                                operation_status = "failed";
                                break;
                            }
                        };
                        if item.get("sha256").and_then(Value::as_str) != Some(actual_sha.as_str())
                            || (name.starts_with("source.")
                                && receipt.get("sourceSha256").and_then(Value::as_str)
                                    != Some(actual_sha.as_str()))
                        {
                            operation_error = Some(format!(
                                "La taille ou l’empreinte de l’artefact Vectorize {} ne correspond pas au reçu.",
                                index + 1
                            ));
                            operation_status = "failed";
                            break;
                        }
                        artifacts.push(ArtifactRecord {
                            artifact_id: format!("vectorize-{job_id}-{index}"), project_id: project_id.clone(), tool_id: "vectorize".to_owned(),
                            kind: expected_kind.to_owned(), name: name.to_owned(), mime_type: expected_mime.to_owned(),
                            storage_ref: artifact_path.to_string_lossy().into_owned(), sha256: actual_sha, prompt: Some(prompt.to_owned()),
                            metadata: json!({"jobId": job_id, "profile": profile, "sourceMediaId": source_media_id, "sizeBytes": actual_size}),
                            created_at_ms, updated_at_ms: created_at_ms,
                        });
                    }
                    if operation_status != "failed" && seen != expected_names {
                        operation_status = "failed";
                        operation_error = Some("Le rendu Vectorize n’a pas livré les six fichiers de chaîne et les neuf poses attendues.".to_owned());
                        artifacts.clear();
                    }
                    if operation_status == "failed" {
                        artifacts.clear();
                    }
                }
            } else if receipt.get("format").and_then(Value::as_str)
                != Some("track-content-vectorize-capcut-export-v1")
                || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
                || receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
                || receipt.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || receipt.get("projectTitle").and_then(Value::as_str) != Some(project_title)
                || receipt.get("expectedRevision").and_then(Value::as_i64) != expected_revision
                || receipt.get("jobId").and_then(Value::as_str)
                    != inputs.get("jobId").and_then(Value::as_str)
            {
                operation_status = "failed";
                operation_error = Some("Le reçu d’export CapCut Vectorize ne correspond pas à la liaison Desktop active.".to_owned());
            }
        }

        let operation = OperationRecord {
            operation_id: format!("vectorize-agent-{run_id}"),
            project_id: project_id.clone(),
            draft_id: Some(draft_id.clone()),
            tool_id: "vectorize".to_owned(),
            status: operation_status.to_owned(),
            settings: json!({"scriptId": script_id, "profile": profile, "sourceMediaId": source_media_id}),
            inputs,
            outputs: receipt.clone().unwrap_or(Value::Null),
            error: operation_error.clone(),
            created_at_ms,
            started_at_ms,
            completed_at_ms,
            duration_ms: started_at_ms
                .zip(completed_at_ms)
                .map(|(start, end)| (end - start).max(0)),
        };
        let (operations, registered_artifacts) = Database::open()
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
            .map_err(|error| format!("Résultat Vectorize non inscrit dans SQLite : {error}"))?;
        Ok(VectorizeUiIoResult::Registration {
            project_id,
            run_id: Some(run_id.to_owned()),
            script_id: script_id.to_owned(),
            operation_status: operation_status.to_owned(),
            operation_error,
            receipt,
            operations,
            artifacts: registered_artifacts,
        })
    }
    fn load_vectorize_preview(&mut self, ctx: &egui::Context) {
        if self
            .vectorize
            .preview
            .as_ref()
            .is_some_and(|(media_id, _)| media_id == &self.vectorize.selected_media_id)
        {
            return;
        }
        let Some(image) = self
            .vectorize
            .sources_report
            .as_ref()
            .and_then(|report| report.get("images"))
            .and_then(Value::as_array)
            .and_then(|images| {
                images.iter().find(|image| {
                    image.get("mediaId").and_then(Value::as_str)
                        == Some(self.vectorize.selected_media_id.as_str())
                })
            })
        else {
            return;
        };
        if image.get("kind").and_then(Value::as_str) != Some("photo")
            || image.get("available").and_then(Value::as_bool) != Some(true)
        {
            self.vectorize.error =
                Some("Cette image CapCut n’est pas disponible pour l’aperçu.".to_owned());
            return;
        }
        let Some(path) = image.get("path").and_then(Value::as_str).map(PathBuf::from) else {
            let error = "Le rapport de ressources Vectorize ne fournit pas le chemin de l’image sélectionnée.".to_owned();
            self.vectorize.error = Some(error.clone());
            self.vectorize.io.preview_error = Some((
                self.shell.project_id.clone(),
                self.vectorize.selected_media_id.clone(),
                error,
            ));
            return;
        };
        let media_id = self.vectorize.selected_media_id.clone();
        let project_id = self.shell.project_id.clone();
        if self
            .vectorize
            .io
            .preview_pending
            .as_ref()
            .is_some_and(|(project, media, _)| project == &project_id && media == &media_id)
            || self
                .vectorize
                .io
                .preview_error
                .as_ref()
                .is_some_and(|(project, media, _)| project == &project_id && media == &media_id)
        {
            return;
        }
        let context_key = self.current_vectorize_context_key();
        let key = VectorizeIoKey {
            kind: VectorizeIoKind::Preview,
            project_id: project_id.clone(),
            item_id: Some(media_id.clone()),
        };
        let media_for_worker = media_id.clone();
        let generation =
            self.spawn_vectorize_io(ctx, key, context_key, "vectorize-preview-read", move || {
                let decoded = (|| -> Result<image::DynamicImage, String> {
                    let reader = image::ImageReader::open(&path)
                        .map_err(|error| format!("Impossible d’ouvrir l’image CapCut : {error}"))?
                        .with_guessed_format()
                        .map_err(|error| format!("Format d’image CapCut illisible : {error}"))?;
                    let (width, height) = reader.into_dimensions().map_err(|error| {
                        format!("Dimensions d’image CapCut illisibles : {error}")
                    })?;
                    if width == 0
                        || height == 0
                        || u64::from(width).saturating_mul(u64::from(height)) > 24_000_000
                    {
                        return Err(
                    "L’image dépasse la limite de 24 millions de pixels pour l’aperçu Desktop."
                        .to_owned(),
                );
                    }
                    let bytes = read_vectorize_file_bounded(
                        &path,
                        MAX_VECTORIZE_SOURCE_BYTES,
                        "L’image CapCut pour l’aperçu",
                    )?;
                    image::load_from_memory(&bytes)
                        .map_err(|error| format!("Image CapCut invalide : {error}"))
                })()?;
                Ok(VectorizeUiIoResult::Preview {
                    media_id: media_for_worker,
                    image: decoded.to_rgba8(),
                })
            });
        self.vectorize.io.preview_pending = Some((project_id, media_id, generation));
    }

    fn refresh_vectorize_progress(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.as_ref() else {
            return;
        };
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run.get("scriptId").and_then(Value::as_str) != Some("vectorize.run")
            || !run_id.starts_with("agent-run-")
            || project_id != self.shell.project_id
        {
            return;
        }
        if self
            .vectorize
            .progress
            .as_ref()
            .and_then(|value| value.get("runId"))
            .and_then(Value::as_str)
            != Some(run_id)
        {
            self.vectorize.progress = None;
        }
        if Instant::now() < self.vectorize.progress_poll_at {
            return;
        }
        self.vectorize.progress_poll_at = Instant::now() + Duration::from_millis(400);
        let run_inputs = run.get("inputs").cloned().unwrap_or_else(|| json!({}));
        if self
            .vectorize
            .io
            .progress_pending
            .as_ref()
            .is_some_and(|(project, active_run, _)| project == project_id && active_run == run_id)
        {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(400));
        let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
            self.vectorize.io.progress_error = Some((
                project_id.to_owned(),
                run_id.to_owned(),
                "Le dossier de données local Desktop n’est pas disponible pour lire la progression Vectorize.".to_owned(),
            ));
            return;
        };
        let desktop_root = local_app_data.join("TrackContent").join("Desktop");
        let project_hash = format!("{:x}", Sha256::digest(project_id.as_bytes()));
        let progress_path = desktop_root
            .join("agent-progress")
            .join("vectorize")
            .join(format!("{}-{run_id}.json", &project_hash[..24]));
        let project_id = project_id.to_owned();
        let run_id = run_id.to_owned();
        let worker_project_id = project_id.clone();
        let worker_run_id = run_id.clone();
        let context_key = self.current_vectorize_context_key();
        let key = VectorizeIoKey {
            kind: VectorizeIoKind::Progress,
            project_id: project_id.clone(),
            item_id: Some(run_id.clone()),
        };
        let generation = self.spawn_vectorize_io(
            ctx,
            key,
            context_key,
            "vectorize-progress-read",
            move || {
                let progress = read_vectorize_progress(
                    &desktop_root,
                    &progress_path,
                    &worker_project_id,
                    &worker_run_id,
                    &run_inputs,
                )?;
                Ok(VectorizeUiIoResult::Progress(progress))
            },
        );
        self.vectorize.io.progress_pending = Some((project_id, run_id, generation));
    }

    pub(super) fn vectorize_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_vectorize_ui_io(ui.ctx());
        self.vectorize.io.repaint_context = Some(ui.ctx().clone());
        self.refresh_vectorize_progress(ui.ctx());
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let context_key = self.current_vectorize_context_key();
        if self.vectorize.loaded_project_id != context_key {
            self.vectorize.loaded_project_id = context_key;
            self.vectorize.sources_report = None;
            self.vectorize.selected_media_id.clear();
            self.vectorize.preview = None;
            self.vectorize.error = None;
            self.vectorize.notice = None;
            self.vectorize.preflight = None;
            self.vectorize.job_id.clear();
            self.vectorize.result = None;
            self.vectorize.progress = None;
        }
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        ui.heading("Vectoriser une illustration");
        ui.label("Choisis une image déjà présente dans le brouillon CapCut lié. L’inspection ne modifie pas le brouillon.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Projet lié").strong());
                ui.label(format!(
                    "projectId : {} · draftId : {}",
                    if self.shell.project_id.is_empty() {
                        "aucun"
                    } else {
                        &self.shell.project_id
                    },
                    if self.shell.draft_id.is_empty() {
                        "aucune liaison"
                    } else {
                        &self.shell.draft_id
                    }
                ));
                if ui.button("Changer de projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            });
            if let Some(project) = &active {
                ui.small(format!(
                    "Titre Studio : {} · titre CapCut : {}",
                    project.title,
                    project.capcut_title.as_deref().unwrap_or("non lié")
                ));
            }
            if !link_ready {
                ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié au brouillon CapCut exact et dont les titres Studio/CapCut correspondent.");
            }
        });

        let report = self.vectorize.sources_report.clone();
        let photos = report
            .as_ref()
            .and_then(|report| report.get("images"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|image| image.get("kind").and_then(Value::as_str) == Some("photo"))
            .cloned()
            .collect::<Vec<_>>();
        let selected_photo = photos.iter().find(|image| {
            image.get("mediaId").and_then(Value::as_str)
                == Some(self.vectorize.selected_media_id.as_str())
        });
        let selected_photo_available = selected_photo
            .is_some_and(|image| image.get("available").and_then(Value::as_bool) == Some(true));
        ui.add_space(8.0);

        self.render_vectorize_resources(ui, link_ready, report.as_ref(), &photos);
        ui.add_space(8.0);
        self.render_vectorize_canvas(ui, selected_photo, 0.0);
        ui.add_space(8.0);
        if ui.available_width() >= 760.0 {
            ui.columns(2, |columns| {
                self.render_vectorize_inspector(&mut columns[0], selected_photo_available, 0.0);
                self.render_module_action_shortcuts(&mut columns[1], "vectorize");
            });
        } else {
            self.render_vectorize_inspector(ui, selected_photo_available, 0.0);
            ui.add_space(8.0);
            self.render_module_action_shortcuts(ui, "vectorize");
        }

        self.render_vectorize_feedback(ui);
        self.render_vectorize_preflight(ui);
        self.render_vectorize_result(ui);
        self.render_vectorize_artifacts(ui);
        self.artifact_video_preview_screen(ui);
    }

    fn render_vectorize_resources(
        &mut self,
        ui: &mut egui::Ui,
        link_ready: bool,
        report: Option<&Value>,
        photos: &[Value],
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("RESSOURCES · CAPCUT").small().strong());
                    ui.heading("Images du brouillon");
                });
                if ui
                    .add_enabled(
                        link_ready && !self.vectorize.loading,
                        egui::Button::new(if self.vectorize.loading {
                            "Lecture du brouillon…"
                        } else {
                            "Actualiser les images CapCut"
                        }),
                    )
                    .clicked()
                {
                    self.request_vectorize_sources();
                }
            });
            if let Some(report) = report {
                ui.small(format!(
                    "Lecture confirmée : {} · empreinte {}",
                    report
                        .get("checkedAt")
                        .and_then(Value::as_str)
                        .unwrap_or("—"),
                    report
                        .get("fingerprint")
                        .and_then(Value::as_str)
                        .unwrap_or("—")
                ));
                if photos.is_empty() {
                    ui.label("Aucune image n’a été trouvée dans les ressources du brouillon lié.");
                } else {
                    egui::ScrollArea::horizontal()
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for image in photos {
                                    let media_id = image
                                        .get("mediaId")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default();
                                    let file_name = image
                                        .get("fileName")
                                        .and_then(Value::as_str)
                                        .unwrap_or("Image sans nom");
                                    let available = image.get("available").and_then(Value::as_bool)
                                        == Some(true);
                                    let dimensions = match (
                                        image.get("width").and_then(Value::as_u64),
                                        image.get("height").and_then(Value::as_u64),
                                    ) {
                                        (Some(width), Some(height)) if width > 0 && height > 0 => {
                                            format!("{width}×{height}")
                                        }
                                        _ => "dimensions inconnues".to_owned(),
                                    };
                                    ui.vertical(|ui| {
                                        let response = ui.selectable_label(
                                            self.vectorize.selected_media_id == media_id,
                                            egui::RichText::new(file_name).strong(),
                                        );
                                        if response.clicked()
                                            && self.vectorize.selected_media_id != media_id
                                        {
                                            self.vectorize.selected_media_id = media_id.to_owned();
                                            self.vectorize.preview = None;
                                            self.vectorize.error = None;
                                            self.invalidate_vectorize_preflight();
                                        }
                                        ui.small(format!(
                                            "{dimensions} · {}",
                                            if available {
                                                "disponible"
                                            } else {
                                                "introuvable"
                                            }
                                        ));
                                        ui.horizontal(|ui| {
                                            if ui.small_button("Copier le nom").clicked() {
                                                ui.ctx().copy_text(file_name.to_owned());
                                            }
                                            if ui.small_button("Copier l’identifiant").clicked() {
                                                ui.ctx().copy_text(media_id.to_owned());
                                            }
                                        });
                                    });
                                    ui.separator();
                                }
                            });
                        });
                }
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    ui.label("Aucune lecture effectuée. Les photos disponibles apparaîtront ici après l’actualisation du brouillon lié.");
                    if !link_ready {
                        ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié avant de lire les ressources CapCut.");
                    }
                });
            }
        });
    }

    fn render_vectorize_canvas(
        &mut self,
        ui: &mut egui::Ui,
        selected: Option<&Value>,
        min_height: f32,
    ) {
        let context = ui.ctx().clone();
        if selected.is_some() {
            self.load_vectorize_preview(&context);
        }
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("ZONE DE TRAVAIL · APERÇU")
                            .small()
                            .strong(),
                    );
                    ui.heading(
                        selected
                            .and_then(|image| image.get("fileName").and_then(Value::as_str))
                            .unwrap_or("Aperçu de l’illustration"),
                    );
                });
                if let Some(selected) = selected {
                    ui.small(format!(
                        "{} × {} px",
                        selected
                            .get("width")
                            .and_then(Value::as_u64)
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "?".to_owned()),
                        selected
                            .get("height")
                            .and_then(Value::as_u64)
                            .map(|value| value.to_string())
                            .unwrap_or_else(|| "?".to_owned())
                    ));
                }
            });
            egui::Frame::canvas(ui.style())
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_height(if min_height > 0.0 { min_height } else { 200.0 });
                    if let Some(selected) = selected {
                        ui.vertical_centered(|ui| {
                            if let Some((_, texture)) = &self.vectorize.preview {
                                ui.add(
                                    egui::Image::new((texture.id(), texture.size_vec2()))
                                        .max_width(ui.available_width())
                                        .max_height(210.0),
                                );
                            } else if selected.get("available").and_then(Value::as_bool)
                                != Some(true)
                            {
                                ui.label("Le fichier source est introuvable sur le disque.");
                            } else {
                                ui.label("L’aperçu de l’image n’est pas disponible.");
                                let media_id = selected
                                    .get("mediaId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default();
                                if self.vectorize.io.preview_error.as_ref().is_some_and(|(project_id, failed_media_id, _)| {
                                    project_id == &self.shell.project_id && failed_media_id == media_id
                                }) && ui.button("Réessayer l’aperçu").clicked()
                                {
                                    self.vectorize.io.preview_error = None;
                                    self.vectorize.error = None;
                                    self.load_vectorize_preview(&context);
                                }
                            }
                        });
                    } else {
                        ui.add_space(52.0);
                        ui.vertical_centered(|ui| {
                            ui.heading("Aucune image sélectionnée");
                            ui.label("Actualise les ressources, puis sélectionne une photo disponible pour l’afficher ici.");
                        });
                    }
                });
            ui.separator();
            ui.label("L’inspection ne modifie pas le brouillon CapCut.");
        });
    }

    fn render_vectorize_inspector(
        &mut self,
        ui: &mut egui::Ui,
        selected_photo_available: bool,
        min_height: f32,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.set_min_height(min_height);
            ui.label(egui::RichText::new("PARAMÈTRES").small().strong());
            ui.heading("Réglages du traitement");
            let mut settings_changed = false;
            ui.label("Profil");
            egui::ComboBox::from_id_salt("native-vectorize-profile")
                .selected_text(match self.vectorize.profile.as_str() {
                    "personnage-plat" => "Personnage plat",
                    "logo" => "Logo",
                    "noir-et-blanc" => "Noir et blanc",
                    _ => "Illustration couleur",
                })
                .show_ui(ui, |ui| {
                    for (id, label) in [
                        ("illustration-couleur", "Illustration couleur"),
                        ("personnage-plat", "Personnage plat"),
                        ("logo", "Logo"),
                        ("noir-et-blanc", "Noir et blanc"),
                    ] {
                        settings_changed |= ui
                            .selectable_value(&mut self.vectorize.profile, id.to_owned(), label)
                            .changed();
                    }
                });
            ui.label("Prompt associé (facultatif)");
            settings_changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut self.vectorize.prompt)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY)
                        .hint_text("Décris l’illustration, son usage et l’étape de production…"),
                )
                .changed();
            if self.vectorize.prompt.encode_utf16().count() > 600 {
                let mut used = 0;
                self.vectorize.prompt.retain(|character| {
                    let character_units = character.len_utf16();
                    if used + character_units > 600 {
                        return false;
                    }
                    used += character_units;
                    true
                });
                settings_changed = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.small(format!(
                    "{} / 600 unités",
                    self.vectorize.prompt.encode_utf16().count()
                ));
                if ui.button("Copier le prompt").clicked() {
                    ui.ctx().copy_text(self.vectorize.prompt.clone());
                }
            });
            if settings_changed {
                self.invalidate_vectorize_preflight();
            }
            if !selected_photo_available {
                ui.colored_label(crate::ui_theme::warning(ui), "Sélectionne une photo disponible du brouillon pour lancer le précontrôle Vectorize.");
            }
        });
    }

    fn render_vectorize_feedback(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = &self.vectorize.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.vectorize.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some((project_id, run_id, error)) =
            self.vectorize
                .io
                .progress_error
                .as_ref()
                .filter(|(project_id, run_id, _)| {
                    project_id == &self.shell.project_id
                        && self.scripts.run.as_ref().is_some_and(|run| {
                            run.get("runId").and_then(Value::as_str) == Some(run_id.as_str())
                        })
                })
        {
            let _ = (project_id, run_id);
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if self
            .vectorize
            .io
            .retry_sources
            .as_ref()
            .is_some_and(|(project_id, _, _)| project_id == &self.shell.project_id)
            && ui
                .button("Réessayer l’inscription de l’inspection")
                .clicked()
        {
            self.retry_vectorize_sources_registration();
        }
        let registration_errors = self
            .vectorize
            .io
            .registration_errors
            .iter()
            .filter(|((project_id, _), _)| project_id == &self.shell.project_id)
            .map(|((project_id, run_id), error)| {
                (project_id.clone(), run_id.clone(), error.clone())
            })
            .collect::<Vec<_>>();
        for (project_id, run_id, error) in registration_errors {
            ui.colored_label(
                crate::ui_theme::error(ui),
                format!("Résultat Vectorize {run_id} : {error}"),
            );
            if self
                .vectorize
                .io
                .retry_registration
                .contains_key(&(project_id.clone(), run_id.clone()))
                && ui
                    .button(format!("Réessayer l’inscription · {run_id}"))
                    .clicked()
            {
                self.retry_vectorize_run_registration(&project_id, &run_id);
            }
        }
        if let Some(progress) = self.vectorize.progress.as_ref() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Progression du rendu");
                let fraction = progress
                    .get("progress")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0) as f32;
                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                ui.label(
                    progress
                        .get("phase")
                        .and_then(Value::as_str)
                        .unwrap_or("Traitement Vectorize…"),
                );
                let status = progress
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("running");
                ui.small(format!(
                    "État : {status} · job {}",
                    progress
                        .get("jobId")
                        .and_then(Value::as_str)
                        .unwrap_or("en préparation")
                ));
                if let Some(error) = progress
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|error| !error.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
    }

    fn render_vectorize_preflight(&self, ui: &mut egui::Ui) {
        if let Some(preflight) = &self.vectorize.preflight {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Précontrôle local");
                ui.label(
                    if preflight.get("ready").and_then(Value::as_bool) == Some(true) {
                        "Prêt pour un rendu après confirmation Desktop."
                    } else {
                        "Des blocages doivent être résolus avant tout rendu."
                    },
                );
                if let Some(dependencies) = preflight.get("dependencies") {
                    ui.small(format!("Dépendances : {dependencies}"));
                }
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
                    ui.small(warning);
                }
            });
        }
    }

    fn render_vectorize_result(&mut self, ui: &mut egui::Ui) {
        if let Some(result) = self.vectorize.result.clone() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Dernier rendu Vectorize");
                ui.label(format!(
                    "Job {} · profil {} · {} couleur(s)",
                    result.get("jobId").and_then(Value::as_str).unwrap_or("—"),
                    result.get("profile").and_then(Value::as_str).unwrap_or("—"),
                    result
                        .pointer("/colors/distinctColors")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned())
                ));
                ui.label(format!(
                    "SVG optimisé : {} chemin(s) · MP4 {}×{} · {} s",
                    result
                        .pointer("/optimized/paths")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/width")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/height")
                        .and_then(Value::as_u64)
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "—".to_owned()),
                    result
                        .pointer("/mp4/durationSeconds")
                        .and_then(Value::as_f64)
                        .map(|value| format!("{value:.2}"))
                        .unwrap_or_else(|| "—".to_owned())
                ));
                if let Some(prompt) = result
                    .get("prompt")
                    .and_then(Value::as_str)
                    .filter(|prompt| !prompt.is_empty())
                {
                    ui.label("Prompt du rendu");
                    ui.label(prompt);
                    if ui.button("Copier le prompt du rendu").clicked() {
                        ui.ctx().copy_text(prompt.to_owned());
                    }
                }
                if ui.button("Opérations et résultats >").clicked() {
                    self.shell.screen = Screen::History;
                    self.shell.operations_search = "vectorize".to_owned();
                    self.refresh_operations();
                }
            });
        }
    }

    fn render_vectorize_artifacts(&mut self, ui: &mut egui::Ui) {
        let vectorize_artifacts = self
            .shell
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.project_id == self.shell.project_id && artifact.tool_id == "vectorize"
            })
            .cloned()
            .collect::<Vec<_>>();
        let vectorize_has_svg_preview = vectorize_artifacts.iter().any(|artifact| {
            artifact.name == "optimized.svg" && artifact.mime_type == "image/svg+xml"
        });
        if !vectorize_artifacts.is_empty() {
            ui.add_space(8.0);
            ui.heading("Fichiers du projet");
            for artifact in &vectorize_artifacts {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    self.module_artifact_actions(ui, artifact);
                    ui.horizontal_wrapped(|ui| {
                        if artifact.name == "optimized.svg"
                            && artifact.mime_type == "image/svg+xml"
                            && ui
                                .add_enabled(
                                    !self.artifacts.jobs.busy(),
                                    egui::Button::new("Aperçu SVG"),
                                )
                                .clicked()
                        {
                            self.artifacts.image_preview = None;
                            self.artifacts.image_project.clear();
                            self.artifacts.image_preview_artifact_id.clear();
                            self.artifacts.image_preview_tool_id.clear();
                            self.start_artifact_job(artifact, ArtifactAction::Image);
                        }
                        if ui.small_button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(artifact.storage_ref.clone());
                        }
                        if ui.small_button("Afficher le fichier").clicked() {
                            self.reveal_vectorize_artifact(artifact, ui.ctx());
                        }
                    });
                });
            }
        }
        if vectorize_has_svg_preview
            && self.artifacts.image_project == self.shell.project_id
            && vectorize_artifacts.iter().any(|artifact| {
                artifact.name == "optimized.svg"
                    && vectorize_preview_matches_artifact(
                        &self.artifacts.image_preview_tool_id,
                        &self.artifacts.image_preview_artifact_id,
                        &artifact.artifact_id,
                    )
            })
            && let Some((_, texture)) = self
                .artifacts
                .image_preview
                .as_ref()
                .filter(|(name, _)| name == "optimized.svg")
        {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu SVG optimisé");
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .max_width(600.0)
                        .max_height(520.0),
                );
            });
        }
    }
}

impl TrackContentApp {
    pub(super) fn sync_vectorize_script_inputs(&mut self) {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id);
        let title = project
            .map(|project| project.title.clone())
            .unwrap_or_default();
        let draft_id = project
            .and_then(|project| project.draft_id.clone())
            .unwrap_or_default();
        let revision = project
            .map(|project| project.current_revision.max(0).to_string())
            .unwrap_or_default();
        let mut values = vec![
            ("projectId", self.shell.project_id.clone()),
            ("draftId", draft_id),
            ("projectTitle", title),
            ("expectedRevision", revision),
        ];
        if matches!(
            self.shell.module_action_id.as_str(),
            "vectorize.preflight" | "vectorize.run"
        ) {
            values.extend([
                ("sourceMediaId", self.vectorize.selected_media_id.clone()),
                ("profile", self.vectorize.profile.clone()),
                ("prompt", self.vectorize.prompt.trim().to_owned()),
            ]);
        }
        if self.shell.module_action_id == "vectorize.export" {
            values.push(("jobId", self.vectorize.job_id.clone()));
        }
        let relevant_ids: BTreeSet<&str> = values.iter().map(|(id, _)| *id).collect();
        let changed = self.scripts.inputs.iter().any(|(id, old)| {
            !relevant_ids.contains(id.as_str())
                || values
                    .iter()
                    .find(|(value_id, _)| *value_id == id)
                    .is_some_and(|(_, value)| value != old)
        }) || values
            .iter()
            .any(|(id, _)| !self.scripts.inputs.contains_key(*id));
        self.scripts
            .inputs
            .retain(|id, _| relevant_ids.contains(id.as_str()));
        for (id, value) in values {
            self.scripts.inputs.insert(id.to_owned(), value);
        }
        if changed {
            self.scripts.plan = None;
        }
    }

    pub(super) fn invalidate_vectorize_preflight(&mut self) {
        self.vectorize.preflight = None;
        self.scripts.plan = None;
    }

    pub(super) fn vectorize_link_ready(&self) -> bool {
        self.project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .is_some_and(|project| {
                !self.shell.project_id.is_empty()
                    && !self.shell.draft_id.is_empty()
                    && project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                    && project.capcut_title.as_deref() == Some(project.title.as_str())
            })
    }

    pub(super) fn vectorize_selected_photo_available(&self) -> bool {
        let Some(report) = self.vectorize.sources_report.as_ref() else {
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
        if report.get("projectId").and_then(Value::as_str) != Some(self.shell.project_id.as_str())
            || report.get("draftId").and_then(Value::as_str) != Some(self.shell.draft_id.as_str())
            || report.get("name").and_then(Value::as_str) != Some(project.title.as_str())
        {
            return false;
        }
        report
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|image| {
                image.get("mediaId").and_then(Value::as_str)
                    == Some(self.vectorize.selected_media_id.as_str())
                    && image.get("kind").and_then(Value::as_str) == Some("photo")
                    && image.get("available").and_then(Value::as_bool) == Some(true)
            })
    }

    pub(super) fn vectorize_preflight_matches_current(&self) -> bool {
        let Some(preflight) = self.vectorize.preflight.as_ref() else {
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
        let expected_revision = project.current_revision;
        let expected_prompt_hash = format!(
            "{:x}",
            Sha256::digest(self.vectorize.prompt.trim().as_bytes())
        );
        preflight.get("ready").and_then(Value::as_bool) == Some(true)
            && preflight.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && preflight.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && preflight.get("draftId").and_then(Value::as_str)
                == Some(self.shell.draft_id.as_str())
            && preflight.get("expectedRevision").and_then(Value::as_i64) == Some(expected_revision)
            && preflight.get("sourceMediaId").and_then(Value::as_str)
                == Some(self.vectorize.selected_media_id.as_str())
            && preflight.get("profile").and_then(Value::as_str)
                == Some(self.vectorize.profile.as_str())
            && preflight.get("promptSha256").and_then(Value::as_str)
                == Some(expected_prompt_hash.as_str())
            && self.vectorize_link_ready()
            && self.vectorize_selected_photo_available()
    }

    pub(super) fn vectorize_result_matches_current(&self) -> bool {
        let Some(result) = self.vectorize.result.as_ref() else {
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
        result.get("format").and_then(Value::as_str) == Some("track-content-vectorize-result-v1")
            && result.get("projectId").and_then(Value::as_str)
                == Some(self.shell.project_id.as_str())
            && result.get("projectTitle").and_then(Value::as_str) == Some(project.title.as_str())
            && result.get("draftId").and_then(Value::as_str) == Some(self.shell.draft_id.as_str())
            && result.get("expectedRevision").and_then(Value::as_i64)
                == Some(project.current_revision)
            && result.get("jobId").and_then(Value::as_str) == Some(self.vectorize.job_id.as_str())
            && self.vectorize_link_ready()
    }
}
