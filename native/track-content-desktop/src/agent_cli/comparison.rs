use super::{MAX_COMPARISON_REQUEST_BYTES, MAX_REQUEST_BYTES, print_json};
use crate::storage::Database;
use serde::Deserialize;
use serde_json::json;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparisonRequest {
    schema_version: u32,
    project_id: String,
    expected_revision: i64,
    comparison: crate::comparison::Draft,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparisonInspectRequest {
    schema_version: u32,
    media_path: String,
}

fn read_request(request_path: &str) -> Result<(ComparisonRequest, String), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Comparaison : {error}"))?;
    if bytes.len() as u64 > MAX_COMPARISON_REQUEST_BYTES {
        return Err("La demande Comparaison dépasse 8 Mio.".to_owned());
    }
    let request: ComparisonRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Comparaison JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.project_id.len() > 150
    {
        return Err(
            "project_id doit désigner un projet natif existant, limité à 150 caractères."
                .to_owned(),
        );
    }
    if request.expected_revision < 1 {
        return Err("expected_revision doit être supérieur ou égal à 1.".to_owned());
    }
    let database = Database::open()?;
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    let (revision, _) = database.load_project_revision(&request.project_id)?;
    if revision != request.expected_revision {
        return Err(format!(
            "La révision active est {revision}, pas {}; recharge la comparaison avant validation.",
            request.expected_revision
        ));
    }
    Ok((request, project.title))
}

pub(super) fn validate(request_path: &str) -> Result<(), String> {
    let (request, project_title) = read_request(request_path)?;
    let preflight = request.comparison.preflight();
    print_json(&json!({
        "schema_version": 1, "tool_id": "comparison", "project_id": request.project_id,
        "project_title": project_title, "expected_revision": request.expected_revision,
        "ready": preflight.ready, "blockers": preflight.blockers, "warnings": preflight.warnings,
        "segment_count": request.comparison.timeline.len(), "duration_seconds": request.comparison.target_duration_seconds,
        "manifest": request.comparison.manifest(&request.project_id, &project_title)
    }))
}

pub(super) fn export(request_path: &str) -> Result<(), String> {
    let (request, _) = read_request(request_path)?;
    let saved = crate::comparison::save_outputs(
        &request.project_id,
        request.expected_revision,
        &request.comparison,
    )?;
    print_json(&json!({
        "schema_version": 1, "tool_id": "comparison", "project_id": request.project_id,
        "operation": saved.operation, "artifacts": saved.artifacts, "result_dir": saved.result_dir
    }))
}

pub(super) fn inspect_media(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path).map_err(|error| {
        format!("Impossible de lire la demande d’inspection Comparaison : {error}")
    })?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande d’inspection Comparaison dépasse 1 Mio.".to_owned());
    }
    let request: ComparisonInspectRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande d’inspection Comparaison JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.media_path.trim().is_empty() || request.media_path.len() > 32_768 {
        return Err(
            "media_path doit désigner un fichier local et rester sous 32 768 caractères."
                .to_owned(),
        );
    }
    let path = Path::new(&request.media_path);
    let inspection =
        crate::worker::inspect_media_file(path).map_err(|error| error.user_message())?;
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let (sha256, file_size_bytes) =
        crate::comparison::sha256_file(path, &cancelled, |read, total| {
            if total > 0 {
                eprintln!("SHA-256 {}/{} octets", read, total);
            }
        })?;
    print_json(
        &json!({"schema_version":1,"tool_id":"comparison","media_path":request.media_path,
        "inspection":inspection,"sha256":sha256,"file_size_bytes":file_size_bytes}),
    )
}

#[cfg(test)]
mod tests {
    use super::ComparisonInspectRequest;

    #[test]
    fn inspection_request_is_versioned_and_closed() {
        let valid = br#"{"schema_version":1,"media_path":"C:/media/source.mp4"}"#;
        let request: ComparisonInspectRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.schema_version, 1);
        assert_eq!(request.media_path, "C:/media/source.mp4");
        let unknown =
            br#"{"schema_version":1,"media_path":"C:/media/source.mp4","command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<ComparisonInspectRequest>(unknown).is_err());
    }
}
