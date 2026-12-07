use crate::storage::{ArtifactRecord, Database, NativeProjectSummary, OperationRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::Digest;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const CATALOG_JSON: &str = include_str!("../resources/motion-catalog.v1.json");

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSequence {
    pub key: String,
    pub title: String,
    pub family: String,
    pub duration: f32,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionPalette {
    pub name: String,
    pub background: String,
    pub colors: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionCatalog {
    pub schema_version: u32,
    pub source: String,
    pub sequences: Vec<MotionSequence>,
    pub palettes: Vec<MotionPalette>,
    pub fonts: Vec<String>,
    pub formats: Vec<String>,
    pub background_modes: Vec<String>,
    pub animation_modes: Vec<String>,
}

pub fn catalog() -> &'static MotionCatalog {
    static CATALOG: OnceLock<MotionCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON).expect("embedded Motion catalog must be valid")
    })
}

pub fn catalog_json() -> Result<serde_json::Value, String> {
    serde_json::from_str(CATALOG_JSON)
        .map_err(|error| format!("Le catalogue Motion intégré est invalide : {error}"))
}

pub fn load_snapshot(project_id: &str) -> Result<(NativeProjectSummary, MotionSnapshot), String> {
    let database = Database::open()?;
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le project_id natif {project_id} n’existe pas."))?;
    let snapshot = match database.setting_text(&format!("motion-snapshot:{project_id}"))? {
        Some(raw) => {
            let snapshot = serde_json::from_str::<MotionSnapshot>(&raw)
                .map_err(|error| format!("Brouillon Motion enregistré invalide : {error}"))?;
            snapshot.validate(project_id)?;
            snapshot
        }
        None => MotionSnapshot::empty(project_id),
    };
    Ok((project, snapshot))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionAssetRef {
    pub storage_ref: String,
    pub name: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSceneDraft {
    pub values: BTreeMap<String, String>,
    pub duration: f32,
    pub style_variant: u8,
    pub palette_index: usize,
    pub font: String,
    pub background_mode: String,
    pub background_color: String,
    pub accent_color: String,
    pub secondary_color: String,
    pub animation_mode: String,
    pub intensity: u8,
    pub transparent: bool,
    #[serde(default)]
    pub image: Option<MotionAssetRef>,
    #[serde(default)]
    pub video: Option<MotionAssetRef>,
    #[serde(default)]
    pub audio: Option<MotionAssetRef>,
}

impl MotionSceneDraft {
    pub fn for_sequence(sequence: &MotionSequence) -> Self {
        let palette = &catalog().palettes[0];
        Self {
            values: default_values(&sequence.key, &sequence.family),
            duration: sequence.duration.clamp(1.0, 8.0),
            style_variant: 1,
            palette_index: 0,
            font: catalog().fonts[0].clone(),
            background_mode: "gradient".to_owned(),
            background_color: palette.background.clone(),
            accent_color: palette.colors[0].clone(),
            secondary_color: palette.colors[3].clone(),
            animation_mode: "smooth".to_owned(),
            intensity: 72,
            transparent: false,
            image: None,
            video: None,
            audio: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSnapshot {
    pub schema_version: u32,
    pub project_id: String,
    pub selected_key: String,
    pub montage: Vec<String>,
    pub format: String,
    pub active_view: String,
    pub drafts: BTreeMap<String, MotionSceneDraft>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct WebMotionExport {
    format: String,
    sequence: WebMotionSequence,
    visual: WebMotionVisual,
    #[serde(default)]
    montage: Vec<MotionSequence>,
    #[serde(default)]
    project_name: String,
    #[serde(default)]
    video_file: Option<String>,
    #[serde(default)]
    audio_file: Option<String>,
    #[serde(default)]
    exported_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct WebMotionSequence {
    key: String,
    #[serde(rename = "title", default)]
    _title: String,
    #[serde(rename = "family", default)]
    _family: String,
    #[serde(rename = "description", default)]
    _description: String,
    #[serde(default)]
    values: BTreeMap<String, String>,
    duration: f32,
    #[serde(default = "default_style_variant")]
    style_variant: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct WebMotionVisual {
    palette: String,
    font: String,
    background_mode: String,
    background_color: String,
    accent_color: String,
    secondary_color: String,
    animation_mode: String,
    intensity: u8,
    transparent: bool,
}

fn default_style_variant() -> u8 {
    1
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionExportRequest {
    pub schema_version: u32,
    pub project_id: String,
    pub expected_revision: i64,
    pub snapshot: MotionSnapshot,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotionSequenceRenderRequest {
    pub format: String,
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub expected_revision: i64,
    pub snapshot: MotionSnapshot,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionWebmOutput {
    pub format: String,
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub expected_revision: i64,
    pub scene_keys: Vec<String>,
    pub file_name: String,
    pub file_path: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub request_sha256: String,
    pub snapshot_sha256: String,
    pub width: u64,
    pub height: u64,
    pub fps: u64,
    pub frame_count: u64,
    pub duration_seconds: f64,
    pub started_at: String,
    pub completed_at: String,
    pub output_directory: String,
    pub resources: MotionResourceLease,
    pub estimated_disk: MotionDiskEstimate,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MotionResourceLease {
    pub profile: String,
    #[serde(rename = "memoryMiB")]
    pub memory_mib: u64,
    pub cpu_threads: u64,
    pub locks: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MotionDiskEstimate {
    pub available_mib: u64,
    pub required_free_mib: u64,
    pub estimate: bool,
}

pub struct SavedOutputs {
    pub operation: OperationRecord,
    pub artifact: ArtifactRecord,
    pub result_dir: PathBuf,
}

pub fn read_sequence_render_request(
    path: &str,
) -> Result<(MotionSequenceRenderRequest, String), String> {
    let path = Path::new(path);
    let file_metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("Impossible de contrôler la demande Motion WebM : {error}"))?;
    if file_metadata.file_type().is_symlink()
        || !file_metadata.is_file()
        || file_metadata.len() > 4 * 1024 * 1024
    {
        return Err(
            "La demande Motion WebM doit être un fichier ordinaire de 4 Mio maximum.".to_owned(),
        );
    }
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); la demande Motion WebM est refusée.".to_owned())?;
    let request_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("agent-inputs");
    let root_metadata = std::fs::symlink_metadata(&request_root)
        .map_err(|error| format!("Dossier agent-inputs Motion inaccessible : {error}"))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err("agent-inputs Motion doit être un dossier local ordinaire.".to_owned());
    }
    let canonical_root = request_root
        .canonicalize()
        .map_err(|error| format!("Impossible de contrôler agent-inputs Motion : {error}"))?;
    let canonical_path = path
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre la demande Motion WebM : {error}"))?;
    if canonical_path.parent() != Some(canonical_root.as_path())
        || path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| !name.starts_with("motion-sequence-") || !name.ends_with(".json"))
    {
        return Err("La demande Motion WebM doit être un JSON direct de agent-inputs.".to_owned());
    }
    let raw = std::fs::read(path)
        .map_err(|error| format!("Impossible de lire la demande Motion WebM : {error}"))?;
    let request_sha256 = format!("{:x}", sha2::Sha256::digest(&raw));
    let request: MotionSequenceRenderRequest = serde_json::from_slice(&raw)
        .map_err(|error| format!("Demande Motion WebM invalide : {error}"))?;
    validate_sequence_render_request(&request)?;
    Ok((request, request_sha256))
}

pub fn validate_sequence_render_request(
    request: &MotionSequenceRenderRequest,
) -> Result<NativeProjectSummary, String> {
    if request.format != "track-content-motion-sequence-render-v1" || request.schema_version != 1 {
        return Err("Format ou version de demande Motion WebM inconnus.".to_owned());
    }
    let parsed_id = uuid::Uuid::parse_str(&request.request_id)
        .map_err(|_| "request_id Motion doit être un UUID v4.".to_owned())?;
    if parsed_id.get_version_num() != 4
        || request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.expected_revision < 0
    {
        return Err("Identité ou révision de demande Motion WebM invalide.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| {
            format!(
                "Le projet natif {} n’existe pas ou est archivé.",
                request.project_id
            )
        })?;
    if project.current_revision != request.expected_revision {
        return Err(format!(
            "Révision Motion WebM périmée : attendue {}, actuelle {}.",
            request.expected_revision, project.current_revision
        ));
    }
    request.snapshot.validate(&request.project_id)?;
    verify_snapshot_assets(&request.snapshot)?;
    Ok(project)
}

pub fn read_export_request(path: &str) -> Result<MotionExportRequest, String> {
    let path = Path::new(path);
    let metadata = std::fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire la demande Motion {} : {error}",
            path.display()
        )
    })?;
    if !metadata.is_file() || metadata.len() > 4 * 1024 * 1024 {
        return Err(
            "La demande Motion doit être un fichier JSON inférieur ou égal à 4 Mio.".to_owned(),
        );
    }
    let raw = std::fs::read(path)
        .map_err(|error| format!("Impossible d’ouvrir la demande Motion : {error}"))?;
    let request: MotionExportRequest = serde_json::from_slice(&raw)
        .map_err(|error| format!("Demande Motion JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version Motion doit être égal à 1.".to_owned());
    }
    validate_export_request(&request)?;
    Ok(request)
}

pub fn validate_export_request(
    request: &MotionExportRequest,
) -> Result<NativeProjectSummary, String> {
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    if project.current_revision != request.expected_revision {
        return Err(format!(
            "Révision Motion périmée : attendue {}, actuelle {}. Rechargez le projet avant l’export.",
            request.expected_revision, project.current_revision
        ));
    }
    request.snapshot.validate(&request.project_id)?;
    verify_snapshot_assets(&request.snapshot)?;
    Ok(project)
}

pub fn save_outputs(request: &MotionExportRequest) -> Result<SavedOutputs, String> {
    let project = validate_export_request(request)?;
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible d’enregistrer les résultats Motion.".to_owned()
        })?;
    let project_hash = format!("{:x}", sha2::Sha256::digest(request.project_id.as_bytes()));
    let operation_id = format!("motion-export-{}", uuid::Uuid::new_v4().simple());
    let result_dir = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("motion")
        .join(&project_hash[..24])
        .join(&operation_id);
    std::fs::create_dir_all(&result_dir)
        .map_err(|error| format!("Impossible de préparer les résultats Motion : {error}"))?;
    let bytes = serde_json::to_vec_pretty(&request.snapshot)
        .map_err(|error| format!("Configuration Motion invalide : {error}"))?;
    let path = result_dir.join("motion-studio-projet.json");
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| file.write_all(&bytes).and_then(|_| file.sync_all()))
        .map_err(|error| {
            format!(
                "Impossible d’écrire la configuration Motion dans {} : {error}",
                path.display()
            )
        })?;
    let digest = format!("{:x}", sha2::Sha256::digest(&bytes));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let selected = request
        .snapshot
        .selected_sequence()
        .map(|sequence| sequence.title.as_str())
        .unwrap_or("aucune séquence");
    let artifact = ArtifactRecord {
        artifact_id: format!("{operation_id}-configuration"),
        project_id: request.project_id.clone(),
        tool_id: "motion".to_owned(),
        kind: "configuration".to_owned(),
        name: "motion-studio-projet.json".to_owned(),
        mime_type: "application/json".to_owned(),
        storage_ref: path.display().to_string(),
        sha256: digest.clone(),
        prompt: None,
        metadata: json!({"schemaVersion":request.snapshot.schema_version,"format":request.snapshot.format,"sceneCount":request.snapshot.montage.len(),"expectedRevision":request.expected_revision}),
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = OperationRecord {
        operation_id,
        project_id: request.project_id.clone(),
        draft_id: project.draft_id.clone(),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action":"export-configuration","format":request.snapshot.format,"selectedKey":request.snapshot.selected_key,"sceneCount":request.snapshot.montage.len()}),
        inputs: json!({"projectId":request.project_id,"expectedRevision":request.expected_revision,"selectedSequence":selected}),
        outputs: json!({"artifactId":artifact.artifact_id,"storageRef":path.display().to_string(),"sha256":digest}),
        error: None,
        created_at_ms: now,
        started_at_ms: Some(now),
        completed_at_ms: Some(now),
        duration_ms: Some(0),
    };
    Database::open()?.save_operation_and_artifact(&operation, &artifact)
        .map_err(|error| format!("Le fichier Motion est conservé dans {}, mais son enregistrement SQLite a échoué : {error}", result_dir.display()))?;
    Ok(SavedOutputs {
        operation,
        artifact,
        result_dir,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn save_sequence_render_receipt(
    request: &MotionSequenceRenderRequest,
    request_sha256: &str,
    preflight: &Value,
    output_value: &Value,
    expected_resources: &Value,
    run_id: &str,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
) -> Result<SavedOutputs, String> {
    if run_id.is_empty()
        || run_id.len() > 150
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err("Identifiant d’exécution Motion WebM invalide.".to_owned());
    }
    let project = validate_sequence_render_request(request)?;
    let output: MotionWebmOutput = serde_json::from_value(output_value.clone())
        .map_err(|error| format!("Reçu Motion WebM invalide : {error}"))?;
    let file_path = validate_webm_file(
        &output,
        request,
        request_sha256,
        preflight,
        expected_resources,
    )?;
    let created_at = started_at_ms
        .or(completed_at_ms)
        .unwrap_or_else(unix_time_ms);
    let operation_id = format!("motion-sequence-render-{run_id}");
    let artifact_id = format!("{operation_id}-webm");
    let path_text = file_path.display().to_string();
    let artifact = ArtifactRecord {
        artifact_id: artifact_id.clone(),
        project_id: request.project_id.clone(),
        tool_id: "motion".to_owned(),
        kind: "render".to_owned(),
        name: output.file_name.clone(),
        mime_type: "video/webm".to_owned(),
        storage_ref: path_text.clone(),
        sha256: output.sha256.to_ascii_lowercase(),
        prompt: None,
        metadata: json!({
            "requestId": request.request_id,
            "expectedRevision": request.expected_revision,
            "sceneKeys": output.scene_keys,
            "snapshotSha256": output.snapshot_sha256.to_ascii_lowercase(),
            "width": output.width,
            "height": output.height,
            "fps": output.fps,
            "frameCount": output.frame_count,
            "durationSeconds": output.duration_seconds,
            "resources": output.resources.clone(),
            "estimatedDisk": output.estimated_disk.clone(),
        }),
        created_at_ms: created_at,
        updated_at_ms: completed_at_ms.unwrap_or(created_at),
    };
    let operation = OperationRecord {
        operation_id,
        project_id: request.project_id.clone(),
        draft_id: project.draft_id.clone(),
        tool_id: "motion".to_owned(),
        status: "completed".to_owned(),
        settings: json!({
            "action": "render-sequences-webm",
            "format": request.snapshot.format,
            "sceneKeys": output.scene_keys,
            "width": output.width,
            "height": output.height,
            "fps": output.fps,
            "frameCount": output.frame_count,
            "durationSeconds": output.duration_seconds,
            "resources": output.resources.clone(),
            "estimatedDisk": output.estimated_disk.clone(),
        }),
        inputs: json!({
            "requestId": request.request_id,
            "expectedRevision": request.expected_revision,
            "requestSha256": request_sha256.to_ascii_lowercase(),
            "snapshotSha256": output.snapshot_sha256.to_ascii_lowercase(),
        }),
        outputs: json!({
            "artifactId": artifact_id,
            "storageRef": path_text,
            "sha256": output.sha256.to_ascii_lowercase(),
            "mimeType": "video/webm",
            "sizeBytes": output.size_bytes,
        }),
        error: None,
        created_at_ms: created_at,
        started_at_ms,
        completed_at_ms,
        duration_ms: started_at_ms
            .zip(completed_at_ms)
            .map(|(start, end)| end.saturating_sub(start).max(0)),
    };
    let mut database = Database::open()?;
    database
        .save_operation_and_artifact_at_revision(&operation, &artifact, request.expected_revision)
        .map_err(|error| {
            format!(
                "Le WebM validé est conservé dans {}, mais son enregistrement SQLite a échoué : {error}",
                file_path.display()
            )
        })?;
    let result_dir = file_path
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Le WebM Motion n’a pas de dossier parent.".to_owned())?;
    Ok(SavedOutputs {
        operation,
        artifact,
        result_dir,
    })
}

fn validate_webm_file(
    output: &MotionWebmOutput,
    request: &MotionSequenceRenderRequest,
    request_sha256: &str,
    preflight: &Value,
    expected_resources: &Value,
) -> Result<PathBuf, String> {
    if output.format != "track-content-motion-sequence-render-v1"
        || output.schema_version != 1
        || output.request_id != request.request_id
        || output.project_id != request.project_id
        || output.expected_revision != request.expected_revision
        || output.mime_type != "video/webm"
        || output.size_bytes == 0
        || output.fps != 30
        || output.width == 0
        || output.height == 0
        || output.frame_count == 0
        || !output.duration_seconds.is_finite()
        || output.duration_seconds <= 0.0
        || output.started_at.is_empty()
        || output.completed_at.is_empty()
    {
        return Err("Le reçu WebM ne correspond pas à la demande Motion active.".to_owned());
    }
    let approved_snapshot_sha = preflight
        .get("snapshot_sha256")
        .and_then(Value::as_str)
        .filter(|value| valid_sha256(value))
        .ok_or_else(|| {
            "Le précontrôle Motion ne contient pas l’empreinte du brouillon.".to_owned()
        })?;
    validate_sequence_preflight(request, request_sha256, preflight)?;
    if !output.request_sha256.eq_ignore_ascii_case(request_sha256)
        || !output
            .snapshot_sha256
            .eq_ignore_ascii_case(approved_snapshot_sha)
        || !valid_sha256(&output.sha256)
    {
        return Err(
            "Le reçu Motion ne correspond pas aux empreintes du précontrôle approuvé.".to_owned(),
        );
    }
    validate_motion_resource_lease(&output.resources, expected_resources)?;
    let approved_disk: MotionDiskEstimate =
        serde_json::from_value(preflight.get("disk").cloned().ok_or_else(|| {
            "Le précontrôle Motion ne contient pas l’estimation disque.".to_owned()
        })?)
        .map_err(|error| format!("Estimation disque du précontrôle Motion invalide : {error}"))?;
    validate_motion_disk_receipt(&output.estimated_disk, &approved_disk)?;
    let expected_scenes = if request.snapshot.active_view == "montage" {
        request.snapshot.montage.clone()
    } else {
        vec![request.snapshot.selected_key.clone()]
    };
    if output.scene_keys != expected_scenes {
        return Err(
            "Les séquences rendues ne correspondent pas au brouillon Motion précontrôlé."
                .to_owned(),
        );
    }
    for key in ["width", "height", "fps", "frame_count"] {
        let expected = preflight
            .get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("Le précontrôle Motion ne contient pas {key}."))?;
        let actual = match key {
            "width" => output.width,
            "height" => output.height,
            "fps" => output.fps,
            _ => output.frame_count,
        };
        if actual != expected {
            return Err(format!(
                "La propriété {key} du WebM diffère du précontrôle."
            ));
        }
    }
    let expected_duration = preflight
        .get("duration_seconds")
        .and_then(Value::as_f64)
        .ok_or_else(|| "Le précontrôle Motion ne contient pas la durée.".to_owned())?;
    if !expected_duration.is_finite()
        || (output.duration_seconds - expected_duration).abs() > 1.0 / output.fps as f64
    {
        return Err("La durée du WebM diffère du précontrôle Motion.".to_owned());
    }
    let expected_name = format!(
        "motion-studio-{}.webm",
        if request.snapshot.active_view == "montage" {
            "montage"
        } else {
            request.snapshot.selected_key.as_str()
        }
    );
    if output.file_name != expected_name
        || output.file_path.is_empty()
        || output.output_directory.is_empty()
    {
        return Err("Nom ou destination du WebM Motion non autorisé.".to_owned());
    }

    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data.join("TrackContent").join("Desktop");
    let canonical_desktop = desktop_root
        .canonicalize()
        .map_err(|error| format!("Bibliothèque Desktop inaccessible : {error}"))?;
    let project_hash = format!("{:x}", sha2::Sha256::digest(request.project_id.as_bytes()));
    let expected_directory = desktop_root
        .join("artifacts")
        .join("motion-sequence-renders")
        .join(&project_hash[..24])
        .join(format!("render-{}", request.request_id));
    let directory_metadata = std::fs::symlink_metadata(&expected_directory)
        .map_err(|error| format!("Dossier du WebM Motion introuvable : {error}"))?;
    if directory_metadata.file_type().is_symlink() || !directory_metadata.is_dir() {
        return Err("Le dossier du WebM Motion doit être un dossier ordinaire.".to_owned());
    }
    let canonical_directory = expected_directory
        .canonicalize()
        .map_err(|error| format!("Impossible de contrôler le dossier du WebM : {error}"))?;
    if !canonical_directory.starts_with(&canonical_desktop) {
        return Err("Le dossier du WebM Motion sort de la bibliothèque Desktop.".to_owned());
    }
    let received_directory = Path::new(&output.output_directory)
        .canonicalize()
        .map_err(|error| format!("Dossier déclaré du WebM invalide : {error}"))?;
    if received_directory != canonical_directory {
        return Err("La destination du WebM diffère du dossier dérivé de la demande.".to_owned());
    }
    let received_path = Path::new(&output.file_path);
    if !received_path.is_absolute()
        || received_path.file_name().and_then(|name| name.to_str()) != Some(expected_name.as_str())
    {
        return Err("Le chemin déclaré du WebM ne correspond pas à son nom.".to_owned());
    }
    let file_metadata = std::fs::symlink_metadata(received_path)
        .map_err(|error| format!("WebM Motion absent : {error}"))?;
    if file_metadata.file_type().is_symlink()
        || !file_metadata.is_file()
        || file_metadata.len() != output.size_bytes
    {
        return Err(
            "Le fichier WebM Motion est un lien, a changé de taille ou n’est pas ordinaire."
                .to_owned(),
        );
    }
    let canonical_file = received_path
        .canonicalize()
        .map_err(|error| format!("Impossible de vérifier le chemin du WebM : {error}"))?;
    if canonical_file.parent() != Some(canonical_directory.as_path())
        || !canonical_file.starts_with(&canonical_desktop)
    {
        return Err("Le fichier WebM Motion se trouve hors de sa destination Desktop.".to_owned());
    }
    let mut file = std::fs::File::open(&canonical_file)
        .map_err(|error| format!("Impossible de vérifier le WebM Motion : {error}"))?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture du WebM Motion échouée : {error}"))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    let actual_sha = format!("{:x}", hasher.finalize());
    if !actual_sha.eq_ignore_ascii_case(&output.sha256) {
        return Err("Le SHA-256 du WebM Motion ne correspond pas au reçu.".to_owned());
    }
    Ok(canonical_file)
}

pub fn validate_sequence_preflight(
    request: &MotionSequenceRenderRequest,
    request_sha256: &str,
    preflight: &Value,
) -> Result<(), String> {
    if preflight.get("format").and_then(Value::as_str)
        != Some("track-content-motion-sequence-preflight-v1")
        || preflight.get("schema_version").and_then(Value::as_u64) != Some(1)
        || preflight.get("ready").and_then(Value::as_bool) != Some(true)
        || preflight.get("request_id").and_then(Value::as_str) != Some(request.request_id.as_str())
        || preflight.get("project_id").and_then(Value::as_str) != Some(request.project_id.as_str())
        || preflight.get("expected_revision").and_then(Value::as_i64)
            != Some(request.expected_revision)
    {
        return Err(
            "Le précontrôle Motion ne correspond pas à la demande, au projet ou à la révision."
                .to_owned(),
        );
    }
    let disk: MotionDiskEstimate =
        serde_json::from_value(preflight.get("disk").cloned().ok_or_else(|| {
            "Le précontrôle Motion ne contient pas l’estimation disque.".to_owned()
        })?)
        .map_err(|error| format!("Estimation disque du précontrôle Motion invalide : {error}"))?;
    validate_motion_disk_estimate(&disk, "précontrôle Motion")?;
    let approved_request_sha = preflight
        .get("request_sha256")
        .and_then(Value::as_str)
        .filter(|value| valid_sha256(value))
        .ok_or_else(|| {
            "Le précontrôle Motion ne contient pas l’empreinte de la demande.".to_owned()
        })?;
    let snapshot_sha = preflight
        .get("snapshot_sha256")
        .and_then(Value::as_str)
        .filter(|value| valid_sha256(value))
        .ok_or_else(|| {
            "Le précontrôle Motion ne contient pas l’empreinte du brouillon.".to_owned()
        })?;
    if !valid_sha256(request_sha256) || !approved_request_sha.eq_ignore_ascii_case(request_sha256) {
        return Err("Le fichier de demande Motion a changé depuis son précontrôle.".to_owned());
    }
    let expected_scenes = if request.snapshot.active_view == "montage" {
        request.snapshot.montage.clone()
    } else {
        vec![request.snapshot.selected_key.clone()]
    };
    let scenes: Vec<String> = serde_json::from_value(
        preflight
            .get("scene_keys")
            .cloned()
            .ok_or_else(|| "Le précontrôle Motion ne liste aucune séquence.".to_owned())?,
    )
    .map_err(|error| format!("Liste de séquences du précontrôle Motion invalide : {error}"))?;
    if scenes != expected_scenes {
        return Err(
            "Les séquences du précontrôle ne correspondent pas au brouillon Motion.".to_owned(),
        );
    }
    let width = preflight.get("width").and_then(Value::as_u64).unwrap_or(0);
    let height = preflight.get("height").and_then(Value::as_u64).unwrap_or(0);
    let fps = preflight.get("fps").and_then(Value::as_u64).unwrap_or(0);
    let frame_count = preflight
        .get("frame_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let duration = preflight
        .get("duration_seconds")
        .and_then(Value::as_f64)
        .unwrap_or(f64::NAN);
    let expected_dimensions = match request.snapshot.format.as_str() {
        "16:9" => (1280, 720),
        "1:1" => (720, 720),
        "9:16" => (720, 1280),
        _ => return Err("Format du précontrôle Motion inconnu.".to_owned()),
    };
    if (width, height) != expected_dimensions
        || fps != 30
        || frame_count == 0
        || !duration.is_finite()
        || duration <= 0.0
        || duration > 800.0
        || (duration * fps as f64 - frame_count as f64).abs() > 1.0
    {
        return Err(
            "Dimensions, cadence, durée ou nombre d’images du précontrôle Motion incohérents."
                .to_owned(),
        );
    }
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let project_hash = format!("{:x}", sha2::Sha256::digest(request.project_id.as_bytes()));
    let expected_directory = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("artifacts")
        .join("motion-sequence-renders")
        .join(&project_hash[..24])
        .join(format!("render-{}", request.request_id));
    let declared_directory = preflight
        .get("output_directory")
        .and_then(Value::as_str)
        .ok_or_else(|| "Destination absente du précontrôle Motion.".to_owned())?;
    if Path::new(declared_directory) != expected_directory {
        return Err(
            "La destination du précontrôle ne correspond pas au projet et à la demande.".to_owned(),
        );
    }
    let _ = snapshot_sha;
    Ok(())
}

fn validate_motion_resource_lease(
    received: &MotionResourceLease,
    expected_value: &Value,
) -> Result<(), String> {
    let expected: MotionResourceLease = serde_json::from_value(expected_value.clone())
        .map_err(|error| format!("Plan de ressources Desktop invalide : {error}"))?;
    validate_motion_resource_shape(received, "reçu du renderer")?;
    validate_motion_resource_shape(&expected, "plan Desktop")?;
    if received != &expected {
        return Err(
            "Le bail de ressources du reçu Motion diffère du plan enregistré par Desktop."
                .to_owned(),
        );
    }
    Ok(())
}

fn validate_motion_resource_shape(
    resources: &MotionResourceLease,
    label: &str,
) -> Result<(), String> {
    let has_duplicate_locks = resources
        .locks
        .iter()
        .enumerate()
        .any(|(index, lock)| resources.locks[..index].contains(lock));
    if resources.profile != "render"
        || resources.memory_mib == 0
        || resources.cpu_threads == 0
        || !resources.locks.iter().any(|lock| lock == "heavy-render")
        || resources
            .locks
            .iter()
            .any(|lock| lock.trim().is_empty() || lock.contains('\r') || lock.contains('\n'))
        || has_duplicate_locks
    {
        return Err(format!(
            "Le {label} doit déclarer un profil render, des budgets positifs et le verrou heavy-render."
        ));
    }
    Ok(())
}

fn validate_motion_disk_estimate(disk: &MotionDiskEstimate, label: &str) -> Result<(), String> {
    if !disk.estimate || disk.required_free_mib == 0 || disk.available_mib < disk.required_free_mib
    {
        return Err(format!(
            "L’estimation disque du {label} est absente, non valide ou insuffisante."
        ));
    }
    Ok(())
}

fn validate_motion_disk_receipt(
    received: &MotionDiskEstimate,
    approved: &MotionDiskEstimate,
) -> Result<(), String> {
    validate_motion_disk_estimate(approved, "précontrôle Motion")?;
    validate_motion_disk_estimate(received, "reçu WebM")?;
    if received.required_free_mib != approved.required_free_mib {
        return Err(
            "L’espace disque requis par le reçu diffère du précontrôle Motion approuvé.".to_owned(),
        );
    }
    Ok(())
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn unix_time_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

fn verify_snapshot_assets(snapshot: &MotionSnapshot) -> Result<(), String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(PathBuf::from)
        .ok_or_else(|| "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).".to_owned())?;
    let desktop_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .canonicalize()
        .map_err(|error| {
            format!("Dossier Desktop introuvable pour contrôler les médias Motion : {error}")
        })?;
    for draft in snapshot.drafts.values() {
        for asset in [&draft.image, &draft.video, &draft.audio]
            .into_iter()
            .flatten()
        {
            let candidate = desktop_root.join(&asset.storage_ref);
            let metadata = std::fs::symlink_metadata(&candidate)
                .map_err(|error| format!("Média Motion {} introuvable : {error}", asset.name))?;
            if metadata.file_type().is_symlink()
                || !metadata.is_file()
                || metadata.len() != asset.size_bytes
            {
                return Err(format!(
                    "Média Motion {} absent, remplacé ou de taille différente.",
                    asset.name
                ));
            }
            let canonical = candidate
                .canonicalize()
                .map_err(|error| format!("Média Motion {} illisible : {error}", asset.name))?;
            if !canonical.starts_with(&desktop_root) {
                return Err(format!(
                    "Média Motion {} se trouve hors de Desktop.",
                    asset.name
                ));
            }
            let mut file = std::fs::File::open(canonical).map_err(|error| {
                format!(
                    "Impossible de vérifier le média Motion {} : {error}",
                    asset.name
                )
            })?;
            let mut hash = sha2::Sha256::new();
            let mut buffer = [0u8; 1024 * 1024];
            loop {
                let read = file.read(&mut buffer).map_err(|error| {
                    format!(
                        "Lecture de vérification du média Motion {} échouée : {error}",
                        asset.name
                    )
                })?;
                if read == 0 {
                    break;
                }
                hash.update(&buffer[..read]);
            }
            if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&asset.sha256) {
                return Err(format!(
                    "L’empreinte du média Motion {} ne correspond plus au brouillon.",
                    asset.name
                ));
            }
        }
    }
    Ok(())
}

pub fn import_configuration(
    raw: &[u8],
    project_id: &str,
) -> Result<(MotionSnapshot, bool), String> {
    if let Ok(snapshot) = serde_json::from_slice::<MotionSnapshot>(raw) {
        snapshot.validate(project_id)?;
        return Ok((snapshot, false));
    }
    let legacy: WebMotionExport = serde_json::from_slice(raw).map_err(|error| {
        format!("Configuration Motion native ou export web incompatible : {error}")
    })?;
    let mut snapshot = MotionSnapshot::empty(project_id);
    snapshot.format = legacy.format;
    snapshot.select(&legacy.sequence.key)?;
    let draft = snapshot
        .selected_draft_mut()
        .expect("selected web sequence draft was created");
    draft.values = legacy.sequence.values;
    draft.duration = legacy.sequence.duration;
    draft.style_variant = legacy.sequence.style_variant;
    draft.palette_index = catalog()
        .palettes
        .iter()
        .position(|palette| palette.name == legacy.visual.palette)
        .ok_or_else(|| {
            "La palette de cet export web n’existe plus dans le catalogue Motion.".to_owned()
        })?;
    draft.font = legacy.visual.font;
    draft.background_mode = legacy.visual.background_mode;
    draft.background_color = legacy.visual.background_color;
    draft.accent_color = legacy.visual.accent_color;
    draft.secondary_color = legacy.visual.secondary_color;
    draft.animation_mode = legacy.visual.animation_mode;
    draft.intensity = legacy.visual.intensity;
    draft.transparent = legacy.visual.transparent;
    for sequence in legacy.montage {
        if !snapshot.montage.contains(&sequence.key) {
            snapshot.montage.push(sequence.key);
        }
    }
    snapshot.validate(project_id)?;
    let needs_media_relink = legacy.video_file.is_some() || legacy.audio_file.is_some();
    let _export_metadata = (legacy.project_name, legacy.exported_at);
    Ok((snapshot, needs_media_relink))
}

impl MotionSnapshot {
    pub fn empty(project_id: &str) -> Self {
        Self {
            schema_version: 1,
            project_id: project_id.to_owned(),
            selected_key: String::new(),
            montage: Vec::new(),
            format: "9:16".to_owned(),
            active_view: "editor".to_owned(),
            drafts: BTreeMap::new(),
        }
    }

    pub fn select(&mut self, key: &str) -> Result<(), String> {
        let sequence = sequence(key).ok_or_else(|| format!("Séquence Motion inconnue : {key}"))?;
        self.drafts
            .entry(key.to_owned())
            .or_insert_with(|| MotionSceneDraft::for_sequence(sequence));
        self.selected_key = key.to_owned();
        Ok(())
    }

    pub fn selected_sequence(&self) -> Option<&MotionSequence> {
        sequence(&self.selected_key)
    }

    pub fn selected_draft(&self) -> Option<&MotionSceneDraft> {
        self.drafts.get(&self.selected_key)
    }

    pub fn selected_draft_mut(&mut self) -> Option<&mut MotionSceneDraft> {
        self.drafts.get_mut(&self.selected_key)
    }

    pub fn validate(&self, expected_project_id: &str) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("La configuration Motion doit utiliser schema_version 1.".to_owned());
        }
        if self.project_id != expected_project_id {
            return Err(
                "Le projectId de la configuration Motion ne correspond pas au projet actif."
                    .to_owned(),
            );
        }
        if self.selected_key.is_empty() {
            return Err(
                "Choisissez une séquence Motion avant de valider ou d’exporter la configuration."
                    .to_owned(),
            );
        }
        if sequence(&self.selected_key).is_none() {
            return Err(
                "La séquence sélectionnée n’existe pas dans le catalogue Motion.".to_owned(),
            );
        }
        if !catalog().formats.iter().any(|value| value == &self.format) {
            return Err("Format Motion inconnu.".to_owned());
        }
        if !matches!(self.active_view.as_str(), "editor" | "montage") {
            return Err("Vue Motion inconnue.".to_owned());
        }
        if self.montage.len() > 100 {
            return Err("Le montage Motion dépasse 100 scènes.".to_owned());
        }
        if self.montage.iter().any(|key| sequence(key).is_none()) {
            return Err("Le montage Motion contient une séquence inconnue.".to_owned());
        }
        for (key, draft) in &self.drafts {
            if sequence(key).is_none() {
                return Err(format!(
                    "Le brouillon Motion {key} ne figure pas dans le catalogue."
                ));
            }
            validate_draft(key, draft)?;
            for asset in [&draft.image, &draft.video, &draft.audio]
                .into_iter()
                .flatten()
            {
                validate_asset(asset, expected_project_id)?;
            }
        }
        Ok(())
    }
}

pub fn sequence(key: &str) -> Option<&'static MotionSequence> {
    catalog().sequences.iter().find(|item| item.key == key)
}

pub fn sequence_fields(key: &str) -> Vec<(&'static str, &'static str, bool)> {
    let mut fields = vec![
        ("eyebrow", "Surtitre", false),
        ("headline", "Titre principal", false),
        ("support", "Sous-titre", false),
    ];
    if key == "house-5s-pro" {
        fields.extend([
            ("label", "Badge de scène", false),
            ("character", "Personnage · emoji ou nom", false),
        ]);
    }
    if matches!(
        key,
        "steps" | "steps-timeline" | "revealed-list" | "checklist" | "agenda" | "journey"
    ) {
        fields.push(("items", "Éléments · un par ligne", true));
    }
    if matches!(key, "versus" | "versus-split") {
        fields.extend([
            ("left", "Libellé gauche", false),
            ("right", "Libellé droite", false),
            ("leftValue", "Valeur gauche", false),
            ("rightValue", "Valeur droite", false),
        ]);
    }
    if matches!(
        key,
        "animated-stat"
            | "stats-chain"
            | "followers"
            | "goal"
            | "retention"
            | "countdown"
            | "suspense"
            | "drumroll"
    ) {
        fields.extend([
            ("value", "Valeur / chiffre", false),
            ("label", "Légende", false),
        ]);
    }
    if matches!(
        key,
        "lower-third"
            | "subscribe"
            | "subscribe-reminder"
            | "notification-youtube"
            | "notification-instagram"
            | "notification-tiktok"
            | "notification-x"
    ) {
        fields.extend([
            ("handle", "Nom / identifiant", false),
            ("cta", "Action", false),
        ]);
    }
    if matches!(key, "quote" | "quiz" | "audience-question" | "testimonial") {
        fields.push(("author", "Auteur / réponse", false));
    }
    fields
}

fn default_values(key: &str, family: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::from([
        (
            "eyebrow".to_owned(),
            if family == "Intros" {
                "HOOK D'OUVERTURE".to_owned()
            } else {
                family.to_uppercase()
            },
        ),
        (
            "headline".to_owned(),
            if key == "chapter" {
                "CHAPITRE 01".to_owned()
            } else if matches!(key, "countdown" | "suspense") {
                "3".to_owned()
            } else {
                "ATTENDS.".to_owned()
            },
        ),
        (
            "support".to_owned(),
            if matches!(key, "quiz" | "audience-question") {
                "Et toi, tu en penses quoi ?".to_owned()
            } else {
                "Ce que tu vas voir change tout".to_owned()
            },
        ),
        ("label".to_owned(), "Nouveau projet".to_owned()),
        (
            "value".to_owned(),
            if key == "goal" {
                "72%".to_owned()
            } else if key == "followers" {
                "12 480".to_owned()
            } else {
                "42%".to_owned()
            },
        ),
        ("items".to_owned(), "Idée\nCréation\nPublication".to_owned()),
        ("left".to_owned(), "OPTION A".to_owned()),
        ("right".to_owned(), "OPTION B".to_owned()),
        ("leftValue".to_owned(), "72%".to_owned()),
        ("rightValue".to_owned(), "28%".to_owned()),
        ("cta".to_owned(), "S'abonner".to_owned()),
        ("handle".to_owned(), "@trackcontent".to_owned()),
        ("author".to_owned(), "Kevin · créateur".to_owned()),
        ("character".to_owned(), "👩".to_owned()),
    ]);
    match key {
        "house-5s-pro" => {
            values.insert("eyebrow".into(), "PROJET MAISON · 5 S".into());
            values.insert("headline".into(), "UNE MAISON / QUI BOUGE.".into());
            values.insert(
                "support".into(),
                "De l'idée à la visite, en un mouvement.".into(),
            );
            values.insert("label".into(), "TRAJECTOIRE 01".into());
        }
        "quote" => {
            values.insert("headline".into(), "LE BON OUTIL CHANGE TOUT.".into());
        }
        "kinetic" | "impact" | "stacked" => {
            values.insert("headline".into(), "MOTION DESIGN".into());
        }
        "typewriter" => {
            values.insert("headline".into(), "Créer plus vite.".into());
        }
        "quiz" | "audience-question" => {
            values.insert("headline".into(), "Quelle est ta réponse ?".into());
        }
        "testimonial" => {
            values.insert("headline".into(), "Une expérience fluide.".into());
        }
        "split-image-text" => {
            values.insert("headline".into(), "Avant de publier".into());
        }
        _ => {}
    }
    values
}

fn validate_draft(key: &str, draft: &MotionSceneDraft) -> Result<(), String> {
    if !(1.0..=8.0).contains(&draft.duration) || !draft.duration.is_finite() {
        return Err(format!("Durée invalide pour la séquence Motion {key}."));
    }
    if !(1..=6).contains(&draft.style_variant) {
        return Err(format!(
            "Variante de style invalide pour la séquence Motion {key}."
        ));
    }
    if draft.palette_index >= catalog().palettes.len() {
        return Err(format!("Palette inconnue pour la séquence Motion {key}."));
    }
    if !catalog().fonts.contains(&draft.font) {
        return Err(format!("Police inconnue pour la séquence Motion {key}."));
    }
    if !catalog().background_modes.contains(&draft.background_mode) {
        return Err(format!(
            "Mode de fond inconnu pour la séquence Motion {key}."
        ));
    }
    if !catalog().animation_modes.contains(&draft.animation_mode) {
        return Err(format!(
            "Mode de mouvement inconnu pour la séquence Motion {key}."
        ));
    }
    if !(10..=100).contains(&draft.intensity) {
        return Err(format!("Intensité invalide pour la séquence Motion {key}."));
    }
    for color in [
        &draft.background_color,
        &draft.accent_color,
        &draft.secondary_color,
    ] {
        if !valid_hex_color(color) {
            return Err(format!(
                "Une couleur Motion est invalide pour la séquence {key}."
            ));
        }
    }
    if draft
        .values
        .values()
        .any(|value| value.chars().count() > 2_000)
    {
        return Err(format!(
            "Un champ texte Motion dépasse 2 000 caractères dans {key}."
        ));
    }
    Ok(())
}

fn validate_asset(asset: &MotionAssetRef, project_id: &str) -> Result<(), String> {
    if asset.name.is_empty()
        || asset.name.len() > 240
        || asset
            .name
            .chars()
            .any(|character| matches!(character, '/' | '\\' | ':'))
    {
        return Err("Le nom d’un média Motion est invalide.".to_owned());
    }
    if asset.sha256.len() != 64
        || !asset
            .sha256
            .chars()
            .all(|character| character.is_ascii_hexdigit())
    {
        return Err(format!(
            "L’empreinte du média Motion {} est invalide.",
            asset.name
        ));
    }
    if asset.size_bytes == 0 {
        return Err(format!("Le média Motion {} est vide.", asset.name));
    }
    let project_hash = format!("{:x}", sha2::Sha256::digest(project_id.as_bytes()));
    let expected_prefix = format!("motion-media/{}/", &project_hash[..16]);
    let relative = asset.storage_ref.replace('\\', "/");
    if !relative.starts_with(&expected_prefix)
        || relative
            .split('/')
            .any(|component| component.is_empty() || component == "." || component == "..")
        || relative.starts_with('/')
        || relative.contains(':')
    {
        return Err(format!(
            "Le chemin du média Motion {} sort du dossier de ce projet.",
            asset.name
        ));
    }
    Ok(())
}

pub fn valid_hex_color(value: &str) -> bool {
    value.strip_prefix('#').is_some_and(|hex| {
        hex.len() == 6 && hex.chars().all(|character| character.is_ascii_hexdigit())
    })
}

#[derive(Default)]
pub struct Workspace {
    pub loaded_project_id: String,
    pub expected_revision: i64,
    pub snapshot: Option<MotionSnapshot>,
    pub request_path: Option<PathBuf>,
    pub request_id: String,
    pub request_sha256: String,
    pub preflight: Option<Value>,
    pub registered_run_id: String,
    pub search: String,
    pub playing_since: Option<std::time::Instant>,
    pub preview_progress: f32,
    pub pending_import: Option<MotionSnapshot>,
    pub notice: Option<String>,
    pub error: Option<String>,
    pub last_export_path: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_keeps_all_web_sequences_and_controls() {
        assert_eq!(catalog().sequences.len(), 53);
        assert_eq!(catalog().palettes.len(), 5);
        assert_eq!(catalog().fonts.len(), 6);
        assert_eq!(catalog().formats, ["16:9", "1:1", "9:16"]);
        assert_eq!(catalog().animation_modes.len(), 5);
    }

    #[test]
    fn motion_snapshots_reject_unknown_projects_options_and_templates() {
        let mut snapshot = MotionSnapshot::empty("project-a");
        snapshot.select("intro").unwrap();
        assert!(snapshot.validate("project-a").is_ok());
        assert!(snapshot.validate("project-b").is_err());
        snapshot.format = "4:3".to_owned();
        assert!(snapshot.validate("project-a").is_err());
    }

    #[test]
    fn dynamic_fields_and_defaults_match_web_templates() {
        let fields = sequence_fields("steps");
        assert!(fields.iter().any(|field| field.0 == "items" && field.2));
        let quote = sequence("quote").unwrap();
        assert_eq!(
            MotionSceneDraft::for_sequence(quote).values["headline"],
            "LE BON OUTIL CHANGE TOUT."
        );
    }

    #[test]
    fn imports_existing_web_configuration_and_preserves_project_settings() {
        let raw = r##"{"format":"9:16","projectName":"Motion Studio","sequence":{"key":"quote","title":"Citation","family":"Texte","duration":4.2,"description":"Texte","values":{"headline":"Mon idée"},"styleVariant":3},"visual":{"palette":"Aurora","font":"Sora","backgroundMode":"solid","backgroundColor":"#112233","accentColor":"#44aa88","secondaryColor":"#99ccff","animationMode":"spring","intensity":84,"transparent":false},"montage":[{"key":"quote","title":"Citation","family":"Texte","duration":4.2,"description":"Texte"}],"videoFile":null,"audioFile":null,"exportedAt":"2026-10-01T00:00:00.000Z"}"##;
        let (snapshot, needs_media_relink) =
            import_configuration(raw.as_bytes(), "project-a").unwrap();
        assert!(!needs_media_relink);
        assert_eq!(snapshot.selected_key, "quote");
        assert_eq!(snapshot.format, "9:16");
        assert_eq!(snapshot.montage, ["quote"]);
        let draft = snapshot.selected_draft().unwrap();
        assert_eq!(draft.values["headline"], "Mon idée");
        assert_eq!(draft.font, "Sora");
        assert_eq!(draft.animation_mode, "spring");
        assert!(snapshot.validate("project-a").is_ok());
    }

    #[test]
    fn motion_cli_request_is_versioned_and_closed_and_asset_paths_are_scoped() {
        let mut snapshot = MotionSnapshot::empty("project-a");
        snapshot.select("intro").unwrap();
        let mut value = json!({"schema_version":1,"project_id":"project-a","expected_revision":2,"snapshot":snapshot});
        assert!(serde_json::from_value::<MotionExportRequest>(value.clone()).is_ok());
        value["unlisted"] = json!(true);
        assert!(serde_json::from_value::<MotionExportRequest>(value).is_err());

        let mut snapshot = MotionSnapshot::empty("project-a");
        snapshot.select("intro").unwrap();
        snapshot.selected_draft_mut().unwrap().audio = Some(MotionAssetRef {
            storage_ref: "motion-media/abcd/../../outside.wav".to_owned(),
            name: "voice.wav".to_owned(),
            sha256: "a".repeat(64),
            size_bytes: 12,
        });
        assert!(
            snapshot
                .validate("project-a")
                .unwrap_err()
                .contains("sort du dossier")
        );
    }

    #[test]
    fn motion_webm_receipt_matches_the_runner_contract() {
        let hash = "a".repeat(64);
        let receipt: MotionWebmOutput = serde_json::from_value(json!({
            "format": "track-content-motion-sequence-render-v1",
            "schema_version": 1,
            "request_id": "request-a",
            "project_id": "project-a",
            "expected_revision": 2,
            "scene_keys": ["intro"],
            "file_name": "motion-studio-intro.webm",
            "file_path": "C:/TrackContent/intro.webm",
            "mime_type": "video/webm",
            "size_bytes": 1024,
            "sha256": hash,
            "request_sha256": "b".repeat(64),
            "snapshot_sha256": "c".repeat(64),
            "width": 720,
            "height": 1280,
            "fps": 30,
            "frame_count": 120,
            "duration_seconds": 4.0,
            "started_at": "2026-10-04T00:00:00.000Z",
            "completed_at": "2026-10-04T00:00:04.000Z",
            "output_directory": "C:/TrackContent",
            "resources": {
                "profile": "render",
                "memoryMiB": 4096,
                "cpuThreads": 3,
                "locks": ["heavy-render"]
            },
            "estimated_disk": {
                "available_mib": 8192,
                "required_free_mib": 1024,
                "estimate": true
            }
        }))
        .unwrap();

        assert_eq!(receipt.request_sha256, "b".repeat(64));
        assert_eq!(receipt.resources.memory_mib, 4096);
        assert_eq!(receipt.estimated_disk.required_free_mib, 1024);
    }

    #[test]
    fn motion_receipt_resources_must_match_the_registered_render_plan() {
        let expected = json!({
            "profile": "render",
            "memoryMiB": 4096,
            "cpuThreads": 3,
            "locks": ["heavy-render"]
        });
        let received: MotionResourceLease = serde_json::from_value(expected.clone()).unwrap();
        assert!(validate_motion_resource_lease(&received, &expected).is_ok());

        let insufficient = MotionResourceLease {
            memory_mib: 2048,
            ..received.clone()
        };
        assert!(validate_motion_resource_lease(&insufficient, &expected).is_err());

        let missing_lock = json!({
            "profile": "render",
            "memoryMiB": 4096,
            "cpuThreads": 3,
            "locks": []
        });
        assert!(validate_motion_resource_lease(&received, &missing_lock).is_err());
    }

    #[test]
    fn motion_disk_receipt_must_preserve_the_approved_estimate() {
        let approved = MotionDiskEstimate {
            available_mib: 4096,
            required_free_mib: 1024,
            estimate: true,
        };
        let sufficient_at_render = MotionDiskEstimate {
            available_mib: 2048,
            ..approved.clone()
        };
        assert!(validate_motion_disk_receipt(&sufficient_at_render, &approved).is_ok());

        let insufficient = MotionDiskEstimate {
            available_mib: 512,
            ..sufficient_at_render.clone()
        };
        assert!(validate_motion_disk_receipt(&insufficient, &approved).is_err());

        let changed_requirement = MotionDiskEstimate {
            required_free_mib: 2048,
            ..sufficient_at_render
        };
        assert!(validate_motion_disk_receipt(&changed_requirement, &approved).is_err());
    }
}
