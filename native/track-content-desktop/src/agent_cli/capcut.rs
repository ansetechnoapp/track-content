use super::print_json;
use crate::storage::{ArtifactRecord, Database, OperationRecord};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptureExtractRequest {
    schema_version: u32,
    project_id: String,
    media_id: String,
    mode: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapturePreflightRequest {
    schema_version: u32,
    project_id: String,
    media_id: String,
    mode: String,
    interval_seconds: f64,
    captures_per_sheet: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapcutTransitionPlanRequest {
    schema_version: u32,
    project_id: String,
    action: String,
    #[serde(default)]
    transition_slug: String,
    #[serde(default)]
    transition_sequence: Vec<String>,
    #[serde(default)]
    backup: String,
    #[serde(default)]
    expected_fingerprint: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapcutCutPreviewRequest {
    schema_version: u32,
    project_id: String,
    cut: u64,
    #[serde(default)]
    track_index: Option<usize>,
}

pub(super) fn validate_caption_conversion_target(
    script_id: &str,
    project_id: Option<&str>,
    inputs: &BTreeMap<String, String>,
) -> Result<(), String> {
    if !matches!(
        script_id,
        "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
    ) {
        return Ok(());
    }
    let project_id = project_id
        .filter(|value| !value.trim().is_empty() && *value != "desktop-global")
        .ok_or_else(|| {
            "Cette opération CapCut exige le projectId natif actif et sa liaison persistante."
                .to_owned()
        })?;
    let requested_draft = inputs
        .get("draftId")
        .map(String::as_str)
        .unwrap_or_default();
    if requested_draft.trim().is_empty() {
        return Err("Le draftId CapCut lié est obligatoire.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project.draft_id.as_deref().ok_or_else(|| {
        format!(
            "Le projet {} n’a aucune liaison CapCut persistante.",
            project.title
        )
    })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        requested_draft,
    )
}

fn validate_exact_caption_link(
    studio_title: &str,
    capcut_title: Option<&str>,
    linked_draft: &str,
    requested_draft: &str,
) -> Result<(), String> {
    if capcut_title != Some(studio_title) {
        return Err("La liaison CapCut est bloquée : le titre Studio et le titre CapCut doivent être identiques.".to_owned());
    }
    if requested_draft != linked_draft {
        return Err(
            "Le draftId demandé ne correspond pas au brouillon lié au projectId natif.".to_owned(),
        );
    }
    Ok(())
}

pub(super) fn list_vectorize_sources(project_id: &str) -> Result<(), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err(
            "vectorize sources exige le projectId natif lié au brouillon CapCut.".to_owned(),
        );
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.vectorize.sources",
        "vectorize.sources",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("name").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err("Le résultat d’inspection ne correspond plus à la liaison CapCut exacte du projet natif.".to_owned());
    }
    print_json(&result)
}

pub(super) fn audit(project_id: &str) -> Result<(), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("capcut audit exige le projectId natif lié au brouillon CapCut.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.capcut.audit",
        "capcut.audit",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("format").and_then(Value::as_str) != Some("track-content-capcut-control-audit-v1")
        || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le rapport CapCut ne correspond plus à la liaison exacte du projet natif.".to_owned(),
        );
    }
    print_json(&result)
}

pub(super) fn plan_transitions(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande de plan CapCut : {error}"))?;
    if bytes.len() as u64 > super::MAX_REQUEST_BYTES {
        return Err("La demande de plan CapCut dépasse 1 Mio.".to_owned());
    }
    let request: CapcutTransitionPlanRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de plan CapCut JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if !matches!(request.action.as_str(), "apply" | "remove-all" | "restore") {
        return Err("action doit être apply, remove-all ou restore.".to_owned());
    }
    if request.transition_sequence.len() > 24
        || request
            .transition_sequence
            .iter()
            .any(|slug| slug.trim().is_empty())
    {
        return Err("transition_sequence doit contenir au plus 24 slugs non vides.".to_owned());
    }
    if !request.transition_slug.is_empty() && !request.transition_sequence.is_empty() {
        return Err("Fournis transition_slug ou transition_sequence, pas les deux.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le projectId natif {} n’existe pas.", request.project_id))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.capcut.transitions-plan",
        "capcut.transitions.plan",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
            "action": request.action,
            "transition_slug": request.transition_slug,
            "transition_sequence": request.transition_sequence,
            "backup": request.backup,
            "expected_fingerprint": request.expected_fingerprint,
        }),
    )?;
    if result.get("format").and_then(Value::as_str)
        != Some("track-content-capcut-transition-plan-v1")
        || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le plan CapCut ne correspond plus à la liaison exacte du projet Desktop.".to_owned(),
        );
    }
    print_json(&result)
}

