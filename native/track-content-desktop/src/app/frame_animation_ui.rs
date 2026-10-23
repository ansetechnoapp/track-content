//! Frame animation inputs, templates, previews, and result handling.

use super::{
    ArtifactAction, ArtifactRecord, Database, Digest, OperationRecord, PathBuf, Screen,
    TrackContentApp, Value, egui, frame_animation_artifact_record, json,
    local_desktop_artifact_path, parse_hex_color, parse_run_timestamp_ms,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, OpenOptions},
    io::{Read, Write},
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
};

// Templates have a fixed, small schema; 1 MiB leaves ample room for malformed-input diagnostics.
const FRAME_ANIMATION_MAX_TEMPLATE_JSON_BYTES: u64 = 1024 * 1024;
const FRAME_ANIMATION_MAX_RECEIPT_SUMMARY_BYTES: usize = 64 * 1024;
// Align receipt/report JSON with the Desktop worker's existing 10 MiB data-file ceiling.
const FRAME_ANIMATION_MAX_RECEIPT_JSON_BYTES: u64 = 10 * 1024 * 1024;
const FRAME_ANIMATION_MAX_REPORT_ARTIFACT_BYTES: u64 = 10 * 1024 * 1024;
// Match the artifact preview cap, voice-review audio cap, and process output ceiling respectively.
const FRAME_ANIMATION_MAX_IMAGE_ARTIFACT_BYTES: u64 = 20 * 1024 * 1024;
const FRAME_ANIMATION_MAX_AUDIO_ARTIFACT_BYTES: u64 = 48 * 1024 * 1024;
const FRAME_ANIMATION_MAX_VIDEO_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
// 150 captures at the image cap plus a video and audio artifact fit below this streamed-run ceiling.
const FRAME_ANIMATION_MAX_RUN_ARTIFACT_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const FRAME_ANIMATION_MAX_ARTIFACT_COUNT: usize = 256;

fn read_frame_animation_json_bytes(
    path: &PathBuf,
    max_bytes: u64,
    expected_size: Option<u64>,
    label: &str,
) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire les métadonnées de {label} {} : {error}",
            path.display()
        )
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "{label} {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    if expected_size.is_some_and(|expected| metadata.len() != expected) {
        return Err(format!(
            "La taille de {label} {} ne correspond pas à la taille annoncée.",
            path.display()
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len().min(max_bytes) as usize);
    fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir {label} {} : {error}", path.display()))?
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Impossible de lire {label} {} : {error}", path.display()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "{label} {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    if expected_size.is_some_and(|expected| bytes.len() as u64 != expected) {
        return Err(format!(
            "La taille de {label} {} a changé pendant sa lecture.",
            path.display()
        ));
    }
    Ok(bytes)
}

fn frame_animation_artifact_byte_limit(kind: &str) -> u64 {
    match kind {
        "image" => FRAME_ANIMATION_MAX_IMAGE_ARTIFACT_BYTES,
        "audio" => FRAME_ANIMATION_MAX_AUDIO_ARTIFACT_BYTES,
        "video" => FRAME_ANIMATION_MAX_VIDEO_ARTIFACT_BYTES,
        _ => FRAME_ANIMATION_MAX_REPORT_ARTIFACT_BYTES,
    }
}

fn hash_frame_animation_artifact(
    path: &PathBuf,
    expected_size: u64,
    expected_sha256: &str,
    max_bytes: u64,
) -> Result<String, String> {
    if expected_size == 0 {
        return Err(format!("L’artefact {} est vide.", path.display()));
    }
    if expected_size > max_bytes {
        return Err(format!(
            "L’artefact {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire les métadonnées de {} : {error}",
            path.display()
        )
    })?;
    if metadata.len() > max_bytes {
        return Err(format!(
            "L’artefact {} dépasse la limite de {max_bytes} octets.",
            path.display()
        ));
    }
    if metadata.len() != expected_size {
        return Err(format!(
            "La taille de l’artefact {} ne correspond pas à la taille annoncée.",
            path.display()
        ));
    }
    let mut file = fs::File::open(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir l’artefact {} : {error}",
            path.display()
        )
    })?;
    let mut digest = sha2::Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total_bytes = 0u64;
    loop {
        let count = file.read(&mut buffer).map_err(|error| {
            format!(
                "Impossible de vérifier l’artefact {} : {error}",
                path.display()
            )
        })?;
        if count == 0 {
            break;
        }
        total_bytes = total_bytes
            .checked_add(count as u64)
            .ok_or_else(|| format!("Taille d’artefact invalide : {}.", path.display()))?;
        if total_bytes > max_bytes {
            return Err(format!(
                "L’artefact {} dépasse la limite de {max_bytes} octets.",
                path.display()
            ));
        }
        digest.update(&buffer[..count]);
    }
    if total_bytes != expected_size {
        return Err(format!(
            "La taille de l’artefact {} a changé pendant sa vérification.",
            path.display()
        ));
    }
    let actual_sha256 = format!("{:x}", digest.finalize());
    if actual_sha256 != expected_sha256 {
        return Err(format!(
            "L’empreinte de l’artefact {} est invalide.",
            path.display()
        ));
    }
    Ok(actual_sha256)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameAnimationIoKind {
    LoadProject,
    SaveTemplates,
    ImportTemplate,
    ExportTemplate,
    ExportArtifact,
    RegisterRun,
}

#[derive(Clone)]
struct FrameAnimationIoContext {
    id: u64,
    kind: FrameAnimationIoKind,
    project_id: String,
    active_project_id: String,
    project_generation: u64,
    input_signature: String,
    draft_id: String,
}

#[derive(Clone)]
struct FrameAnimationProjectSnapshot {
    project_id: String,
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

#[derive(Clone)]
enum FrameAnimationIoJob {
    LoadProject {
        project_id: String,
    },
    SaveTemplates {
        templates: Vec<Value>,
    },
    ImportTemplate {
        path: PathBuf,
    },
    ExportTemplate {
        path: PathBuf,
        template: Value,
    },
    ExportArtifact {
        artifact: ArtifactRecord,
        destination: PathBuf,
    },
    RegisterRun {
        run: Value,
        project: Option<FrameAnimationProjectSnapshot>,
    },
}

#[derive(Clone)]
struct FrameAnimationIoRequest {
    context: FrameAnimationIoContext,
    job: FrameAnimationIoJob,
    repaint: Option<egui::Context>,
}

struct FrameAnimationIoReply {
    context: FrameAnimationIoContext,
    result: Result<FrameAnimationIoOutput, String>,
}

struct FrameAnimationProjectData {
    templates: Vec<crate::frame_animation::FrameAnimationTemplate>,
    report: Option<Value>,
    preflight: Option<Value>,
    session: Option<Value>,
    capture_artifacts: Vec<Value>,
    render: Option<Value>,
    insert_result: Option<Value>,
    warning: Option<String>,
}

enum FrameAnimationIoOutput {
    ProjectLoaded(FrameAnimationProjectData),
    TemplatesSaved,
    TemplateImported(crate::frame_animation::FrameAnimationTemplate),
    TemplateExported(PathBuf),
    ArtifactExported(PathBuf),
    RunRecorded {
        receipt: Option<Value>,
        operation_status: String,
        operation_error: Option<String>,
        retryable_error: bool,
        operations: Vec<OperationRecord>,
        artifacts: Vec<ArtifactRecord>,
    },
}

pub(super) struct FrameAnimationIoState {
    worker_tx: Option<Sender<FrameAnimationIoRequest>>,
    worker_rx: Option<Receiver<FrameAnimationIoReply>>,
    repaint: Option<egui::Context>,
    active_project_id: String,
    project_generation: u64,
    next_id: u64,
    in_flight: HashMap<u64, FrameAnimationIoRequest>,
    retry_request: Option<FrameAnimationIoRequest>,
    retry_error: Option<String>,
    load_failed_project_id: Option<String>,
    registered_run_ids: BTreeSet<String>,
}

impl Default for FrameAnimationIoState {
    fn default() -> Self {
        Self {
            worker_tx: None,
            worker_rx: None,
            repaint: None,
            active_project_id: String::new(),
            project_generation: 0,
            next_id: 0,
            in_flight: HashMap::new(),
            retry_request: None,
            retry_error: None,
            load_failed_project_id: None,
            registered_run_ids: BTreeSet::new(),
        }
    }
}

fn read_frame_animation_project(project_id: &str) -> Result<FrameAnimationProjectData, String> {
    let database = Database::open()?;
    let mut templates = crate::frame_animation::FrameAnimationTemplate::builtins();
    let mut warning = None;
    let key = format!("frame-animation.templates.{project_id}");
    if let Some(raw) = database.setting_text(&key)? {
        let values = serde_json::from_str::<Vec<Value>>(&raw).map_err(|error| {
            format!("Les templates Frame Animation enregistrés sont illisibles : {error}")
        })?;
        for (index, value) in values.into_iter().enumerate() {
            match crate::frame_animation::from_engine_json(&value) {
                Ok(mut template) => {
                    if templates.iter().any(|item| item.id == template.id) {
                        continue;
                    }
                    if !template.id.starts_with("custom-") {
                        template.id = format!("custom-{}", uuid::Uuid::new_v4());
                        warning = Some("Un template personnalisé sans identifiant a reçu un nouvel identifiant en mémoire.".to_owned());
                    }
                    templates.push(template);
                }
                Err(error) => {
                    warning = Some(format!(
                        "Le template personnalisé {} a été ignoré : {error}",
                        index + 1
                    ));
                }
            }
        }
    }
    let mut records = database
        .list_operations(project_id)?
        .into_iter()
        .filter(|operation| operation.tool_id == "frame-animation")
        .collect::<Vec<_>>();
    records.sort_by_key(|operation| std::cmp::Reverse(operation.created_at_ms));
    let mut data = FrameAnimationProjectData {
        templates,
        report: None,
        preflight: None,
        session: None,
        capture_artifacts: Vec::new(),
        render: None,
        insert_result: None,
        warning,
    };
    for operation in records {
        match operation.outputs.get("format").and_then(Value::as_str) {
            Some("track-content-frame-animation-inspect") if data.report.is_none() => {
                data.report = operation.outputs.get("report").cloned();
            }
            Some("track-content-frame-animation-preflight") if data.preflight.is_none() => {
                data.preflight = Some(operation.outputs.clone());
            }
            Some("track-content-frame-animation-session") if data.session.is_none() => {
                data.session = Some(operation.outputs.clone());
                data.capture_artifacts = operation
                    .outputs
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
            }
            Some("track-content-frame-animation-render") if data.render.is_none() => {
                data.render = Some(operation.outputs.clone());
            }
            Some("track-content-frame-animation-insert") if data.insert_result.is_none() => {
                data.insert_result = Some(operation.outputs.clone());
            }
            _ => {}
        }
    }
    Ok(data)
}

fn execute_frame_animation_io(
    context: &FrameAnimationIoContext,
    job: FrameAnimationIoJob,
) -> Result<FrameAnimationIoOutput, String> {
    match job {
        FrameAnimationIoJob::LoadProject { project_id } => {
            read_frame_animation_project(&project_id).map(FrameAnimationIoOutput::ProjectLoaded)
        }
        FrameAnimationIoJob::SaveTemplates { templates } => {
            let value = serde_json::to_string(&templates).map_err(|error| {
                format!("Sérialisation des templates Frame Animation impossible : {error}")
            })?;
            let key = format!("frame-animation.templates.{}", context.project_id);
            Database::open()?.set_setting_text(&key, &value)?;
            Ok(FrameAnimationIoOutput::TemplatesSaved)
        }
        FrameAnimationIoJob::ImportTemplate { path } => {
            let bytes = read_frame_animation_json_bytes(
                &path,
                FRAME_ANIMATION_MAX_TEMPLATE_JSON_BYTES,
                None,
                "le template JSON",
            )?;
            let raw = String::from_utf8(bytes).map_err(|error| {
                format!(
                    "Le template JSON {} n’est pas encodé en UTF-8 : {error}",
                    path.display()
                )
            })?;
            let value: Value = serde_json::from_str(&raw)
                .map_err(|error| format!("JSON invalide dans {} : {error}", path.display()))?;
            let mut template = crate::frame_animation::from_engine_json(&value)?;
            template.id = format!("custom-{}", uuid::Uuid::new_v4());
            Ok(FrameAnimationIoOutput::TemplateImported(template))
        }
        FrameAnimationIoJob::ExportTemplate { path, template } => {
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                fs::create_dir_all(parent).map_err(|error| {
                    format!("Impossible de préparer {} : {error}", parent.display())
                })?;
            }
            let body = serde_json::to_string_pretty(&template).map_err(|error| {
                format!("Sérialisation du template Frame Animation impossible : {error}")
            })?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|error| {
                    format!(
                        "Impossible de créer {} sans écrasement : {error}",
                        path.display()
                    )
                })?;
            if let Err(error) = file
                .write_all(format!("{body}\n").as_bytes())
                .and_then(|()| file.sync_all())
            {
                drop(file);
                let cleanup = fs::remove_file(&path);
                return Err(match cleanup {
                    Ok(()) => format!("Échec d’écriture du template {} : {error}", path.display()),
                    Err(cleanup) => format!(
                        "Échec d’écriture du template {} : {error}; le fichier partiel reste présent ({cleanup}).",
                        path.display()
                    ),
                });
            }
            Ok(FrameAnimationIoOutput::TemplateExported(path))
        }
        FrameAnimationIoJob::ExportArtifact {
            artifact,
            destination,
        } => {
            if artifact.project_id != context.project_id {
                return Err("Le résultat à copier appartient à un autre projet.".to_owned());
            }
            let source = crate::artifact_access::local_path(&artifact.storage_ref)?;
            let byte_limit = frame_animation_artifact_byte_limit(&artifact.kind);
            let metadata = fs::metadata(&source).map_err(|error| {
                format!("Impossible de lire les métadonnées de l’artefact : {error}")
            })?;
            if metadata.len() > byte_limit {
                return Err(format!(
                    "L’artefact dépasse la limite de {byte_limit} octets."
                ));
            }
            if let Some(parent) = destination
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                fs::create_dir_all(parent).map_err(|error| {
                    format!(
                        "Impossible de préparer le dossier {} : {error}",
                        parent.display()
                    )
                })?;
            }
            crate::artifact_access::export(&source, &artifact.sha256, &destination).map_err(
                |error| {
                    format!(
                        "Impossible d’enregistrer la copie {} : {error}",
                        destination.display()
                    )
                },
            )?;
            Ok(FrameAnimationIoOutput::ArtifactExported(destination))
        }
        FrameAnimationIoJob::RegisterRun { run, project } => {
            register_frame_animation_run(context, run, project)
        }
    }
}

