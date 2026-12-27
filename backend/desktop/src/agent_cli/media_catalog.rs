use super::{MAX_MEDIA_REQUEST_BYTES, print_json};
use crate::storage::{Database, OperationRecord};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaCatalogRequest {
    schema_version: u32,
    project_id: String,
    expected_revision: i64,
    media: Vec<crate::media::ContentMediaRecord>,
}

fn load_request(
    path: &str,
) -> Result<
    (
        MediaCatalogRequest,
        Vec<crate::media::ContentMediaRecord>,
        i64,
        Value,
    ),
    String,
> {
    let bytes = fs::read(path)
        .map_err(|error| format!("Impossible de lire la demande de catalogue média : {error}"))?;
    if bytes.len() as u64 > MAX_MEDIA_REQUEST_BYTES {
        return Err("La demande de catalogue média dépasse 8 Mio.".to_owned());
    }
    let request: MediaCatalogRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de catalogue média JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id.len() > 150 {
        return Err("project_id est obligatoire et limité à 150 caractères.".to_owned());
    }
    if request.expected_revision < 1 {
        return Err("expected_revision doit être supérieur ou égal à 1.".to_owned());
    }
    let records = crate::media::validate_catalog(&request.media)?;
    let database = Database::open()?;
    let _ = database.ensure_native_initial_revision_from_registry(&request.project_id)?;
    let (revision, content) = database.load_project_revision(&request.project_id)?;
    if revision != request.expected_revision {
        return Err(format!(
            "La révision active est {revision}, pas {}; recharge le catalogue avant validation.",
            request.expected_revision
        ));
    }
    Ok((request, records, revision, content))
}

pub(super) fn list(project_id: &str) -> Result<(), String> {
    let (revision, records) = load_records(project_id)?;
    let summary = crate::media::summarize(&records);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&records);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": project_id, "revision": revision,
        "summary": summary, "workflow": {"stages": workflow_stages, "voice": voice}, "media": records
    }))
}

pub(super) fn search(project_id: &str, query: &str) -> Result<(), String> {
    if query.trim().is_empty() || query.chars().count() > 300 {
        return Err("La recherche doit contenir entre 1 et 300 caractères.".to_owned());
    }
    let (revision, records) = load_records(project_id)?;
    let matched: Vec<_> = records
        .into_iter()
        .filter(|record| crate::media::matches_search(record, query))
        .collect();
    let summary = crate::media::summarize(&matched);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&matched);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": project_id, "revision": revision,
        "query": query, "summary": summary,
        "workflow": {"stages": workflow_stages, "voice": voice}, "media": matched
    }))
}

fn load_records(project_id: &str) -> Result<(i64, Vec<crate::media::ContentMediaRecord>), String> {
    if project_id.trim().is_empty() {
        return Err("project_id est obligatoire.".to_owned());
    }
    let database = Database::open()?;
    let _ = database.ensure_native_initial_revision_from_registry(project_id)?;
    let (revision, content) = database.load_project_revision(project_id)?;
    let artifacts = crate::media::artifact_values(&database.list_artifacts(project_id)?);
    let assets = crate::media::media_asset_values(&database.list_project_media_assets(project_id)?);
    let records = crate::media::reconcile_catalog(
        &content,
        &artifacts,
        &assets,
        None,
        &crate::media::now_iso8601(),
    );
    Ok((revision, records))
}