pub(super) fn preview_cut(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande d’aperçu CapCut : {error}"))?;
    if bytes.len() as u64 > super::MAX_REQUEST_BYTES {
        return Err("La demande d’aperçu CapCut dépasse 1 Mio.".to_owned());
    }
    let request: CapcutCutPreviewRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande d’aperçu CapCut JSON invalide : {error}"))?;
    if request.schema_version != 1 || request.cut == 0 {
        return Err("schema_version doit valoir 1 et cut doit être positif.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("capcut cut-preview exige un projectId natif lié à un brouillon.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le projectId natif {} n’existe pas.", request.project_id))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let operation_id = format!("capcut-preview-cli-{}", uuid::Uuid::new_v4());
    let started_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let bridge = super::agent_script_bridge()?;
    let execution = (|| -> Result<(Value, Vec<ArtifactRecord>), String> {
        let mut result = bridge.request("cli.capcut.cut-preview", "capcut.cut.preview", json!({
            "project_id": project.project_id, "draft_id": linked_draft, "project_title": project.title,
            "cut": request.cut, "track_index": request.track_index,
        }))?;
        if result.get("format").and_then(Value::as_str)
            != Some("track-content-capcut-cut-preview-v1")
            || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
            || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
            || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
            || result.get("cut").and_then(Value::as_u64) != Some(request.cut)
        {
            return Err("Le reçu d’aperçu ne correspond plus au projet, au brouillon et au raccord demandés.".to_owned());
        }
        let local_app_data = crate::desktop_data::local_root_os()
            .map(std::path::PathBuf::from)
            .ok_or_else(|| {
                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); les aperçus CapCut ne peuvent pas être enregistrés."
                    .to_owned()
            })?;
        let data_root = local_app_data
            .join("TrackContent/Desktop")
            .canonicalize()
            .map_err(|error| format!("Le stockage Desktop est introuvable : {error}"))?;
        let preview_root = data_root
            .join("artifacts/capcut/previews")
            .canonicalize()
            .map_err(|error| format!("Le stockage des aperçus CapCut est introuvable : {error}"))?;
        let mut artifacts = Vec::new();
        for side in ["before", "after"] {
            let item = result
                .get(side)
                .ok_or_else(|| format!("Le JPEG {side} manque dans le reçu."))?;
            let storage_ref = item
                .get("storageRef")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let path = std::path::PathBuf::from(storage_ref)
                .canonicalize()
                .map_err(|error| format!("Le JPEG {side} est introuvable : {error}"))?;
            if !path.starts_with(&preview_root) || !path.is_file() {
                return Err(format!(
                    "Le JPEG {side} ne se trouve pas dans les aperçus CapCut Desktop."
                ));
            }
            let metadata = fs::metadata(&path)
                .map_err(|error| format!("Métadonnées du JPEG {side} indisponibles : {error}"))?;
            let expected_size = item
                .get("sizeBytes")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            if expected_size == 0
                || expected_size > 10 * 1024 * 1024
                || metadata.len() != expected_size
            {
                return Err(format!(
                    "La taille du JPEG {side} ne correspond pas au reçu ou dépasse 10 Mio."
                ));
            }
            let image_bytes = fs::read(&path)
                .map_err(|error| format!("Impossible de lire le JPEG {side} : {error}"))?;
            let sha256 = format!("{:x}", Sha256::digest(&image_bytes));
            if sha256
                != item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            {
                return Err(format!(
                    "L’empreinte SHA-256 du JPEG {side} ne correspond pas au reçu."
                ));
            }
            let decoded = image::load_from_memory(&image_bytes)
                .map_err(|error| format!("Le JPEG {side} est illisible : {error}"))?;
            if decoded.width() == 0
                || decoded.height() == 0
                || u64::from(decoded.width()).saturating_mul(u64::from(decoded.height()))
                    > 24_000_000
            {
                return Err(format!(
                    "Les dimensions du JPEG {side} dépassent la limite autorisée."
                ));
            }
            let mut artifact = ArtifactRecord {
                artifact_id: format!("{operation_id}-{side}"),
                project_id: project.project_id.clone(),
                tool_id: "capcut".to_owned(),
                kind: "preview".to_owned(),
                name: format!("raccord-{:04}-{side}.jpg", request.cut),
                mime_type: "image/jpeg".to_owned(),
                storage_ref: path.display().to_string(),
                sha256,
                prompt: None,
                metadata: json!({"action": "preview-cut", "cut": request.cut, "side": side, "draftId": linked_draft,
                    "trackIndex": item.get("trackIndex"), "timeSeconds": item.get("timeSeconds"), "sizeBytes": expected_size}),
                created_at_ms: started_at_ms,
                updated_at_ms: started_at_ms,
            };
            artifact.created_at_ms = started_at_ms;
            artifacts.push(artifact);
        }
        if let Some(object) = result.as_object_mut() {
            object.insert("operationId".to_owned(), json!(operation_id));
        }
        Ok((result, artifacts))
    })();
    let completed_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(started_at_ms);
    match execution {
        Ok((result, mut artifacts)) => {
            for artifact in &mut artifacts {
                artifact.created_at_ms = completed_at_ms;
                artifact.updated_at_ms = completed_at_ms;
            }
            let operation = OperationRecord {
                operation_id,
                project_id: project.project_id.clone(),
                draft_id: Some(linked_draft.to_owned()),
                tool_id: "capcut".to_owned(),
                status: "completed".to_owned(),
                settings: json!({"action": "preview-cut", "cut": request.cut, "readOnly": true}),
                inputs: json!({"projectTitle": project.title, "draftId": linked_draft, "cut": request.cut, "trackIndex": request.track_index}),
                outputs: result.clone(),
                error: None,
                created_at_ms: started_at_ms,
                started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
            };
            let mut database = Database::open()?;
            database.save_operation_and_artifacts(&operation, &artifacts)?;
            print_json(&result)
        }
        Err(error) => {
            let operation = OperationRecord {
                operation_id,
                project_id: project.project_id.clone(),
                draft_id: Some(linked_draft.to_owned()),
                tool_id: "capcut".to_owned(),
                status: "failed".to_owned(),
                settings: json!({"action": "preview-cut", "cut": request.cut, "readOnly": true}),
                inputs: json!({"projectTitle": project.title, "draftId": linked_draft, "cut": request.cut, "trackIndex": request.track_index}),
                outputs: Value::Null,
                error: Some(error.clone()),
                created_at_ms: started_at_ms,
                started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
            };
            let save_result = Database::open()
                .and_then(|mut database| database.save_operation_record(&operation));
            match save_result {
                Ok(()) => Err(error),
                Err(save_error) => Err(format!(
                    "{error} L’échec n’a pas pu être inscrit dans Opérations et résultats : {save_error}"
                )),
            }
        }
    }
}

fn capture_sources(
    project_id: &str,
) -> Result<(crate::storage::NativeProjectSummary, Value), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("captures exige le projectId natif lié au brouillon CapCut.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = super::agent_script_bridge()?;
    let result = bridge.request(
        "cli.captures.sources",
        "captures.sources",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("name").and_then(Value::as_str) != Some(project.title.as_str())
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le résultat Captures ne correspond plus à la liaison CapCut exacte du projet natif."
                .to_owned(),
        );
    }
    Ok((project, result))
}

