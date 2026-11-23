//! Vectorize source selection, run handling, and previews.

use super::{
    ArtifactRecord, BTreeSet, Database, Digest, Duration, Instant, OperationRecord, PathBuf, Read,
    Sha256, SystemTime, TrackContentApp, UNIX_EPOCH, Value, egui, json,
    local_desktop_artifact_path, parse_run_timestamp_ms,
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

pub(super) fn vectorize_paths_match(left: &str, right: &str) -> bool {
    let (Ok(left), Ok(right)) = (
        std::path::Path::new(left).canonicalize(),
        std::path::Path::new(right).canonicalize(),
    ) else {
        return false;
    };
    left.to_string_lossy()
        .replace('/', "\\")
        .eq_ignore_ascii_case(&right.to_string_lossy().replace('/', "\\"))
}

fn vectorize_studio_action_matches(
    action: &super::app_state::VectorizeStudioAction,
    active_project_id: &str,
    composition_project_id: &str,
    composition_id: &str,
    assets: &[crate::editing_studio::CompositionAsset],
) -> bool {
    action.project_id == active_project_id
        && composition_project_id == active_project_id
        && composition_id == action.composition_id
        && assets.iter().any(|asset| {
            asset.asset_id == action.asset_id
                && asset.kind == crate::editing_studio::CompositionAssetKind::Image
                && asset.path == action.source_path
                && asset.sha256.eq_ignore_ascii_case(&action.sha256)
        })
}

#[cfg(test)]
mod studio_action_tests {
    use super::vectorize_studio_action_matches;
    use crate::app::app_state::VectorizeStudioAction;
    use crate::editing_studio::{CompositionAsset, CompositionAssetKind};

    fn image_asset() -> CompositionAsset {
        CompositionAsset {
            asset_id: "image-1".to_owned(),
            kind: CompositionAssetKind::Image,
            name: "illustration.png".to_owned(),
            path: "C:/project/image-1.png".to_owned(),
            sha256: "aabbcc".to_owned(),
            duration_us: 0,
            width: 320,
            height: 240,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }
    }

    fn action() -> VectorizeStudioAction {
        VectorizeStudioAction {
            project_id: "project-1".to_owned(),
            composition_id: "composition-1".to_owned(),
            asset_id: "image-1".to_owned(),
            source_path: "C:/project/image-1.png".to_owned(),
            sha256: "AABBCC".to_owned(),
        }
    }

    #[test]
    fn accepts_only_the_clicked_project_composition_and_image_revision() {
        let assets = [image_asset()];
        assert!(vectorize_studio_action_matches(
            &action(),
            "project-1",
            "project-1",
            "composition-1",
            &assets,
        ));

        assert!(!vectorize_studio_action_matches(
            &action(),
            "project-1",
            "project-1",
            "composition-2",
            &assets,
        ));
        assert!(!vectorize_studio_action_matches(
            &action(),
            "project-2",
            "project-1",
            "composition-1",
            &assets,
        ));
        assert!(!vectorize_studio_action_matches(
            &action(),
            "project-1",
            "project-2",
            "composition-1",
            &assets,
        ));

        let mut changed_asset = image_asset();
        changed_asset.sha256 = "ddeeff".to_owned();
        assert!(!vectorize_studio_action_matches(
            &action(),
            "project-1",
            "project-1",
            "composition-1",
            &[changed_asset],
        ));
    }
}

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
    progress_pending: Option<(String, String, u64)>,
    progress_error: Option<(String, String, String)>,
    repaint_context: Option<egui::Context>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VectorizeIoKind {
    RegisterSources,
    RegisterRun,
    Progress,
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
    Progress(Option<Value>),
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

    pub(super) fn poll_vectorize_ui_io(&mut self, ctx: &egui::Context) {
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
                    VectorizeIoKind::Progress if project_matches && context_matches => {
                        self.vectorize.io.progress_pending = None;
                        self.vectorize.io.progress_error = Some((
                            task.key.project_id,
                            task.key.item_id.unwrap_or_default(),
                            error,
                        ));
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
                        self.shell.artifacts = artifacts.clone();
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
                                    if receipt.get("ready").and_then(Value::as_bool) == Some(true)
                                        && self.vectorize.pending_studio_target.as_ref().is_some_and(
                                            |target| target.project_id == self.shell.project_id,
                                        )
                                        && self.vectorize_preflight_matches_current()
                                    {
                                        self.shell.module_action_id = "vectorize.run".to_owned();
                                        self.scripts.selected_id = "vectorize.run".to_owned();
                                        self.scripts.run = None;
                                        self.scripts.plan = None;
                                        self.scripts.plan_pending = false;
                                        self.scripts.plan_project_id.clear();
                                        self.scripts.stage = 0;
                                        self.clear_pending_script_approval();
                                        self.sync_vectorize_script_inputs();
                                        self.shell.notice = Some(
                                            "Précontrôle Vectorize prêt. Le rendu est sélectionné dans Sortie et attend le plan puis la confirmation Desktop."
                                                .to_owned(),
                                        );
                                    }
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
                                    self.vectorize.notice = Some("SVG, MP4 et images de référence vérifiés puis inscrits dans Opérations et résultats.".to_owned());
                                    let svg_offer = self
                                        .vectorize
                                        .pending_studio_target
                                        .as_ref()
                                        .filter(|target| target.project_id == project_id)
                                        .and_then(|target| {
                                            artifacts.iter().find(|artifact| {
                                                artifact.project_id == project_id
                                                    && artifact.tool_id == "vectorize"
                                                    && artifact.name == "optimized.svg"
                                                    && artifact.mime_type == "image/svg+xml"
                                                    && !artifact.sha256.is_empty()
                                                    && !artifact.storage_ref.is_empty()
                                            })
                                            .map(|artifact| {
                                                super::app_state::VectorizeSvgOffer {
                                                    project_id: target.project_id.clone(),
                                                    composition_id: target.composition_id.clone(),
                                                    path: artifact.storage_ref.clone(),
                                                    sha256: artifact.sha256.clone(),
                                                }
                                            })
                                        });
                                    if let Some(offer) = svg_offer {
                                        self.workspaces
                                            .editing_studio_ui
                                            .vectorize_svg_offer = Some(offer);
                                        self.vectorize.pending_studio_target = None;
                                        self.workspaces.editing_studio.notice = Some(
                                            "SVG optimisé vérifié et prêt à être ajouté aux médias du montage."
                                                .to_owned(),
                                        );
                                        self.shell.notice = Some(
                                            "SVG Vectorize vérifié. Ajoute-le au bac Médias du montage actif pour le glisser sur la timeline."
                                                .to_owned(),
                                        );
                                    }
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
                        if let Some(error) = self.vectorize.error.as_ref() {
                            self.shell.error = Some(error.clone());
                        }
                    } else if let Some(run_id) = run_id {
                        let retry_key = (project_id, run_id);
                        self.vectorize.io.registration_errors.insert(
                            retry_key,
                            "Résultat enregistré, mais le contexte Vectorize a changé avant le rechargement de l’écran; réessayez l’inscription depuis le projet d’origine.".to_owned(),
                        );
                    }
                }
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
            }
        }
        self.refresh_vectorize_progress(ctx);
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
    pub(super) fn request_vectorize_from_studio(
        &mut self,
        action: super::app_state::VectorizeStudioAction,
    ) -> bool {
        if self.opentoonz_script_action_busy() {
            self.workspaces.editing_studio.notice = Some(
                "Une action Scripts agents est en attente ou en cours; termine-la avant de lancer Vectorize."
                    .to_owned(),
            );
            return false;
        }
        let composition = &self.workspaces.editing_studio.composition;
        let Some(active) = composition.active.as_ref() else {
            self.workspaces.editing_studio.notice =
                Some("Ouvre un montage actif avant de vectoriser une image.".to_owned());
            return false;
        };
        if composition.project_id != self.shell.project_id {
            self.workspaces.editing_studio.notice =
                Some("Le montage actif ne correspond plus au projet sélectionné.".to_owned());
            return false;
        }
        if !vectorize_studio_action_matches(
            &action,
            &self.shell.project_id,
            &composition.project_id,
            &active.composition_id,
            &active.assets,
        ) {
            self.workspaces.editing_studio.notice = Some(
                "Le projet, le montage ou l’image a changé depuis le clic. Relance Vectorize depuis l’image du Studio."
                    .to_owned(),
            );
            return false;
        }
        let source_path = match PathBuf::from(action.source_path.as_str()).canonicalize() {
            Ok(path) => path,
            Err(error) => {
                self.workspaces.editing_studio.notice = Some(format!(
                    "L’image sélectionnée n’est plus accessible : {error}"
                ));
                return false;
            }
        };
        let extension = source_path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            self.workspaces.editing_studio.notice =
                Some("Vectorize accepte les images PNG, JPG et WebP du brouillon lié.".to_owned());
            return false;
        }
        self.vectorize.pending_studio_target = Some(
            super::app_state::VectorizeStudioTarget {
                project_id: self.shell.project_id.clone(),
                composition_id: action.composition_id,
                source_path: source_path.to_string_lossy().into_owned(),
            },
        );
        self.vectorize.sources_report = None;
        self.vectorize.selected_media_id.clear();
        self.vectorize.preflight = None;
        self.vectorize.error = None;
        self.vectorize.notice = None;
        self.scripts.plan = None;
        self.scripts.plan_pending = false;
        self.scripts.plan_project_id.clear();
        self.clear_pending_script_approval();
        self.shell.error = None;
        self.shell.module_action_id = "vectorize.preflight".to_owned();
        self.scripts.selected_id = "vectorize.preflight".to_owned();
        self.scripts.search.clear();
        self.scripts.family_filter = "Tout".to_owned();
        self.scripts.run = None;
        self.scripts.stage = 0;
        self.sync_vectorize_script_inputs();
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
        }
        self.request_vectorize_sources();
        if !self.vectorize.loading {
            self.workspaces.editing_studio.notice = self.vectorize.error.clone();
            self.vectorize.pending_studio_target = None;
            return false;
        }
        self.workspaces.editing_studio.notice =
            Some("Lecture des sources du brouillon CapCut avant le précontrôle Vectorize…".to_owned());
        self.open_studio_script_output();
        true
    }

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

    pub(super) fn render_vectorize_status(&mut self, ui: &mut egui::Ui) {
        let has_status = self.vectorize.loading
            || self.vectorize.error.is_some()
            || self.vectorize.notice.is_some()
            || self.vectorize.progress.is_some()
            || self.vectorize.io.progress_error.is_some()
            || self.vectorize.io.retry_sources.is_some()
            || !self.vectorize.io.registration_errors.is_empty();
        if !has_status {
            return;
        }
        ui.separator();
        ui.label(egui::RichText::new("ÉTAT VECTORIZE · STUDIO").small().strong());
        if self.vectorize.loading {
            ui.small("Lecture du brouillon CapCut lié…");
        }
        if let Some(error) = &self.vectorize.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.vectorize.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(target) = &self.vectorize.pending_studio_target {
            let source_name = std::path::Path::new(&target.source_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("image sélectionnée");
            ui.small(format!("Source du montage : {source_name}"));
        }
        if let Some(progress) = self.vectorize.progress.as_ref() {
            let fraction = progress
                .get("progress")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32;
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
            ui.small(format!(
                "{} · {}",
                progress
                    .get("phase")
                    .and_then(Value::as_str)
                    .unwrap_or("Traitement Vectorize…"),
                progress
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("running")
            ));
        }
        if let Some((_, run_id, error)) = self
            .vectorize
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
            ui.colored_label(
                crate::ui_theme::error(ui),
                format!("Progression {run_id} : {error}"),
            );
        }
        if self
            .vectorize
            .io
            .retry_sources
            .as_ref()
            .is_some_and(|(project_id, _, _)| project_id == &self.shell.project_id)
            && ui.small_button("Réessayer l’inscription des sources").clicked()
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
                format!("Résultat {run_id} : {error}"),
            );
            if self
                .vectorize
                .io
                .retry_registration
                .contains_key(&(project_id.clone(), run_id.clone()))
                && ui
                    .small_button(format!("Réessayer l’inscription · {run_id}"))
                    .clicked()
            {
                self.retry_vectorize_run_registration(&project_id, &run_id);
            }
        }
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

}