pub(super) fn resolve_timeline_source(
    project_id: &str,
    expected_revision: i64,
    media_id: &str,
) -> Result<(PathBuf, crate::editing_studio::CompositionAssetKind), String> {
    let (revision, records) = load_records(project_id)?;
    if revision != expected_revision {
        return Err(format!(
            "Le catalogue média est à la révision {revision}, pas {expected_revision}; relis media list avant l’insertion."
        ));
    }
    let record = records
        .iter()
        .find(|record| record.media_id == media_id)
        .ok_or_else(|| {
            format!("Le média {media_id} n’existe pas dans le catalogue de ce projet.")
        })?;
    let kind = match record.kind.as_str() {
        "video" => crate::editing_studio::CompositionAssetKind::Video,
        "image" => crate::editing_studio::CompositionAssetKind::Image,
        "audio" => crate::editing_studio::CompositionAssetKind::Audio,
        _ => {
            return Err(format!(
                "Le média « {} » n’est pas une vidéo, une image ou un audio.",
                record.label
            ));
        }
    };
    let source = Path::new(&record.source_ref);
    if !source.is_absolute() {
        return Err(format!(
            "Le média « {} » est dans le catalogue, mais sa référence n’est pas un fichier local importable. Choisis un média dont sourceRef est un chemin absolu existant.",
            record.label
        ));
    }
    let path = source.canonicalize().map_err(|error| {
        format!(
            "Le fichier du média « {} » est inaccessible : {error}",
            record.label
        )
    })?;
    if !path.is_file() {
        return Err(format!(
            "La source du média « {} » n’est pas un fichier.",
            record.label
        ));
    }
    Ok((path, kind))
}

pub(super) fn validate(path: &str) -> Result<(), String> {
    let (request, records, revision, _) = load_request(path)?;
    let summary = crate::media::summarize(&records);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&records);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": request.project_id,
        "expected_revision": revision, "ready": true, "media_count": records.len(),
        "summary": summary, "workflow": {"stages": workflow_stages, "voice": voice}
    }))
}

pub(super) fn save(path: &str) -> Result<(), String> {
    let (request, records, revision, mut content) = load_request(path)?;
    let serialized = serde_json::to_value(&records)
        .map_err(|error| format!("Impossible de sérialiser le catalogue média validé : {error}"))?;
    let changed = content.get("media") != Some(&serialized);
    let object = content
        .as_object_mut()
        .ok_or_else(|| "Le contenu du projet actif n’est pas un objet JSON.".to_owned())?;
    object.insert("media".to_owned(), serialized);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let summary = crate::media::summarize(&records);
    let operation = OperationRecord {
        operation_id: format!("media-catalog-cli-{}", uuid::Uuid::new_v4().simple()),
        project_id: request.project_id.clone(),
        draft_id: None,
        tool_id: "media".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"catalogVersion": 4, "source": "native-cli"}),
        inputs: json!({"expectedRevision": revision, "mediaCount": records.len()}),
        outputs: json!({"localRevision": revision + 1, "projectRevision": content.get("revision").and_then(Value::as_i64).unwrap_or(0).saturating_add(1), "classification": summary.classification, "classifiedCount": summary.classified_count, "unclassifiedCount": summary.unclassified_count}),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: Some(now_ms),
        completed_at_ms: Some(now_ms),
        duration_ms: Some(0),
    };
    let mut database = Database::open()?;
    let next_revision = if changed {
        database.save_project_revision_and_operation(
            &request.project_id,
            revision,
            &content,
            &operation,
        )?
    } else {
        revision
    };
    let (_, saved_content) = database.load_project_revision(&request.project_id)?;
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": request.project_id,
        "saved": next_revision != revision, "local_revision": next_revision,
        "project_revision": saved_content.get("revision").and_then(Value::as_i64), "summary": summary,
        "operation_id": if changed { Some(operation.operation_id) } else { None }
    }))
}

#[cfg(test)]
mod tests {
    use super::MediaCatalogRequest;

    #[test]
    fn request_is_versioned_and_rejects_unknown_top_level_fields() {
        let valid = br#"{"schema_version":1,"project_id":"p1","expected_revision":4,"media":[]}"#;
        let request: MediaCatalogRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "p1");
        assert_eq!(request.expected_revision, 4);
        let unknown = br#"{"schema_version":1,"project_id":"p1","expected_revision":4,"media":[],"shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<MediaCatalogRequest>(unknown).is_err());
    }
}