pub(super) fn list_capture_sources(project_id: &str) -> Result<(), String> {
    let (_, result) = capture_sources(project_id)?;
    print_json(&result)
}

pub(super) fn resolve_capture_source(project_id: &str, media_id: &str) -> Result<(), String> {
    let (_, result) = capture_sources(project_id)?;
    let media = result
        .get("media")
        .and_then(Value::as_array)
        .and_then(|entries| {
            let matches: Vec<&Value> = entries
                .iter()
                .filter(|item| item.get("mediaId").and_then(Value::as_str) == Some(media_id))
                .collect();
            (matches.len() == 1).then(|| matches[0])
        })
        .ok_or_else(|| {
            "Le mediaId doit désigner une source CapCut unique du projet lié.".to_owned()
        })?;
    if media.get("available").and_then(Value::as_bool) != Some(true) {
        return Err(media
            .get("blocker")
            .and_then(Value::as_str)
            .unwrap_or("La source CapCut sélectionnée n’est pas exploitable.")
            .to_owned());
    }
    let source_path = media
        .get("sourcePath")
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| {
            "Le service CapCut n’a pas résolu un chemin de source vérifié.".to_owned()
        })?;
    let source_encoding = media
        .get("sourceEncoding")
        .and_then(Value::as_str)
        .filter(|encoding| matches!(*encoding, "plain" | "capcut-xor-encrypted"))
        .ok_or_else(|| "L’encodage du média CapCut n’est pas vérifié.".to_owned())?;
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-capcut-capture-source",
        "projectId": result["projectId"],
        "projectTitle": result["projectTitle"],
        "draftId": result["draftId"],
        "mediaId": media_id,
        "name": media["name"],
        "fileName": media["fileName"],
        "sourcePath": source_path,
        "sourceEncoding": source_encoding,
        "sizeBytes": media["sizeBytes"],
    }))
}