fn register_frame_animation_run(
    context: &FrameAnimationIoContext,
    run: Value,
    project_snapshot: Option<FrameAnimationProjectSnapshot>,
) -> Result<FrameAnimationIoOutput, String> {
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
    if run_id.is_empty()
        || project_id.is_empty()
        || draft_id.is_empty()
        || context.project_id != project_id
        || context.draft_id != draft_id
    {
        return Err(
            "Le résultat Frame Animation ne fournit pas un runId, projectId et draftId cohérents."
                .to_owned(),
        );
    }
    let created_at_ms = run
        .get("createdAt")
        .and_then(parse_run_timestamp_ms)
        .unwrap_or_default();
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let completed_at_ms = run.get("completedAt").and_then(parse_run_timestamp_ms);
    let validation = (|| -> Result<(Value, Vec<ArtifactRecord>), String> {
        let summary = run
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
                    .and_then(|text| {
                        (text.len() <= FRAME_ANIMATION_MAX_RECEIPT_SUMMARY_BYTES)
                            .then(|| serde_json::from_str::<Value>(text).ok())
                            .flatten()
                    })
            })
            .ok_or_else(|| {
                run.get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Le run n’a pas produit de reçu JSON natif.")
                    .to_owned()
            })?;
        if summary.get("format").and_then(Value::as_str)
            != Some("track-content-frame-animation-cli-receipt")
            || summary.get("schemaVersion").and_then(Value::as_u64) != Some(1)
            || summary.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
            || summary.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
        {
            return Err(
                "Le reçu résumé ne correspond pas au projet Desktop et au brouillon lié."
                    .to_owned(),
            );
        }
        let summary_path = summary
            .get("receiptPath")
            .and_then(Value::as_str)
            .ok_or_else(|| "Le reçu ne fournit pas son chemin Desktop.".to_owned())?;
        let receipt_path = local_desktop_artifact_path(summary_path)?;
        let receipt_size = summary
            .get("sizeBytes")
            .and_then(Value::as_u64)
            .ok_or_else(|| "Le reçu résumé ne donne pas une taille valide.".to_owned())?;
        if receipt_size > FRAME_ANIMATION_MAX_RECEIPT_JSON_BYTES {
            return Err(format!(
                "Le reçu JSON dépasse la limite de {} octets.",
                FRAME_ANIMATION_MAX_RECEIPT_JSON_BYTES
            ));
        }
        let receipt_bytes = read_frame_animation_json_bytes(
            &receipt_path,
            FRAME_ANIMATION_MAX_RECEIPT_JSON_BYTES,
            Some(receipt_size),
            "le reçu complet",
        )?;
        let receipt_sha = format!("{:x}", sha2::Sha256::digest(&receipt_bytes));
        if receipt_sha
            != summary
                .get("sha256")
                .and_then(Value::as_str)
                .unwrap_or_default()
            || receipt_bytes.len() as u64 != receipt_size
        {
            return Err(
                "L’empreinte ou la taille du reçu complet ne correspond pas au reçu résumé."
                    .to_owned(),
            );
        }
        let receipt: Value = serde_json::from_slice(&receipt_bytes)
            .map_err(|error| format!("Le reçu complet est JSON invalide : {error}"))?;
        if receipt.get("projectId").and_then(Value::as_str) != Some(project_id.as_str())
            || receipt
                .get("draftId")
                .and_then(Value::as_str)
                .or_else(|| receipt.get("sourceDraftId").and_then(Value::as_str))
                != Some(draft_id.as_str())
        {
            return Err("Le reçu complet vise un autre projectId ou draftId.".to_owned());
        }
        let expected_format = match script_id {
            "capcut.frame-animation-inspect" => "track-content-frame-animation-inspect",
            "capcut.frame-animation-preflight" => "track-content-frame-animation-preflight",
            "capcut.frame-animation-capture" => "track-content-frame-animation-session",
            "capcut.frame-animation-render" => "track-content-frame-animation-render",
            "capcut.frame-animation-insert" => "track-content-frame-animation-insert",
            _ => return Err("Commande d’animation frame inconnue.".to_owned()),
        };
        if receipt.get("format").and_then(Value::as_str) != Some(expected_format)
            || receipt.get("schemaVersion").and_then(Value::as_u64) != Some(1)
        {
            return Err(format!(
                "Le reçu ne correspond pas au contrat v1 attendu ({expected_format})."
            ));
        }
        let project = project_snapshot
            .as_ref()
            .filter(|project| project.project_id == project_id)
            .ok_or_else(|| "Le projet natif n’existe plus dans la bibliothèque.".to_owned())?;
        let expected_title = run
            .pointer("/inputs/projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if project.draft_id.as_deref() != Some(draft_id.as_str())
            || project.title != expected_title
            || project.capcut_title.as_deref() != Some(expected_title)
        {
            return Err("Le reçu ne correspond plus à la liaison persistante et aux titres exacts du projet.".to_owned());
        }
        if script_id == "capcut.frame-animation-inspect"
            && (receipt.pointer("/report/draftId").and_then(Value::as_str)
                != Some(draft_id.as_str())
                || receipt.pointer("/report/name").and_then(Value::as_str) != Some(expected_title))
        {
            return Err(
                "Le rapport d’inspection ne correspond pas au brouillon et au titre lié."
                    .to_owned(),
            );
        }
        if script_id == "capcut.frame-animation-insert" {
            let result = receipt
                .get("result")
                .ok_or_else(|| "Le reçu d’insertion ne contient aucun résultat.".to_owned())?;
            if receipt.get("status").and_then(Value::as_str) != Some("completed")
                || result.get("safeAppend").and_then(Value::as_bool) != Some(true)
                || result.pointer("/audit/sameDraft").and_then(Value::as_bool) != Some(true)
                || result
                    .pointer("/audit/existingTracksPreserved")
                    .and_then(Value::as_bool)
                    != Some(true)
                || result
                    .pointer("/audit/mirrorsInSync")
                    .and_then(Value::as_bool)
                    != Some(true)
            {
                return Err(
                    "L’ajout CapCut n’a pas passé le contrôle du brouillon lié et des timelines."
                        .to_owned(),
                );
            }
            let target = result
                .get("target")
                .ok_or_else(|| "Le résultat ne donne pas le brouillon cible.".to_owned())?;
            if target.get("draftId").and_then(Value::as_str) != Some(draft_id.as_str())
                || target.get("name").and_then(Value::as_str) != Some(expected_title)
                || result
                    .pointer("/audit/appendedTrack")
                    .and_then(Value::as_str)
                    != run.pointer("/inputs/outputTitle").and_then(Value::as_str)
            {
                return Err(
                    "Le résultat ne vise pas le draftId, le titre et la piste attendus.".to_owned(),
                );
            }
        }
        let receipt_artifacts = receipt
            .get("artifacts")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if receipt_artifacts.len() > FRAME_ANIMATION_MAX_ARTIFACT_COUNT {
            return Err(format!(
                "Le reçu contient plus de {} artefacts; limite dépassée.",
                FRAME_ANIMATION_MAX_ARTIFACT_COUNT
            ));
        }
        let mut artifacts = Vec::new();
        let mut total_artifact_bytes = 0u64;
        for (index, item) in receipt_artifacts.iter().enumerate() {
            let storage_ref = item
                .get("storageRef")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!("L’artefact {} ne donne pas de chemin Desktop.", index + 1)
                })?;
            let path = local_desktop_artifact_path(storage_ref)?;
            let expected_size = item
                .get("sizeBytes")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    format!(
                        "La taille de l’artefact {} est absente ou invalide.",
                        index + 1
                    )
                })?;
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("report");
            let byte_limit = frame_animation_artifact_byte_limit(kind);
            total_artifact_bytes =
                total_artifact_bytes
                    .checked_add(expected_size)
                    .ok_or_else(|| {
                        "La taille cumulée des artefacts dépasse la capacité prise en charge."
                            .to_owned()
                    })?;
            if total_artifact_bytes > FRAME_ANIMATION_MAX_RUN_ARTIFACT_BYTES {
                return Err(format!(
                    "Les artefacts du run dépassent la limite cumulée de {} octets.",
                    FRAME_ANIMATION_MAX_RUN_ARTIFACT_BYTES
                ));
            }
            let expected_sha = item
                .get("sha256")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let actual_sha =
                hash_frame_animation_artifact(&path, expected_size, expected_sha, byte_limit)?;
            artifacts.push(ArtifactRecord {
                artifact_id: format!("frame-animation-agent-{run_id}-{index}"),
                project_id: project_id.clone(),
                tool_id: "frame-animation".to_owned(),
                kind: item
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("report")
                    .to_owned(),
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Résultat Frame Animation")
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
            artifact_id: format!("frame-animation-agent-{run_id}-receipt"),
            project_id: project_id.clone(),
            tool_id: "frame-animation".to_owned(),
            kind: "report".to_owned(),
            name: format!("Reçu complet · {script_id}"),
            mime_type: "application/json".to_owned(),
            storage_ref: receipt_path.display().to_string(),
            sha256: receipt_sha,
            prompt: None,
            metadata: json!({"scriptId":script_id,"agentRunId":run_id}),
            created_at_ms,
            updated_at_ms: completed_at_ms.unwrap_or(created_at_ms),
        });
        Ok((receipt, artifacts))
    })();
    let (receipt, artifacts, failure_message) = match validation {
        Ok((receipt, artifacts)) => (Some(receipt), artifacts, None),
        Err(error) => (None, Vec::new(), Some(error)),
    };
    let receipt_status = receipt
        .as_ref()
        .and_then(|value| value.get("status"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let operation_status = if status == "cancelled" {
        "cancelled"
    } else if status != "completed" || receipt_status == "failed" || failure_message.is_some() {
        "failed"
    } else if receipt_status == "blocked" {
        "blocked"
    } else {
        "completed"
    };
    let operation_error = if matches!(operation_status, "failed" | "blocked" | "cancelled") {
        failure_message
            .clone()
            .or_else(|| {
                receipt.as_ref().and_then(|value| {
                    value
                        .get("error")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
            })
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
    } else {
        None
    };
    let operation = OperationRecord {
        operation_id: format!("frame-animation-agent-{run_id}"),
        project_id: project_id.clone(),
        draft_id: Some(draft_id),
        tool_id: "frame-animation".to_owned(),
        status: operation_status.to_owned(),
        settings: json!({"scriptId":script_id}),
        inputs: run.get("inputs").cloned().unwrap_or(Value::Null),
        outputs: receipt.clone().unwrap_or(Value::Null),
        error: operation_error.clone(),
        created_at_ms,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| (end - start).max(0)),
    };
    let mut database = Database::open().map_err(|error| {
        format!("Le résultat Frame Animation n’a pas été enregistré dans SQLite : {error}")
    })?;
    if artifacts.is_empty() {
        database
            .save_operation_record(&operation)
            .map_err(|error| {
                format!("Le résultat Frame Animation n’a pas été enregistré dans SQLite : {error}")
            })?;
    } else {
        database
            .save_operation_and_artifacts(&operation, &artifacts)
            .map_err(|error| {
                format!("Le résultat Frame Animation n’a pas été enregistré dans SQLite : {error}")
            })?;
    }
    Ok(FrameAnimationIoOutput::RunRecorded {
        receipt,
        operation_status: operation_status.to_owned(),
        operation_error,
        retryable_error: failure_message.is_some(),
        operations: database.list_operations(&project_id)?,
        artifacts: database.list_artifacts(&project_id)?,
    })
}

fn frame_animation_template_export_signature(path: &PathBuf, template: &Value) -> String {
    format!(
        "{}\n{}",
        path.display(),
        serde_json::to_string(template).unwrap_or_default()
    )
}

fn frame_animation_artifact_export_signature(
    artifact: &ArtifactRecord,
    destination: &PathBuf,
) -> String {
    format!(
        "{}\n{}\n{}",
        artifact.project_id,
        artifact.artifact_id,
        destination.display()
    )
}

fn frame_animation_run_input_signature(run: &Value) -> String {
    const INPUT_KEYS: [&str; 15] = [
        "projectId",
        "draftId",
        "projectTitle",
        "mediaIds",
        "mode",
        "captureDensity",
        "captureCount",
        "duration",
        "audio",
        "templateJson",
        "sessionId",
        "renderId",
        "outputTitle",
        "insertAt",
        "insertTime",
    ];
    let Some(inputs) = run.get("inputs").and_then(Value::as_object) else {
        return String::new();
    };
    let selected = INPUT_KEYS
        .into_iter()
        .filter_map(|key| {
            inputs.get(key).map(|value| {
                (
                    key.to_owned(),
                    value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string()),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    serde_json::to_string(&selected).unwrap_or_default()
}

impl TrackContentApp {
    fn ensure_frame_animation_worker(&mut self) -> Result<(), String> {
        if self
            .frame_animation
            .io
            .as_ref()
            .is_some_and(|io| io.worker_tx.is_some() && io.worker_rx.is_some())
        {
            return Ok(());
        }
        let (request_tx, request_rx) = mpsc::channel::<FrameAnimationIoRequest>();
        let (reply_tx, reply_rx) = mpsc::channel::<FrameAnimationIoReply>();
        std::thread::Builder::new()
            .name("frame-animation-io".to_owned())
            .spawn(move || {
                while let Ok(request) = request_rx.recv() {
                    let context = request.context.clone();
                    let repaint = request.repaint.clone();
                    let result = execute_frame_animation_io(&context, request.job);
                    if reply_tx
                        .send(FrameAnimationIoReply { context, result })
                        .is_err()
                    {
                        break;
                    }
                    if let Some(repaint) = repaint {
                        repaint.request_repaint();
                    }
                }
            })
            .map_err(|error| {
                format!("Impossible de démarrer le worker Frame Animation : {error}")
            })?;
        let io = self
            .frame_animation
            .io
            .get_or_insert_with(FrameAnimationIoState::default);
        io.worker_tx = Some(request_tx);
        io.worker_rx = Some(reply_rx);
        Ok(())
    }

    fn set_frame_animation_context(&mut self, repaint: Option<egui::Context>) -> bool {
        let active_project_id = self.shell.project_id.clone();
        let changed = {
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            let changed = io.active_project_id != active_project_id;
            if changed {
                io.active_project_id = active_project_id;
                io.project_generation = io.project_generation.wrapping_add(1).max(1);
                io.load_failed_project_id = None;
            }
            if let Some(repaint) = repaint {
                io.repaint = Some(repaint);
            }
            changed
        };
        if changed {
            self.frame_animation.loaded_project_id.clear();
            self.frame_animation.report = None;
            self.frame_animation.preflight = None;
            self.frame_animation.selected_ids.clear();
            self.frame_animation.session = None;
            self.frame_animation.render = None;
            self.frame_animation.insert_result = None;
            self.frame_animation.capture_artifacts.clear();
            self.frame_animation.registered_run_id.clear();
            self.frame_animation.preview = None;
            self.frame_animation.preview_pending_ref = None;
            self.frame_animation.error = None;
            self.frame_animation.notice = None;
            self.frame_animation.templates =
                crate::frame_animation::FrameAnimationTemplate::builtins();
            self.frame_animation.template = self.frame_animation.templates[0].clone();
            self.frame_animation.output_title = self
                .project_catalog
                .projects
                .iter()
                .find(|project| project.project_id == self.shell.project_id)
                .map(|_| "Animation des captures".to_owned())
                .unwrap_or_default();
            self.frame_animation.mode = "single".to_owned();
            self.frame_animation.capture_density = "auto".to_owned();
            self.frame_animation.capture_count = 30;
            self.frame_animation.duration = 5;
            self.frame_animation.audio = false;
            self.frame_animation.insert_at = "end".to_owned();
            self.frame_animation.insert_time = 0.0;
        }
        changed
    }

    fn enqueue_frame_animation_io(
        &mut self,
        kind: FrameAnimationIoKind,
        project_id: String,
        draft_id: String,
        input_signature: String,
        job: FrameAnimationIoJob,
    ) -> Result<FrameAnimationIoContext, String> {
        self.set_frame_animation_context(None);
        let request = {
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            let context = FrameAnimationIoContext {
                id: io.next_id,
                kind,
                project_id,
                active_project_id: io.active_project_id.clone(),
                project_generation: io.project_generation,
                input_signature,
                draft_id,
            };
            io.next_id = io.next_id.wrapping_add(1).max(1);
            FrameAnimationIoRequest {
                context,
                job,
                repaint: io.repaint.clone(),
            }
        };
        if let Err(error) = self.ensure_frame_animation_worker() {
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            io.retry_request = Some(request.clone());
            io.retry_error = Some(error.clone());
            if kind == FrameAnimationIoKind::LoadProject {
                io.load_failed_project_id = Some(request.context.project_id.clone());
            }
            return Err(error);
        }
        let sender = self
            .frame_animation
            .io
            .as_ref()
            .and_then(|io| io.worker_tx.as_ref())
            .cloned();
        let Some(sender) = sender else {
            let error = "Le worker Frame Animation est indisponible.".to_owned();
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            io.retry_request = Some(request.clone());
            io.retry_error = Some(error.clone());
            return Err(error);
        };
        if sender.send(request.clone()).is_err() {
            let error = "Le worker Frame Animation s’est arrêté avant la demande.".to_owned();
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            io.retry_request = Some(request.clone());
            io.retry_error = Some(error.clone());
            if kind == FrameAnimationIoKind::LoadProject {
                io.load_failed_project_id = Some(request.context.project_id.clone());
            }
            return Err(error);
        }
        let io = self
            .frame_animation
            .io
            .get_or_insert_with(FrameAnimationIoState::default);
        io.in_flight.insert(request.context.id, request.clone());
        if io.retry_request.as_ref().is_some_and(|retry| {
            retry.context.kind == kind && retry.context.project_id == request.context.project_id
        }) {
            io.retry_request = None;
            io.retry_error = None;
        }
        Ok(request.context)
    }

    fn frame_animation_script_inputs(&self) -> Option<BTreeMap<String, String>> {
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)?;
        let mut inputs = BTreeMap::new();
        inputs.insert("projectId".to_owned(), self.shell.project_id.clone());
        inputs.insert(
            "draftId".to_owned(),
            project.draft_id.clone().unwrap_or_default(),
        );
        inputs.insert("projectTitle".to_owned(), project.title.clone());
        inputs.insert(
            "mediaIds".to_owned(),
            serde_json::to_string(&self.frame_animation.selected_ids.iter().collect::<Vec<_>>())
                .unwrap_or_else(|_| "[]".to_owned()),
        );
        inputs.insert("mode".to_owned(), self.frame_animation.mode.clone());
        inputs.insert(
            "captureDensity".to_owned(),
            self.frame_animation.capture_density.clone(),
        );
        inputs.insert(
            "captureCount".to_owned(),
            self.frame_animation.capture_count.to_string(),
        );
        inputs.insert(
            "duration".to_owned(),
            self.frame_animation.duration.to_string(),
        );
        inputs.insert("audio".to_owned(), self.frame_animation.audio.to_string());
        inputs.insert(
            "templateJson".to_owned(),
            self.frame_animation.template.to_engine_json().to_string(),
        );
        inputs.insert(
            "sessionId".to_owned(),
            self.frame_animation
                .session
                .as_ref()
                .and_then(|value| value.get("sessionId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        inputs.insert(
            "renderId".to_owned(),
            self.frame_animation
                .render
                .as_ref()
                .and_then(|value| value.get("renderId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        );
        inputs.insert(
            "outputTitle".to_owned(),
            self.frame_animation.output_title.clone(),
        );
        inputs.insert(
            "insertAt".to_owned(),
            self.frame_animation.insert_at.clone(),
        );
        inputs.insert(
            "insertTime".to_owned(),
            format!("{:.1}", self.frame_animation.insert_time),
        );
        Some(inputs)
    }

    fn frame_animation_custom_templates(&self) -> Vec<Value> {
        self.frame_animation
            .templates
            .iter()
            .filter(|template| template.id.starts_with("custom-"))
            .map(crate::frame_animation::FrameAnimationTemplate::to_engine_json)
            .collect()
    }

    fn current_frame_animation_input_signature(&self) -> String {
        self.frame_animation_script_inputs()
            .and_then(|inputs| serde_json::to_string(&inputs).ok())
            .unwrap_or_default()
    }

    fn frame_animation_export_destination(&self) -> Result<PathBuf, String> {
        if !self.frame_animation.export_path.trim().is_empty() {
            return Ok(PathBuf::from(self.frame_animation.export_path.trim()));
        }
        crate::desktop_data::local_root_os()
            .map(PathBuf::from)
            .map(|root| root.join("TrackContent/Desktop/exports").join(format!("{}.json", self.frame_animation.template.id)))
            .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())
    }

    fn frame_animation_io_inputs_are_current(&self, request: &FrameAnimationIoRequest) -> bool {
        match &request.job {
            FrameAnimationIoJob::LoadProject { .. } => true,
            FrameAnimationIoJob::SaveTemplates { .. } => {
                serde_json::to_string(&self.frame_animation_custom_templates())
                    .is_ok_and(|signature| signature == request.context.input_signature)
            }
            FrameAnimationIoJob::ImportTemplate { .. } => {
                self.frame_animation.import_path.trim() == request.context.input_signature
            }
            FrameAnimationIoJob::ExportTemplate { path, template } => self
                .frame_animation_export_destination()
                .ok()
                .is_some_and(|current_path| {
                    frame_animation_template_export_signature(
                        &current_path,
                        &self.frame_animation.template.to_engine_json(),
                    ) == request.context.input_signature
                        && frame_animation_template_export_signature(path, template)
                            == request.context.input_signature
                }),
            FrameAnimationIoJob::ExportArtifact {
                artifact,
                destination,
            } => {
                let same_destination =
                    PathBuf::from(self.frame_animation.save_path.trim()) == *destination;
                let in_session = self.frame_animation.capture_artifacts.iter().any(|item| {
                    frame_animation_artifact_record(&self.shell.project_id, item).is_ok_and(
                        |current| {
                            current.artifact_id == artifact.artifact_id
                                && current.sha256 == artifact.sha256
                        },
                    )
                });
                let in_render = self
                    .frame_animation
                    .render
                    .as_ref()
                    .and_then(|render| render.get("artifacts"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|item| {
                        frame_animation_artifact_record(&self.shell.project_id, item).is_ok_and(
                            |current| {
                                current.artifact_id == artifact.artifact_id
                                    && current.sha256 == artifact.sha256
                            },
                        )
                    });
                same_destination
                    && (in_session || in_render)
                    && frame_animation_artifact_export_signature(artifact, destination)
                        == request.context.input_signature
            }
            FrameAnimationIoJob::RegisterRun { run, .. } => {
                self.current_frame_animation_input_signature() == request.context.input_signature
                    && frame_animation_run_input_signature(run) == request.context.input_signature
                    && run.get("projectId").and_then(Value::as_str)
                        == Some(self.shell.project_id.as_str())
            }
        }
    }

    fn sync_frame_animation_inputs(&mut self, ctx: &egui::Context) {
        self.set_frame_animation_context(Some(ctx.clone()));
        if !self.shell.project_id.is_empty()
            && self.frame_animation.loaded_project_id != self.shell.project_id
        {
            let io = self.frame_animation.io.as_ref();
            let loading = io.is_some_and(|io| {
                io.in_flight.values().any(|request| {
                    request.context.kind == FrameAnimationIoKind::LoadProject
                        && request.context.project_id == self.shell.project_id
                        && request.context.project_generation == io.project_generation
                })
            });
            let failed = io.is_some_and(|io| {
                io.load_failed_project_id.as_deref() == Some(self.shell.project_id.as_str())
            });
            if !loading && !failed {
                let project_id = self.shell.project_id.clone();
                if let Err(error) = self.enqueue_frame_animation_io(
                    FrameAnimationIoKind::LoadProject,
                    project_id.clone(),
                    String::new(),
                    String::new(),
                    FrameAnimationIoJob::LoadProject {
                        project_id: project_id.clone(),
                    },
                ) {
                    self.frame_animation.error = Some(error);
                    if let Some(io) = self.frame_animation.io.as_mut() {
                        io.load_failed_project_id = Some(project_id);
                    }
                }
            }
        }
        if let Some(inputs) = self.frame_animation_script_inputs() {
            self.scripts.inputs.extend(inputs);
        }
    }

    fn persist_frame_animation_templates(&mut self) {
        if self.shell.project_id.is_empty() {
            self.frame_animation.error = Some(
                "Choisis un projet avant d’enregistrer les templates personnalisés.".to_owned(),
            );
            return;
        }
        let templates = self.frame_animation_custom_templates();
        let signature = match serde_json::to_string(&templates) {
            Ok(signature) => signature,
            Err(error) => {
                self.frame_animation.error =
                    Some(format!("Sérialisation des templates impossible : {error}"));
                return;
            }
        };
        if self.frame_animation.io.as_ref().is_some_and(|io| {
            io.in_flight.values().any(|request| {
                request.context.kind == FrameAnimationIoKind::SaveTemplates
                    && request.context.project_id == self.shell.project_id
                    && request.context.project_generation == io.project_generation
                    && request.context.input_signature == signature
            })
        }) {
            return;
        }
        match self.enqueue_frame_animation_io(
            FrameAnimationIoKind::SaveTemplates,
            self.shell.project_id.clone(),
            String::new(),
            signature,
            FrameAnimationIoJob::SaveTemplates { templates },
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice =
                    Some("Enregistrement des templates personnalisés en arrière-plan…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }

    fn poll_frame_animation_io(&mut self, ctx: &egui::Context) {
        if let Some(io) = self.frame_animation.io.as_mut() {
            io.repaint = Some(ctx.clone());
        }
        let (replies, disconnected) = {
            let Some(io) = self.frame_animation.io.as_mut() else {
                return;
            };
            let Some(receiver) = io.worker_rx.as_ref() else {
                return;
            };
            let mut replies = Vec::new();
            let mut disconnected = false;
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
            (replies, disconnected)
        };

        for reply in replies {
            let request = self
                .frame_animation
                .io
                .as_mut()
                .and_then(|io| io.in_flight.remove(&reply.context.id));
            let Some(request) = request else { continue };
            let context_is_current = self.frame_animation.io.as_ref().is_some_and(|io| {
                self.shell.project_id == request.context.active_project_id
                    && request.context.project_id == request.context.active_project_id
                    && io.active_project_id == request.context.active_project_id
                    && io.project_generation == request.context.project_generation
            });
            if !context_is_current {
                continue;
            }

            match reply.result {
                Err(error) => {
                    self.frame_animation.error = Some(error.clone());
                    self.frame_animation.notice = None;
                    if let Some(io) = self.frame_animation.io.as_mut() {
                        io.retry_request = Some(request.clone());
                        io.retry_error = Some(error.clone());
                        if request.context.kind == FrameAnimationIoKind::LoadProject {
                            io.load_failed_project_id = Some(request.context.project_id.clone());
                        }
                    }
                }
                Ok(output) => {
                    let inputs_are_current = self.frame_animation_io_inputs_are_current(&request);
                    match output {
                        FrameAnimationIoOutput::ProjectLoaded(data) => {
                            if !inputs_are_current {
                                continue;
                            }
                            self.frame_animation.templates = data.templates;
                            if !self
                                .frame_animation
                                .templates
                                .iter()
                                .any(|item| item.id == self.frame_animation.template.id)
                            {
                                self.frame_animation.template = self
                                    .frame_animation
                                    .templates
                                    .first()
                                    .cloned()
                                    .unwrap_or_else(|| {
                                        crate::frame_animation::FrameAnimationTemplate::builtins()
                                            [0]
                                        .clone()
                                    });
                            }
                            self.frame_animation.report = data.report;
                            self.frame_animation.preflight = data.preflight;
                            self.frame_animation.session = data.session;
                            self.frame_animation.capture_artifacts = data.capture_artifacts;
                            self.frame_animation.render = data.render;
                            self.frame_animation.insert_result = data.insert_result;
                            self.frame_animation.loaded_project_id =
                                request.context.project_id.clone();
                            self.frame_animation.error = data.warning;
                            self.frame_animation.notice = None;
                            if let Some(io) = self.frame_animation.io.as_mut() {
                                io.load_failed_project_id = None;
                                io.retry_error = None;
                                if io.retry_request.as_ref().is_some_and(|retry| {
                                    retry.context.kind == FrameAnimationIoKind::LoadProject
                                }) {
                                    io.retry_request = None;
                                }
                            }
                        }
                        FrameAnimationIoOutput::TemplatesSaved => {
                            if inputs_are_current {
                                self.frame_animation.error = None;
                                self.frame_animation.notice = Some(
                                    "Templates personnalisés enregistrés dans Desktop.".to_owned(),
                                );
                                if let Some(io) = self.frame_animation.io.as_mut() {
                                    io.retry_error = None;
                                    if io.retry_request.as_ref().is_some_and(|retry| {
                                        retry.context.kind == FrameAnimationIoKind::SaveTemplates
                                    }) {
                                        io.retry_request = None;
                                    }
                                }
                            } else {
                                self.persist_frame_animation_templates();
                            }
                        }
                        FrameAnimationIoOutput::TemplateImported(template) => {
                            if !inputs_are_current {
                                continue;
                            }
                            self.frame_animation.template = template.clone();
                            if let Some(existing) = self
                                .frame_animation
                                .templates
                                .iter_mut()
                                .find(|item| item.id == template.id)
                            {
                                *existing = template;
                            } else {
                                self.frame_animation.templates.push(template);
                            }
                            self.persist_frame_animation_templates();
                            self.frame_animation.error = None;
                            self.frame_animation.notice = Some(
                                "Template importé; enregistrement local en arrière-plan…"
                                    .to_owned(),
                            );
                        }
                        FrameAnimationIoOutput::TemplateExported(path) => {
                            if !inputs_are_current {
                                continue;
                            }
                            self.frame_animation.export_path = path.display().to_string();
                            self.frame_animation.error = None;
                            self.frame_animation.notice =
                                Some(format!("Template exporté : {}", path.display()));
                        }
                        FrameAnimationIoOutput::ArtifactExported(path) => {
                            if !inputs_are_current {
                                continue;
                            }
                            self.frame_animation.error = None;
                            self.frame_animation.notice =
                                Some(format!("Copie enregistrée : {}", path.display()));
                        }
                        FrameAnimationIoOutput::RunRecorded {
                            receipt,
                            operation_status,
                            operation_error,
                            retryable_error,
                            operations,
                            artifacts,
                        } => {
                            let run_id = match &request.job {
                                FrameAnimationIoJob::RegisterRun { run, .. } => run
                                    .get("runId")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_owned(),
                                _ => String::new(),
                            };
                            if !run_id.is_empty() {
                                self.frame_animation.registered_run_id = run_id.clone();
                                if let Some(io) = self.frame_animation.io.as_mut() {
                                    io.registered_run_ids.insert(run_id);
                                    if retryable_error {
                                        io.retry_request = Some(request.clone());
                                        io.retry_error = operation_error.clone();
                                    } else {
                                        io.retry_error = None;
                                        if io.retry_request.as_ref().is_some_and(|retry| {
                                            retry.context.kind == FrameAnimationIoKind::RegisterRun
                                        }) {
                                            io.retry_request = None;
                                        }
                                    }
                                }
                            }
                            self.shell.operations = operations;
                            self.shell.artifacts = artifacts;
                            if retryable_error {
                                self.frame_animation.error = operation_error.clone();
                                self.frame_animation.notice = Some("Le résultat a été enregistré comme échec; corrige le fichier si nécessaire puis réessaie son enregistrement.".to_owned());
                            }
                            if inputs_are_current {
                                if let Some(receipt) = receipt {
                                    let script_id = match &request.job {
                                        FrameAnimationIoJob::RegisterRun { run, .. } => run
                                            .get("scriptId")
                                            .and_then(Value::as_str)
                                            .unwrap_or_default(),
                                        _ => "",
                                    };
                                    match script_id {
                                        "capcut.frame-animation-inspect" => {
                                            self.frame_animation.report =
                                                receipt.get("report").cloned();
                                            self.frame_animation.preflight = None;
                                        }
                                        "capcut.frame-animation-preflight" => {
                                            self.frame_animation.preflight = Some(receipt.clone())
                                        }
                                        "capcut.frame-animation-capture" => {
                                            self.frame_animation.session = Some(receipt.clone());
                                            self.frame_animation.capture_artifacts = receipt
                                                .get("artifacts")
                                                .and_then(Value::as_array)
                                                .cloned()
                                                .unwrap_or_default();
                                            self.frame_animation.render = None;
                                            self.frame_animation.selected_capture = 0;
                                            self.frame_animation.preview = None;
                                        }
                                        "capcut.frame-animation-render" => {
                                            self.frame_animation.render = Some(receipt.clone())
                                        }
                                        "capcut.frame-animation-insert" => {
                                            self.frame_animation.insert_result = Some(receipt)
                                        }
                                        _ => {}
                                    }
                                }
                                self.frame_animation.error = operation_error.clone();
                                self.frame_animation.notice = Some(
                                    if operation_status == "blocked" {
                                        "Précontrôle enregistré; des gardes bloquent cette action."
                                            .to_owned()
                                    } else if operation_status == "failed" {
                                        "L’opération Frame Animation a échoué; consulte son message et ses journaux.".to_owned()
                                    } else {
                                        "Résultat, fichiers et empreintes enregistrés dans le centre d’opérations Desktop.".to_owned()
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }

        if disconnected {
            let io = self
                .frame_animation
                .io
                .get_or_insert_with(FrameAnimationIoState::default);
            io.worker_rx = None;
            io.worker_tx = None;
            if let Some((_, request)) = io.in_flight.drain().max_by_key(|(id, _)| *id) {
                if request.context.project_id == self.shell.project_id
                    && request.context.project_generation == io.project_generation
                {
                    let error = "Le worker Frame Animation s’est arrêté sans résultat; l’opération peut être reprise.".to_owned();
                    self.frame_animation.error = Some(error.clone());
                    io.retry_error = Some(error);
                    if request.context.kind == FrameAnimationIoKind::LoadProject {
                        io.load_failed_project_id = Some(request.context.project_id.clone());
                    }
                    io.retry_request = Some(request);
                }
            }
        }
    }

    fn retry_frame_animation_io(&mut self) {
        let Some(request) = self
            .frame_animation
            .io
            .as_ref()
            .and_then(|io| io.retry_request.clone())
        else {
            return;
        };
        if request.context.project_id != self.shell.project_id {
            self.frame_animation.error =
                Some("La reprise attend le projet qui a lancé l’opération.".to_owned());
            return;
        }
        let (kind, draft_id, signature, job) = match request.job {
            FrameAnimationIoJob::LoadProject { .. } => {
                let project_id = self.shell.project_id.clone();
                (
                    FrameAnimationIoKind::LoadProject,
                    String::new(),
                    String::new(),
                    FrameAnimationIoJob::LoadProject { project_id },
                )
            }
            FrameAnimationIoJob::SaveTemplates { .. } => {
                let templates = self.frame_animation_custom_templates();
                let signature = serde_json::to_string(&templates).unwrap_or_default();
                (
                    FrameAnimationIoKind::SaveTemplates,
                    String::new(),
                    signature,
                    FrameAnimationIoJob::SaveTemplates { templates },
                )
            }
            FrameAnimationIoJob::ImportTemplate { .. } => {
                let path = PathBuf::from(self.frame_animation.import_path.trim());
                let signature = self.frame_animation.import_path.trim().to_owned();
                (
                    FrameAnimationIoKind::ImportTemplate,
                    String::new(),
                    signature,
                    FrameAnimationIoJob::ImportTemplate { path },
                )
            }
            FrameAnimationIoJob::ExportTemplate { .. } => {
                let template = self.frame_animation.template.to_engine_json();
                match self.frame_animation_export_destination() {
                    Ok(path) => {
                        let signature = frame_animation_template_export_signature(&path, &template);
                        (
                            FrameAnimationIoKind::ExportTemplate,
                            String::new(),
                            signature,
                            FrameAnimationIoJob::ExportTemplate { path, template },
                        )
                    }
                    Err(error) => {
                        self.frame_animation.error = Some(error);
                        return;
                    }
                }
            }
            FrameAnimationIoJob::ExportArtifact { artifact, .. } => {
                let destination = PathBuf::from(self.frame_animation.save_path.trim());
                if destination.as_os_str().is_empty() {
                    self.frame_animation.error = Some(
                        "Saisis un chemin de destination pour enregistrer une copie.".to_owned(),
                    );
                    return;
                }
                let current = self
                    .frame_animation
                    .capture_artifacts
                    .iter()
                    .chain(
                        self.frame_animation
                            .render
                            .as_ref()
                            .and_then(|render| render.get("artifacts"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten(),
                    )
                    .filter_map(|item| {
                        frame_animation_artifact_record(&self.shell.project_id, item).ok()
                    })
                    .find(|candidate| {
                        candidate.artifact_id == artifact.artifact_id
                            && candidate.sha256 == artifact.sha256
                    });
                let Some(artifact) = current else {
                    self.frame_animation.error = Some(
                        "Le résultat à copier n’est plus dans la sélection courante.".to_owned(),
                    );
                    return;
                };
                let signature = frame_animation_artifact_export_signature(&artifact, &destination);
                (
                    FrameAnimationIoKind::ExportArtifact,
                    String::new(),
                    signature,
                    FrameAnimationIoJob::ExportArtifact {
                        artifact,
                        destination,
                    },
                )
            }
            FrameAnimationIoJob::RegisterRun { run, .. } => {
                let project = self
                    .project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == self.shell.project_id)
                    .map(|project| FrameAnimationProjectSnapshot {
                        project_id: project.project_id.clone(),
                        draft_id: project.draft_id.clone(),
                        title: project.title.clone(),
                        capcut_title: project.capcut_title.clone(),
                    });
                (
                    FrameAnimationIoKind::RegisterRun,
                    request.context.draft_id.clone(),
                    frame_animation_run_input_signature(&run),
                    FrameAnimationIoJob::RegisterRun { run, project },
                )
            }
        };
        match self.enqueue_frame_animation_io(
            kind,
            self.shell.project_id.clone(),
            draft_id,
            signature,
            job,
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice =
                    Some("Reprise Frame Animation en arrière-plan…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }

    fn frame_animation_retry_ui(&mut self, ui: &mut egui::Ui) {
        let can_retry = self.frame_animation.io.as_ref().is_some_and(|io| {
            io.retry_request.as_ref().is_some_and(|request| {
                request.context.project_id == self.shell.project_id
                    && request.context.project_generation == io.project_generation
            })
        });
        if can_retry && ui.button("Réessayer l’opération Frame Animation").clicked() {
            self.retry_frame_animation_io();
        }
    }

    fn queue_frame_animation_import(&mut self) {
        let path_text = self.frame_animation.import_path.trim().to_owned();
        if path_text.is_empty() {
            self.frame_animation.error =
                Some("Saisis le chemin d’un template JSON à importer.".to_owned());
            return;
        }
        match self.enqueue_frame_animation_io(
            FrameAnimationIoKind::ImportTemplate,
            self.shell.project_id.clone(),
            String::new(),
            path_text.clone(),
            FrameAnimationIoJob::ImportTemplate {
                path: PathBuf::from(path_text),
            },
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice =
                    Some("Lecture du template en arrière-plan…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }

    fn queue_frame_animation_export(&mut self) {
        let template = self.frame_animation.template.to_engine_json();
        let path = match self.frame_animation_export_destination() {
            Ok(path) => path,
            Err(error) => {
                self.frame_animation.error = Some(error);
                return;
            }
        };
        let signature = frame_animation_template_export_signature(&path, &template);
        match self.enqueue_frame_animation_io(
            FrameAnimationIoKind::ExportTemplate,
            self.shell.project_id.clone(),
            String::new(),
            signature,
            FrameAnimationIoJob::ExportTemplate { path, template },
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice =
                    Some("Export du template en arrière-plan…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }

    fn queue_frame_animation_artifact_export(&mut self, artifact: &ArtifactRecord) {
        let destination = PathBuf::from(self.frame_animation.save_path.trim());
        if destination.as_os_str().is_empty() {
            self.frame_animation.error =
                Some("Saisis un chemin de destination pour enregistrer une copie.".into());
            return;
        }
        let signature = frame_animation_artifact_export_signature(artifact, &destination);
        match self.enqueue_frame_animation_io(
            FrameAnimationIoKind::ExportArtifact,
            artifact.project_id.clone(),
            String::new(),
            signature,
            FrameAnimationIoJob::ExportArtifact {
                artifact: artifact.clone(),
                destination,
            },
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice = Some("Copie du résultat en arrière-plan…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }

    fn invalidate_frame_animation_jobs(&mut self) {
        self.frame_animation.preflight = None;
        self.frame_animation.session = None;
        self.frame_animation.render = None;
        self.frame_animation.capture_artifacts.clear();
        self.frame_animation.preview = None;
    }

    pub(super) fn frame_animation_module_screen(&mut self, ui: &mut egui::Ui) {
        self.poll_frame_animation_io(ui.ctx());
        self.sync_frame_animation_inputs(ui.ctx());
        if !self.scripts.catalog_requested {
            self.scripts.catalog_requested = true;
            self.send_script_request("scripts.catalog", "catalog", json!({}));
            self.send_script_request("scripts.history", "runs", json!({"project_id": if self.shell.project_id.is_empty() { "desktop-global" } else { self.shell.project_id.as_str() }}));
        }
        let active = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let link_ready = active.as_ref().is_some_and(|project| {
            project.draft_id.as_deref() == Some(self.shell.draft_id.as_str())
                && !self.shell.draft_id.is_empty()
                && project.capcut_title.as_deref() == Some(project.title.as_str())
        });
        let project_id_label = if self.shell.project_id.is_empty() {
            "aucun".to_owned()
        } else {
            self.shell.project_id.clone()
        };
        let draft_id_label = if self.shell.draft_id.is_empty() {
            "aucune liaison".to_owned()
        } else {
            self.shell.draft_id.clone()
        };
        ui.heading("Animation des captures CapCut");
        ui.label("Inspecter la timeline, extraire les captures, choisir un template, rendre le MP4 et l’ajouter sur une nouvelle piste du brouillon lié.");
        crate::ui_theme::workspace_panel(ui, |ui| {
            let project_details = |ui: &mut egui::Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Projet actif verrouillé").strong());
                    if let Some(project) = &active {
                        ui.label(egui::RichText::new(&project.title).strong());
                    }
                });
                ui.small(format!(
                    "projectId : {} · draftId : {}",
                    project_id_label,
                    draft_id_label
                ));
                if let Some(project) = &active {
                    ui.small(format!(
                        "Titre Studio : {} · titre CapCut : {}",
                        project.title,
                        project.capcut_title.as_deref().unwrap_or("non lié")
                    ));
                }
                if !link_ready {
                    ui.colored_label(crate::ui_theme::warning(ui), "Choisis un projet lié à un seul draftId dont le titre Studio correspond exactement au titre CapCut.");
                }
            };
            if ui.available_width() >= 760.0 {
                ui.horizontal_top(|ui| {
                    let details_width = (ui.available_width() - 150.0).max(240.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(details_width, 1.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| project_details(ui),
                    );
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(140.0, 1.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            if ui.button("Changer le projet actif…").clicked() {
                                self.shell.screen = Screen::Projects;
                            }
                        },
                    );
                });
            } else {
                project_details(ui);
                if ui.button("Changer le projet actif…").clicked() {
                    self.shell.screen = Screen::Projects;
                }
            }
        });
        if !link_ready {
            if let Some(error) = &self.frame_animation.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            self.frame_animation_retry_ui(ui);
            self.artifact_io_status_ui(ui);
            self.render_module_action_shortcuts(ui, "frame-animation");
            return;
        }
        if self.frame_animation.loaded_project_id != self.shell.project_id {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Chargement du projet Frame Animation").strong());
                let loading = self.frame_animation.io.as_ref().is_some_and(|io| {
                    io.in_flight.values().any(|request| {
                        request.context.kind == FrameAnimationIoKind::LoadProject
                            && request.context.project_id == self.shell.project_id
                            && request.context.project_generation == io.project_generation
                    })
                });
                if loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Lecture des résultats et templates dans le worker…");
                    });
                }
                if let Some(error) = &self.frame_animation.error {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                self.frame_animation_retry_ui(ui);
            });
            self.render_module_action_shortcuts(ui, "frame-animation");
            return;
        }

        let mut invalidate_jobs = false;
        let content_width = ui.available_width();
        if content_width >= 760.0 {
            let source_width = ((content_width - 12.0) * 0.31).clamp(340.0, 380.0);
            let template_width = (content_width - source_width - 12.0).max(220.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(source_width, 1.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.frame_animation_source_column_ui(ui, &mut invalidate_jobs);
                    },
                );
                ui.add_space(12.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(template_width, 1.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.frame_animation_template_settings_ui(ui, &mut invalidate_jobs);
                    },
                );
            });
        } else {
            self.frame_animation_source_column_ui(ui, &mut invalidate_jobs);
            self.frame_animation_template_settings_ui(ui, &mut invalidate_jobs);
        }

        let selected_duration = self
            .frame_animation
            .report
            .as_ref()
            .and_then(|report| report.get("media"))
            .and_then(Value::as_array)
            .map(|media| {
                media
                    .iter()
                    .filter(|item| {
                        item.get("mediaId")
                            .and_then(Value::as_str)
                            .is_some_and(|id| self.frame_animation.selected_ids.contains(id))
                    })
                    .flat_map(|item| {
                        item.get("occurrences")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default()
                    })
                    .filter(|occurrence| {
                        occurrence.get("visible").and_then(Value::as_bool) != Some(false)
                    })
                    .map(|occurrence| {
                        occurrence
                            .get("targetDuration")
                            .and_then(Value::as_f64)
                            .unwrap_or_default()
                    })
                    .sum::<f64>()
            })
            .unwrap_or_default();
        let captures = if self.frame_animation.capture_density == "manual" {
            self.frame_animation.capture_count
        } else {
            (selected_duration * 2.0).ceil().clamp(30.0, 150.0) as u32
        };
        let total_captures = captures
            * if self.frame_animation.mode == "batch" {
                self.frame_animation.selected_ids.len().max(1) as u32
            } else {
                1
            };
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Sortie").strong());
            let summary = format!(
                "{total_captures} capture(s) prévues · {selected_duration:.1} s de timeline · sortie {} s",
                self.frame_animation.duration
            );
            if ui.available_width() < 760.0 {
                ui.label(egui::RichText::new(summary).strong());
                ui.add_space(4.0);
                ui.label("Nom de la piste CapCut");
                ui.add_sized(
                    egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                    egui::TextEdit::singleline(&mut self.frame_animation.output_title),
                );
                ui.add_space(4.0);
                ui.label("Insertion");
                egui::ComboBox::from_id_salt("frame-animation-insert-at")
                    .selected_text(if self.frame_animation.insert_at == "end" {
                        "Fin du montage"
                    } else {
                        "Timecode manuel"
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.frame_animation.insert_at,
                            "end".to_owned(),
                            "Fin du montage",
                        );
                        ui.selectable_value(
                            &mut self.frame_animation.insert_at,
                            "manual".to_owned(),
                            "Timecode manuel",
                        );
                    });
                if self.frame_animation.insert_at == "manual" {
                    ui.add(
                        egui::DragValue::new(&mut self.frame_animation.insert_time)
                            .range(0.0..=1_000_000.0)
                            .speed(0.1)
                            .suffix(" s"),
                    );
                }
            } else {
                ui.columns(3, |columns| {
                    columns[0].label(summary);
                    columns[1].vertical(|ui| {
                        ui.label("Nom de la piste CapCut");
                        ui.add_sized(
                            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                            egui::TextEdit::singleline(&mut self.frame_animation.output_title),
                        );
                    });
                    columns[2].vertical(|ui| {
                        ui.label("Insertion");
                        egui::ComboBox::from_id_salt("frame-animation-insert-at")
                            .selected_text(if self.frame_animation.insert_at == "end" {
                                "Fin du montage"
                            } else {
                                "Timecode manuel"
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.frame_animation.insert_at,
                                    "end".to_owned(),
                                    "Fin du montage",
                                );
                                ui.selectable_value(
                                    &mut self.frame_animation.insert_at,
                                    "manual".to_owned(),
                                    "Timecode manuel",
                                );
                            });
                        if self.frame_animation.insert_at == "manual" {
                            ui.add(
                                egui::DragValue::new(&mut self.frame_animation.insert_time)
                                    .range(0.0..=1_000_000.0)
                                    .speed(0.1)
                                    .suffix(" s"),
                            );
                        }
                    });
                });
            }
        });
        if invalidate_jobs {
            self.invalidate_frame_animation_jobs();
        }
        self.sync_frame_animation_inputs(ui.ctx());
        if let Some(preflight) = &self.frame_animation.preflight {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        if preflight.get("status").and_then(Value::as_str) == Some("ready") {
                            "Précontrôle prêt"
                        } else {
                            "Précontrôle bloqué"
                        },
                    )
                    .strong(),
                );
                for blocker in preflight
                    .get("blockers")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                }
                if let Some(resources) = preflight.get("resources") {
                    ui.small(format!("Ressources RAM/CPU/locks : {resources}"));
                }
            });
        }
        self.render_module_action_shortcuts(ui, "frame-animation");
        self.render_frame_animation_result(ui);
        if let Some(notice) = &self.frame_animation.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
        if let Some(error) = &self.frame_animation.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        self.frame_animation_retry_ui(ui);
        self.artifact_io_status_ui(ui);
        if let Some(module) = crate::tool_catalog::find_module("frame-animation") {
            ui.colored_label(crate::ui_theme::warning(ui), module.native_status);
        }
    }

    fn frame_animation_capture_controls_ui(
        &mut self,
        ui: &mut egui::Ui,
        invalidate_jobs: &mut bool,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Capture de la timeline").strong());
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| {
                    ui.label("Mode");
                    egui::ComboBox::from_id_salt("frame-animation-mode")
                        .selected_text(&self.frame_animation.mode)
                        .show_ui(ui, |ui| {
                            for (id, title) in [
                                ("single", "Une vidéo"),
                                ("multi", "Multi-sélection · sortie combinée"),
                                ("batch", "Batch · une sortie par vidéo"),
                            ] {
                                if ui
                                    .selectable_value(
                                        &mut self.frame_animation.mode,
                                        id.to_owned(),
                                        title,
                                    )
                                    .changed()
                                {
                                    if self.frame_animation.mode == "single" {
                                        self.frame_animation.selected_ids = self
                                            .frame_animation
                                            .selected_ids
                                            .iter()
                                            .take(1)
                                            .cloned()
                                            .collect();
                                    }
                                    *invalidate_jobs = true;
                                }
                            }
                        });
                });
                columns[1].vertical(|ui| {
                    ui.label("Densité");
                    egui::ComboBox::from_id_salt("frame-animation-density")
                        .selected_text(if self.frame_animation.capture_density == "auto" {
                            "Auto · 2 images/s"
                        } else {
                            "Manuelle · 30–150"
                        })
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut self.frame_animation.capture_density,
                                    "auto".to_owned(),
                                    "Auto · 2 images/s",
                                )
                                .changed()
                            {
                                *invalidate_jobs = true;
                            }
                            if ui
                                .selectable_value(
                                    &mut self.frame_animation.capture_density,
                                    "manual".to_owned(),
                                    "Manuelle · 30–150",
                                )
                                .changed()
                            {
                                *invalidate_jobs = true;
                            }
                        });
                });
            });
            if self.frame_animation.capture_density == "manual"
                && ui
                    .add(
                        egui::Slider::new(&mut self.frame_animation.capture_count, 30..=150)
                            .text("Captures par source"),
                    )
                    .changed()
            {
                *invalidate_jobs = true;
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.frame_animation.duration, 1..=5)
                        .text("Durée · secondes"),
                )
                .changed()
            {
                *invalidate_jobs = true;
            }
            if ui
                .checkbox(
                    &mut self.frame_animation.audio,
                    "Extraire les extraits audio",
                )
                .changed()
            {
                *invalidate_jobs = true;
            }
        });
    }

    fn frame_animation_source_column_ui(
        &mut self,
        ui: &mut egui::Ui,
        invalidate_jobs: &mut bool,
    ) {
        self.frame_animation_capture_controls_ui(ui, invalidate_jobs);
        ui.add_space(8.0);
        self.frame_animation_video_selection_ui(ui, invalidate_jobs);
    }

    fn frame_animation_video_selection_ui(
        &mut self,
        ui: &mut egui::Ui,
        invalidate_jobs: &mut bool,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Vidéos visibles dans le brouillon").strong());
            ui.small("Inspecte le brouillon puis coche explicitement les médias. Aucune sélection n’est déduite automatiquement.");
            let media = self
                .frame_animation
                .report
                .as_ref()
                .and_then(|report| report.get("media"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if media.is_empty() {
                ui.label("Aucun rapport chargé.");
                if ui.button("Inspecter le brouillon CapCut").clicked() {
                    self.shell.module_action_id = "capcut.frame-animation-inspect".to_owned();
                    self.scripts.selected_id = self.shell.module_action_id.clone();
                }
            } else {
                egui::ScrollArea::vertical()
                    .max_height(230.0)
                    .show(ui, |ui| {
                        for item in &media {
                            let Some(media_id) = item.get("mediaId").and_then(Value::as_str) else {
                                continue;
                            };
                            let blockers = item
                                .get("blockers")
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            let blocked = !blockers.is_empty()
                                || item.get("available").and_then(Value::as_bool) != Some(true);
                            let mut selected = self.frame_animation.selected_ids.contains(media_id);
                            let label = format!(
                                "{} · {} portion(s) · {}",
                                item.get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("Vidéo sans nom"),
                                item.get("occurrenceCount")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                item.get("duration")
                                    .and_then(Value::as_f64)
                                    .map(|seconds| format!("{seconds:.1} s"))
                                    .unwrap_or_else(|| "durée inconnue".to_owned())
                            );
                            if ui
                                .add_enabled(!blocked, egui::Checkbox::new(&mut selected, label))
                                .changed()
                            {
                                if selected {
                                    if self.frame_animation.mode == "single" {
                                        self.frame_animation.selected_ids.clear();
                                    }
                                    self.frame_animation
                                        .selected_ids
                                        .insert(media_id.to_owned());
                                } else {
                                    self.frame_animation.selected_ids.remove(media_id);
                                }
                                *invalidate_jobs = true;
                            }
                            if blocked {
                                for blocker in blockers.iter().filter_map(Value::as_str) {
                                    ui.colored_label(crate::ui_theme::error(ui), blocker);
                                }
                            }
                            if let Some(warnings) = item.get("warnings").and_then(Value::as_array) {
                                for warning in warnings.iter().filter_map(Value::as_str) {
                                    ui.colored_label(crate::ui_theme::warning(ui), warning);
                                }
                            }
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout sélectionner").clicked() {
                        self.frame_animation.selected_ids = media
                            .iter()
                            .filter(|item| {
                                item.get("available").and_then(Value::as_bool) == Some(true)
                                    && item
                                        .get("blockers")
                                        .and_then(Value::as_array)
                                        .is_none_or(Vec::is_empty)
                            })
                            .filter_map(|item| {
                                item.get("mediaId")
                                    .and_then(Value::as_str)
                                    .map(str::to_owned)
                            })
                            .collect();
                        if self.frame_animation.mode == "single" {
                            self.frame_animation.selected_ids = self
                                .frame_animation
                                .selected_ids
                                .iter()
                                .take(1)
                                .cloned()
                                .collect();
                        }
                        *invalidate_jobs = true;
                    }
                    if ui.button("Tout désélectionner").clicked() {
                        self.frame_animation.selected_ids.clear();
                        *invalidate_jobs = true;
                    }
                    ui.label(format!(
                        "{} vidéo(s) sélectionnée(s)",
                        self.frame_animation.selected_ids.len()
                    ));
                });
            }
        });

    }

    fn frame_animation_template_settings_ui(
        &mut self,
        ui: &mut egui::Ui,
        invalidate_jobs: &mut bool,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("Templates et réglages").strong());

            let template_columns = if ui.available_width() < 760.0 { 2 } else { 3 };
            let mut selected_template_id = None;
            ui.columns(template_columns, |columns| {
                for (index, template) in self.frame_animation.templates.iter().enumerate() {
                    if columns[index % template_columns]
                        .selectable_label(
                            self.frame_animation.template.id == template.id,
                            &template.name,
                        )
                        .clicked()
                    {
                        selected_template_id = Some(template.id.clone());
                    }
                }
            });
            if let Some(template_id) = selected_template_id {
                if let Some(template) = self
                    .frame_animation
                    .templates
                    .iter()
                    .find(|template| template.id == template_id)
                    .cloned()
                {
                    self.frame_animation.template = template;
                    *invalidate_jobs = true;
                }
            }

            let mut changed = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("Nom");
                let name_width = (ui.available_width() - 42.0).clamp(120.0, 560.0);
                changed |= ui
                    .add_sized(
                        egui::vec2(name_width, ui.spacing().interact_size.y),
                        egui::TextEdit::singleline(&mut self.frame_animation.template.name),
                    )
                    .changed();
            });

            let settings_columns = if ui.available_width() < 760.0 { 2 } else { 3 };
            let mut background = parse_hex_color(&self.frame_animation.template.background)
                .unwrap_or(egui::Color32::from_rgb(9, 9, 11));
            let mut accent = parse_hex_color(&self.frame_animation.template.accent)
                .unwrap_or(egui::Color32::WHITE);
            ui.columns(settings_columns, |columns| {
                columns[0].vertical(|ui| {
                    ui.label("Mise en page");
                    egui::ComboBox::from_id_salt("frame-animation-layout")
                        .selected_text(&self.frame_animation.template.layout)
                        .show_ui(ui, |ui| {
                            for value in [
                                "flipbook",
                                "photo-montage",
                                "collage",
                                "filmstrip",
                                "cards",
                                "grid",
                            ] {
                                changed |= ui
                                    .selectable_value(
                                        &mut self.frame_animation.template.layout,
                                        value.to_owned(),
                                        value,
                                    )
                                    .changed();
                            }
                        });
                    ui.add_space(4.0);
                    ui.label("Mouvement");
                    egui::ComboBox::from_id_salt("frame-animation-motion")
                        .selected_text(&self.frame_animation.template.motion)
                        .show_ui(ui, |ui| {
                            for value in ["none", "zoom-in", "zoom-out", "pan"] {
                                changed |= ui
                                    .selectable_value(
                                        &mut self.frame_animation.template.motion,
                                        value.to_owned(),
                                        value,
                                    )
                                    .changed();
                            }
                        });
                    if settings_columns == 2 {
                        ui.add_space(4.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(
                                    &mut self.frame_animation.template.intensity,
                                    0.0..=1.0,
                                )
                                .text("Intensité"),
                            )
                            .changed();
                        ui.label("Fond");
                        if ui.color_edit_button_srgba(&mut background).changed() {
                            changed = true;
                        }
                    } else {
                        ui.add_space(4.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(
                                    &mut self.frame_animation.template.hero_count,
                                    4..=30,
                                )
                                .text("Images fortes"),
                            )
                            .changed();
                    }
                });

                columns[1].vertical(|ui| {
                    ui.label("Ordre");
                    egui::ComboBox::from_id_salt("frame-animation-order")
                        .selected_text(&self.frame_animation.template.order)
                        .show_ui(ui, |ui| {
                            for value in ["chronological", "reverse", "ping-pong"] {
                                changed |= ui
                                    .selectable_value(
                                        &mut self.frame_animation.template.order,
                                        value.to_owned(),
                                        value,
                                    )
                                    .changed();
                            }
                        });
                    ui.add_space(4.0);
                    ui.label("Transition");
                    egui::ComboBox::from_id_salt("frame-animation-transition")
                        .selected_text(&self.frame_animation.template.transition)
                        .show_ui(ui, |ui| {
                            for value in ["cut", "crossfade", "flash", "slide"] {
                                changed |= ui
                                    .selectable_value(
                                        &mut self.frame_animation.template.transition,
                                        value.to_owned(),
                                        value,
                                    )
                                    .changed();
                            }
                        });
                    ui.add_space(4.0);
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.frame_animation.template.gap, 0..=80)
                                .text("Espacement"),
                        )
                        .changed();
                    if settings_columns == 2 {
                        ui.add_space(4.0);
                        changed |= ui
                            .add(
                                egui::Slider::new(
                                    &mut self.frame_animation.template.hero_count,
                                    4..=30,
                                )
                                .text("Images fortes"),
                            )
                            .changed();
                        ui.label("Accent");
                        if ui.color_edit_button_srgba(&mut accent).changed() {
                            changed = true;
                        }
                    }
                });

                if settings_columns == 3 {
                    columns[2].vertical(|ui| {
                        changed |= ui
                            .add(
                                egui::Slider::new(
                                    &mut self.frame_animation.template.intensity,
                                    0.0..=1.0,
                                )
                                .text("Intensité"),
                            )
                            .changed();
                        ui.label("Fond");
                        if ui.color_edit_button_srgba(&mut background).changed() {
                            changed = true;
                        }
                        ui.add_space(4.0);
                        ui.label("Accent");
                        if ui.color_edit_button_srgba(&mut accent).changed() {
                            changed = true;
                        }
                    });
                }
            });
            if changed {
                self.frame_animation.template.background = format!(
                    "#{:02x}{:02x}{:02x}",
                    background.r(),
                    background.g(),
                    background.b()
                );
                self.frame_animation.template.accent = format!(
                    "#{:02x}{:02x}{:02x}",
                    accent.r(),
                    accent.g(),
                    accent.b()
                );
                if !self.frame_animation.template.id.starts_with("custom-") {
                    self.frame_animation.template.id =
                        format!("custom-{}", uuid::Uuid::new_v4());
                }
                self.frame_animation.template.clamp();
                if let Some(existing) = self
                    .frame_animation
                    .templates
                    .iter_mut()
                    .find(|item| item.id == self.frame_animation.template.id)
                {
                    *existing = self.frame_animation.template.clone();
                } else {
                    self.frame_animation
                        .templates
                        .push(self.frame_animation.template.clone());
                }
                self.persist_frame_animation_templates();
                *invalidate_jobs = true;
            }

            ui.add_space(6.0);
            ui.separator();
            let path_columns = if ui.available_width() >= 620.0 { 2 } else { 1 };
            ui.columns(path_columns, |columns| {
                columns[0].vertical(|ui| {
                    ui.label("Importer JSON depuis");
                    ui.add_sized(
                        egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                        egui::TextEdit::singleline(&mut self.frame_animation.import_path)
                            .hint_text("Chemin d’un template JSON"),
                    );
                    if ui.button("Importer et enregistrer").clicked() {
                        self.queue_frame_animation_import();
                    }
                });
                if path_columns == 2 {
                    columns[1].vertical(|ui| {
                        ui.label("Exporter vers");
                        ui.add_sized(
                            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                            egui::TextEdit::singleline(&mut self.frame_animation.export_path)
                                .hint_text("Chemin .json"),
                        );
                        if ui.button("Exporter JSON").clicked() {
                            self.queue_frame_animation_export();
                        }
                    });
                } else {
                    columns[0].add_space(6.0);
                    columns[0].vertical(|ui| {
                        ui.label("Exporter vers");
                        ui.add_sized(
                            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                            egui::TextEdit::singleline(&mut self.frame_animation.export_path)
                                .hint_text("Chemin .json"),
                        );
                        if ui.button("Exporter JSON").clicked() {
                            self.queue_frame_animation_export();
                        }
                    });
                }
            });
        });
    }

    fn render_frame_animation_result(&mut self, ui: &mut egui::Ui) {
        if let Some(session) = &self.frame_animation.session {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Session de captures").strong());
                ui.label(format!(
                    "{} · {} · {} / {} image(s)",
                    session
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .unwrap_or("session inconnue"),
                    session
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("état inconnu"),
                    session
                        .get("captures")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len),
                    session
                        .get("captureCount")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                ));
                if let Some(error) = session
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
            });
        }
        let images = self
            .frame_animation
            .capture_artifacts
            .iter()
            .filter(|item| item.get("kind").and_then(Value::as_str) == Some("image"))
            .cloned()
            .collect::<Vec<_>>();
        if !images.is_empty() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Captures consultables · {} image(s)",
                        images.len()
                    ))
                    .strong(),
                );
                egui::ScrollArea::horizontal()
                    .max_height(48.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (index, image) in images.iter().enumerate() {
                                let title = image
                                    .pointer("/metadata/sourceTimestamp")
                                    .and_then(Value::as_f64)
                                    .map(|seconds| format!("{seconds:.1} s"))
                                    .unwrap_or_else(|| format!("Image {}", index + 1));
                                if ui
                                    .selectable_label(
                                        self.frame_animation.selected_capture == index,
                                        title,
                                    )
                                    .clicked()
                                {
                                    self.frame_animation.selected_capture = index;
                                    self.frame_animation.preview = None;
                                    self.frame_animation.preview_pending_ref = None;
                                }
                            }
                        });
                    });
                if let Some(item) =
                    images.get(self.frame_animation.selected_capture.min(images.len() - 1))
                {
                    let storage_ref = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    match frame_animation_artifact_record(&self.shell.project_id, item) {
                        Ok(artifact) => self.load_frame_animation_preview(ui.ctx(), &artifact),
                        Err(reason) => self.frame_animation.error = Some(reason),
                    }
                    if let Some((_, texture)) = &self.frame_animation.preview {
                        ui.add(
                            egui::Image::new((texture.id(), texture.size_vec2()))
                                .max_width(800.0)
                                .max_height(520.0),
                        );
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Copier le chemin").clicked() {
                            ui.ctx().copy_text(storage_ref.clone());
                        }
                        if ui.button("Ouvrir l’image").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => {
                                    self.start_artifact_external_action(&artifact, false, ui.ctx())
                                }
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.frame_animation.save_path)
                                .desired_width(400.0)
                                .hint_text("Enregistrer sous… chemin de destination"),
                        );
                        if ui.button("Enregistrer une copie").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => {
                                    self.queue_frame_animation_artifact_export(&artifact)
                                }
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                    });
                }
            });
        }
        if let Some(render) = self.frame_animation.render.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Rendu MP4").strong());
                ui.label(format!(
                    "{} · {} · {:.0} %",
                    render
                        .get("renderId")
                        .and_then(Value::as_str)
                        .unwrap_or("rendu inconnu"),
                    render
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("état inconnu"),
                    render
                        .get("progress")
                        .and_then(Value::as_f64)
                        .unwrap_or_default()
                        * 100.0
                ));
                if let Some(error) = render
                    .get("error")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                {
                    ui.colored_label(crate::ui_theme::error(ui), error);
                }
                for item in render
                    .get("artifacts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|item| item.get("kind").and_then(Value::as_str) == Some("video"))
                {
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("animation.mp4")
                        .to_owned();
                    let path = item
                        .get("storageRef")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(name);
                        if ui.button("Ouvrir la vidéo").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => {
                                    self.start_artifact_external_action(&artifact, false, ui.ctx())
                                }
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                        if ui.button("Copier le chemin vidéo").clicked() {
                            ui.ctx().copy_text(path.clone());
                        }
                        ui.add(
                            egui::TextEdit::singleline(&mut self.frame_animation.save_path)
                                .desired_width(350.0)
                                .hint_text("Enregistrer sous…"),
                        );
                        if ui.button("Enregistrer une copie").clicked() {
                            match frame_animation_artifact_record(&self.shell.project_id, item) {
                                Ok(artifact) => {
                                    self.queue_frame_animation_artifact_export(&artifact)
                                }
                                Err(reason) => self.frame_animation.error = Some(reason),
                            }
                        }
                    });
                }
            });
        }
        if let Some(result) = self.frame_animation.insert_result.clone() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label(egui::RichText::new("Piste ajoutée au brouillon CapCut lié").strong());
                if let Some(target) = result.pointer("/result/target") {
                    ui.label(format!(
                        "{} · draftId {}",
                        result
                            .pointer("/result/audit/appendedTrack")
                            .and_then(Value::as_str)
                            .unwrap_or("Animation des captures"),
                        target.get("draftId").and_then(Value::as_str).unwrap_or("—")
                    ));
                    ui.small(format!("Brouillon exact : {} · pistes existantes conservées : {} · miroirs synchronisés : {}",
                        result.pointer("/result/audit/sameDraft").and_then(Value::as_bool).unwrap_or(false),
                        result.pointer("/result/audit/existingTracksPreserved").and_then(Value::as_bool).unwrap_or(false),
                        result.pointer("/result/audit/mirrorsInSync").and_then(Value::as_bool).unwrap_or(false)));
                    if ui.button("Copier le reçu d’insertion").clicked() {
                        ui.ctx()
                            .copy_text(serde_json::to_string_pretty(&result).unwrap_or_default());
                    }
                }
            });
        }
        if let Some(report) = &self.frame_animation.report {
            let mut text = serde_json::to_string_pretty(report).unwrap_or_default();
            ui.collapsing("Rapport complet d’inspection", |ui| {
                if ui.button("Copier le rapport JSON").clicked() {
                    ui.ctx().copy_text(text.clone());
                }
                egui::ScrollArea::vertical()
                    .max_height(250.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut text)
                                .interactive(false)
                                .code_editor()
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
        }
    }

    fn load_frame_animation_preview(&mut self, _ctx: &egui::Context, artifact: &ArtifactRecord) {
        if self
            .frame_animation
            .preview
            .as_ref()
            .is_some_and(|(path, _)| path == &artifact.storage_ref)
            || self.frame_animation.preview_pending_ref.as_deref()
                == Some(artifact.storage_ref.as_str())
            || self.artifacts.jobs.busy()
        {
            return;
        }
        if self.start_artifact_job(artifact, ArtifactAction::Image) {
            self.frame_animation.preview_pending_ref = Some(artifact.storage_ref.clone());
        }
    }

    pub(super) fn process_frame_animation_script_result(&mut self, run: &Value) {
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !script_id.starts_with("capcut.frame-animation-")
            || matches!(
                run.get("status").and_then(Value::as_str),
                Some("queued" | "running")
            )
        {
            return;
        }
        let run_id = run.get("runId").and_then(Value::as_str).unwrap_or_default();
        let project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if run_id.is_empty() || project_id.is_empty() || draft_id.is_empty() {
            self.frame_animation.error = Some("Le résultat Frame Animation ne fournit pas de runId, projectId et draftId; il n’a pas été enregistré.".to_owned());
            return;
        }
        if project_id != self.shell.project_id {
            return;
        }
        let already_handled = self.frame_animation.io.as_ref().is_some_and(|io| {
            io.registered_run_ids.contains(run_id)
                || io.in_flight.values().any(|request| {
                    matches!(
                        &request.job,
                        FrameAnimationIoJob::RegisterRun { run: pending, .. }
                            if pending.get("runId").and_then(Value::as_str) == Some(run_id)
                    )
                })
                || io.retry_request.as_ref().is_some_and(|request| {
                    matches!(
                        &request.job,
                        FrameAnimationIoJob::RegisterRun { run: pending, .. }
                            if pending.get("runId").and_then(Value::as_str) == Some(run_id)
                    )
                })
        });
        if already_handled || self.frame_animation.registered_run_id == run_id {
            return;
        }
        let project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == project_id)
            .map(|project| FrameAnimationProjectSnapshot {
                project_id: project.project_id.clone(),
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        let signature = frame_animation_run_input_signature(run);
        let job = FrameAnimationIoJob::RegisterRun {
            run: run.clone(),
            project,
        };
        match self.enqueue_frame_animation_io(
            FrameAnimationIoKind::RegisterRun,
            project_id.to_owned(),
            draft_id.to_owned(),
            signature,
            job,
        ) {
            Ok(_) => {
                self.frame_animation.error = None;
                self.frame_animation.notice = Some("Vérification du reçu et enregistrement du résultat Frame Animation dans le worker…".to_owned());
            }
            Err(error) => self.frame_animation.error = Some(error),
        }
    }
}