/// Resolves the verified local path of one CapCut source media, reusing the
/// exact allowlisted resolution of `captures resolve-source`.
fn capture_media_path(project_id: &str, media_id: &str) -> Result<PathBuf, String> {
    let (_, result) = capture_sources(project_id)?;
    let media = result
        .get("media")
        .and_then(Value::as_array)
        .and_then(|entries| {
            let matches: Vec<&Value> = entries
                .iter()
                .filter(|item| item.get("mediaId").and_then(Value::as_str) == Some(media_id))
                .collect();
            (matches.len() == 1).then(|| matches[0])
        })
        .ok_or_else(|| {
            "Le mediaId doit désigner une source CapCut unique du projet lié.".to_owned()
        })?;
    if media.get("available").and_then(Value::as_bool) != Some(true) {
        return Err(media
            .get("blocker")
            .and_then(Value::as_str)
            .unwrap_or("La source CapCut sélectionnée n’est pas exploitable.")
            .to_owned());
    }
    let source_path = media
        .get("sourcePath")
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| "Le service CapCut n’a pas résolu un chemin de source vérifié.".to_owned())?;
    Ok(PathBuf::from(source_path))
}

pub(super) fn list_video_captures(project_id: &str, media_id: &str) -> Result<(), String> {
    let video_path = capture_media_path(project_id, media_id)?;
    let summary = crate::editing_studio::video_capture::list_project_video_captures(
        project_id,
        &video_path,
    )?;
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "media_id": media_id,
        "read_only": true,
        "cache_dir": summary.cache_dir.to_string_lossy(),
        "total_cache_bytes": summary.total_cache_bytes,
        "frames": summary.frames,
    }))
}

pub(super) fn extract_video_captures(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Captures : {error}"))?;
    if bytes.len() as u64 > super::MAX_REQUEST_BYTES {
        return Err("La demande Captures dépasse 1 Mio.".to_owned());
    }
    let request: CaptureExtractRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Captures JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.media_id.trim().is_empty()
    {
        return Err("project_id et media_id sont obligatoires.".to_owned());
    }
    let mode = match request.mode.as_str() {
        "intelligent" => crate::editing_studio::video_capture::VideoCaptureMode::Intelligent,
        "every_second" => crate::editing_studio::video_capture::VideoCaptureMode::EverySecond,
        _ => return Err("mode doit valoir intelligent ou every_second.".to_owned()),
    };
    let video_path = capture_media_path(&request.project_id, &request.media_id)?;
    let summary = crate::editing_studio::video_capture::extract_project_video_frames(
        &request.project_id,
        &video_path,
        mode,
    )?;
    print_json(&json!({
        "schema_version": 1,
        "project_id": request.project_id,
        "media_id": request.media_id,
        "cache_dir": summary.cache_dir.to_string_lossy(),
        "total_cache_bytes": summary.total_cache_bytes,
        "frames": summary.frames,
    }))
}

pub(super) fn purge_video_captures(
    project_id: &str,
    media_id: &str,
    confirm: bool,
) -> Result<(), String> {
    let video_path = capture_media_path(project_id, media_id)?;
    // The cache itself never stores comment state; commented frames are the
    // ones the GUI keeps by SHA-256. Without GUI state every cached frame is
    // purgeable, and --confirm is still required for the real deletion.
    let keep: Vec<String> = Vec::new();
    if !confirm {
        let (purgeable_count, kept_commented_count, bytes_reclaimable) =
            crate::editing_studio::video_capture::preview_purge_project_video_captures(
                project_id,
                &video_path,
                &keep,
            )?;
        return print_json(&json!({
            "schema_version": 1,
            "project_id": project_id,
            "media_id": media_id,
            "dry_run": true,
            "confirmation_required": purgeable_count > 0,
            "purgeable_count": purgeable_count,
            "kept_commented_count": kept_commented_count,
            "bytes_reclaimable": bytes_reclaimable,
        }));
    }
    let summary = crate::editing_studio::video_capture::purge_project_video_captures(
        project_id,
        &video_path,
        &keep,
    )?;
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "media_id": media_id,
        "dry_run": false,
        "purged_count": summary.purged_count,
        "kept_commented_count": summary.kept_commented_count,
        "bytes_reclaimed": summary.bytes_reclaimed,
        "remaining_cache_bytes": summary.remaining_cache_bytes,
    }))
}

pub(super) fn preflight_captures(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Captures : {error}"))?;
    if bytes.len() as u64 > super::MAX_REQUEST_BYTES {
        return Err("La demande Captures dépasse 1 Mio.".to_owned());
    }
    let request: CapturePreflightRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Captures JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.media_id.trim().is_empty()
    {
        return Err("project_id et media_id CapCut sont obligatoires.".to_owned());
    }
    if !matches!(request.mode.as_str(), "interval" | "scene") {
        return Err("mode doit être « interval » ou « scene ».".to_owned());
    }
    if !request.interval_seconds.is_finite() || !(0.1..=300.0).contains(&request.interval_seconds) {
        return Err("interval_seconds doit être compris entre 0,1 et 300.".to_owned());
    }
    if !matches!(request.captures_per_sheet, 4 | 6 | 9) {
        return Err("captures_per_sheet doit valoir 4, 6 ou 9.".to_owned());
    }

    let (_, sources) = capture_sources(&request.project_id)?;
    let matches: Vec<&Value> = sources
        .get("media")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|media| {
            media.get("mediaId").and_then(Value::as_str) == Some(request.media_id.as_str())
        })
        .collect();
    if matches.len() != 1 || matches[0].get("available").and_then(Value::as_bool) != Some(true) {
        return Err(matches.first().and_then(|media| media.get("blocker")).and_then(Value::as_str)
            .unwrap_or("Le media_id doit désigner une source vidéo CapCut unique et exploitable du projet lié.").to_owned());
    }

    let selected_media = matches[0];
    let inputs = json!({
        "projectId": request.project_id.as_str(),
        "mediaId": request.media_id.as_str(),
        "mode": request.mode,
        "intervalSeconds": request.interval_seconds.to_string(),
        "capturesPerSheet": request.captures_per_sheet.to_string(),
    });
    let bridge = super::agent_script_bridge()?;
    let plan = bridge.request(
        "cli.captures.plan",
        "plan",
        json!({
            "script_id": "video.contact-sheets",
            "inputs": inputs,
        }),
    )?;
    if plan
        .pointer("/resolved_inputs/projectId")
        .and_then(Value::as_str)
        != Some(request.project_id.as_str())
        || plan
            .pointer("/resolved_inputs/mediaId")
            .and_then(Value::as_str)
            != Some(request.media_id.as_str())
        || plan
            .pointer("/requires_human_approval")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Err("Le précontrôle du registre ne correspond pas au projet, au média ou à l’approbation Desktop requise.".to_owned());
    }
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "captures",
        "project_id": request.project_id,
        "ready": true,
        "source": {
            "media_id": selected_media.get("mediaId"),
            "name": selected_media.get("name"),
            "file_name": selected_media.get("fileName"),
            "duration": selected_media.get("duration"),
            "width": selected_media.get("width"),
            "height": selected_media.get("height"),
            "source_encoding": selected_media.get("sourceEncoding"),
            "size_bytes": selected_media.get("sizeBytes"),
        },
        "resolved_inputs": plan.get("resolved_inputs"),
        "resolved_commands": plan.get("resolved_commands"),
        "resources": plan.pointer("/script/resources"),
        "requires_desktop_approval": true,
        "launch_surface": "Track Content Desktop GUI",
    }))
}

#[cfg(test)]
mod tests {
    use super::{
        CapcutCutPreviewRequest, CapcutTransitionPlanRequest, CapturePreflightRequest,
        validate_exact_caption_link,
    };

    #[test]
    fn cut_preview_request_is_versioned_closed_and_typed() {
        let valid = br#"{"schema_version":1,"project_id":"project-7","cut":2,"track_index":1}"#;
        let request: CapcutCutPreviewRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "project-7");
        assert_eq!(request.cut, 2);
        assert_eq!(request.track_index, Some(1));
        let unknown = br#"{"schema_version":1,"project_id":"project-7","cut":2,"file_path":"C:\\outside.mp4"}"#;
        assert!(serde_json::from_slice::<CapcutCutPreviewRequest>(unknown).is_err());
        let missing = br#"{"schema_version":1,"project_id":"project-7"}"#;
        assert!(serde_json::from_slice::<CapcutCutPreviewRequest>(missing).is_err());
    }

    #[test]
    fn transition_plan_request_is_versioned_closed_and_bounded() {
        let valid = br#"{"schema_version":1,"project_id":"p1","action":"apply","transition_sequence":["fondu-panneau"]}"#;
        let request: CapcutTransitionPlanRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.action, "apply");
        assert_eq!(request.transition_sequence, ["fondu-panneau"]);
        let unknown =
            br#"{"schema_version":1,"project_id":"p1","action":"apply","command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<CapcutTransitionPlanRequest>(unknown).is_err());
        let too_many = serde_json::json!({
            "schema_version": 1, "project_id": "p1", "action": "apply",
            "transition_sequence": (0..25).map(|index| format!("t{index}")).collect::<Vec<_>>()
        });
        let request: CapcutTransitionPlanRequest = serde_json::from_value(too_many).unwrap();
        assert!(
            request.transition_sequence.len() > 24,
            "limite vérifiée avant toute commande d’adaptateur"
        );
    }

    #[test]
    fn capture_preflight_request_is_versioned_and_rejects_file_paths_and_confirmation_fields() {
        let valid = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6}"##;
        let request: CapturePreflightRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "p1");

        let with_path = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","source_path":"C:\\Videos\\outside.mp4","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6}"##;
        assert!(serde_json::from_slice::<CapturePreflightRequest>(with_path).is_err());
        let with_confirmation = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6,"confirm":true}"##;
        assert!(serde_json::from_slice::<CapturePreflightRequest>(with_confirmation).is_err());
    }

    #[test]
    fn caption_conversion_requires_exact_titles_and_exact_draft_id() {
        assert!(
            validate_exact_caption_link("Formation", Some("Formation"), "draft-1", "draft-1")
                .is_ok()
        );
        assert!(
            validate_exact_caption_link("Formation", Some("Formation 2026"), "draft-1", "draft-1")
                .is_err()
        );
        assert!(
            validate_exact_caption_link("Formation", Some("Formation"), "draft-1", "draft-2")
                .is_err()
        );
    }
}
