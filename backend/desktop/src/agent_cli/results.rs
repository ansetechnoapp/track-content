use super::print_json;
use crate::storage::Database;
use serde_json::{Value, json};
use std::path::Path;

pub(super) fn list_operations(project_id: &str) -> Result<(), String> {
    let operations = Database::open()?.list_operations(project_id)?;
    print_json(&json!({"schema_version": 1, "project_id": project_id, "operations": operations}))
}

pub(super) fn show_operation(project_id: &str, operation_id: &str) -> Result<(), String> {
    let operation = Database::open()?
        .get_operation(project_id, operation_id)?
        .ok_or_else(|| format!("L’opération {operation_id} n’appartient pas au projet demandé."))?;
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "operation": operation,
    }))
}

pub(super) fn list_operation_page(
    project_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    validate_page_project_id(project_id)?;
    let (offset, limit) = parse_page_args(offset, limit)?;
    let database = Database::open()?;
    let (total, _) = database.project_result_counts(project_id)?;
    let operations = database.operation_summaries_page(project_id, offset, limit)?;
    print_json(&operation_page_response(
        project_id,
        offset,
        limit,
        total,
        &operations,
    ))
}

pub(super) fn list_artifacts(project_id: &str) -> Result<(), String> {
    let artifacts = Database::open()?.list_artifacts(project_id)?;
    print_json(&json!({"schema_version": 1, "project_id": project_id, "artifacts": artifacts}))
}

pub(super) fn list_artifact_page(
    project_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    validate_page_project_id(project_id)?;
    let (offset, limit) = parse_page_args(offset, limit)?;
    let database = Database::open()?;
    let (_, total) = database.project_result_counts(project_id)?;
    let artifacts = database.artifact_summaries_page(project_id, offset, limit)?;
    print_json(&artifact_page_response(
        project_id, offset, limit, total, &artifacts,
    ))
}

fn operation_page_response(
    project_id: &str,
    offset: usize,
    limit: usize,
    total: i64,
    operations: &[crate::storage::OperationSummary],
) -> Value {
    json!({
        "schema_version": 1,
        "project_id": project_id,
        "offset": offset,
        "limit": limit,
        "total": total,
        "next_offset": next_page_offset(offset, operations.len(), total),
        "operations": operations,
    })
}

fn artifact_page_response(
    project_id: &str,
    offset: usize,
    limit: usize,
    total: i64,
    artifacts: &[crate::storage::ArtifactSummary],
) -> Value {
    json!({
        "schema_version": 1,
        "project_id": project_id,
        "offset": offset,
        "limit": limit,
        "total": total,
        "next_offset": next_page_offset(offset, artifacts.len(), total),
        "artifacts": artifacts,
    })
}

fn next_page_offset(offset: usize, page_len: usize, total: i64) -> Option<usize> {
    offset
        .checked_add(page_len)
        .filter(|next_offset| i64::try_from(*next_offset).is_ok_and(|next| next < total))
}

fn parse_page_args(offset: &str, limit: &str) -> Result<(usize, usize), String> {
    let offset = offset
        .parse::<usize>()
        .map_err(|_| "Offset doit être un entier positif.".to_owned())?;
    let limit = limit
        .parse::<usize>()
        .map_err(|_| "Limit doit être un entier positif.".to_owned())?;
    if !(1..=100).contains(&limit) {
        return Err("Limit doit être compris entre 1 et 100.".to_owned());
    }
    Ok((offset, limit))
}

fn validate_page_project_id(project_id: &str) -> Result<(), String> {
    if project_id.trim().is_empty() {
        return Err("project_id doit être renseigné pour lire une page de résultats.".to_owned());
    }
    Ok(())
}

pub(super) fn access_artifact(
    project_id: &str,
    artifact_id: &str,
    destination: Option<&str>,
    text_page: Option<(&str, &str)>,
) -> Result<(), String> {
    let text_page = if destination.is_none() {
        Some(match text_page {
            Some((offset, limit)) => parse_text_page_args(offset, limit)?,
            None => (0, 8 * 1024),
        })
    } else {
        None
    };
    let artifact = Database::open()?
        .get_artifact(project_id, artifact_id)?
        .ok_or("Cet artefact n’appartient pas au projet demandé.")?;
    let source = crate::artifact_access::local_path(&artifact.storage_ref)?;
    let mut response = json!({"schema_version": 1, "project_id": project_id, "artifact_id": artifact_id, "sha256": artifact.sha256});
    if let Some(destination) = destination {
        crate::artifact_access::export(&source, &artifact.sha256, Path::new(destination))?;
        response["destination"] = json!(destination);
    } else {
        let (offset_bytes, limit_bytes) = text_page
            .ok_or_else(|| "Page de texte non initialisée pour cet artefact.".to_owned())?;
        let content = crate::artifact_access::text(&source, &artifact.sha256)?;
        let total_bytes = content.len();
        if offset_bytes > total_bytes {
            return Err(format!(
                "artifacts text offset_bytes dépasse la taille du texte ({total_bytes})."
            ));
        }
        if !content.is_char_boundary(offset_bytes) {
            return Err(
                "artifacts text offset_bytes doit pointer vers le début d’un caractère UTF-8."
                    .to_owned(),
            );
        }
        let mut end_bytes = offset_bytes.saturating_add(limit_bytes).min(total_bytes);
        while !content.is_char_boundary(end_bytes) {
            end_bytes -= 1;
        }
        response["content"] = json!(&content[offset_bytes..end_bytes]);
        response["offset_bytes"] = json!(offset_bytes);
        response["limit_bytes"] = json!(limit_bytes);
        response["total_bytes"] = json!(total_bytes);
        response["next_offset_bytes"] = if end_bytes < total_bytes {
            json!(end_bytes)
        } else {
            Value::Null
        };
    }
    print_json(&response)
}

fn parse_text_page_args(offset: &str, limit: &str) -> Result<(usize, usize), String> {
    let offset = offset
        .parse::<usize>()
        .map_err(|_| "artifacts text offset_bytes doit être un entier positif.".to_owned())?;
    let limit = limit
        .parse::<usize>()
        .map_err(|_| "artifacts text limit_bytes doit être un entier positif.".to_owned())?;
    if !(4..=8 * 1024).contains(&limit) {
        return Err("artifacts text limit_bytes doit être compris entre 4 et 8192.".to_owned());
    }
    Ok((offset, limit))
}

#[cfg(test)]
mod contract_tests {
    use crate::storage::{ArtifactSummary, OperationSummary};
    use serde_json::{Value, json};

    fn assert_matches_schema(value: &Value, schema_source: &str) {
        let schema: Value = serde_json::from_str(schema_source).expect("schema must be valid JSON");
        let validator = jsonschema::validator_for(&schema).expect("schema must compile");
        let errors = validator
            .iter_errors(value)
            .map(|error| error.to_string())
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "schema validation errors: {errors:#?}");
    }

    #[test]
    fn history_page_limits_are_bounded() {
        assert_eq!(super::parse_page_args("0", "100").unwrap(), (0, 100));
        assert!(super::parse_page_args("x", "25").is_err());
        assert!(super::parse_page_args("0", "0").is_err());
        assert!(super::parse_page_args("0", "101").is_err());
    }

    #[test]
    fn paged_result_commands_reject_empty_project_ids() {
        assert!(super::validate_page_project_id("").is_err());
        assert!(super::validate_page_project_id("   ").is_err());
        assert!(super::validate_page_project_id("project-1").is_ok());
    }

    #[test]
    fn artifact_text_pages_validate_offsets_and_bound_limits() {
        assert_eq!(super::parse_text_page_args("0", "8192").unwrap(), (0, 8192));
        assert!(super::parse_text_page_args("x", "4096").is_err());
        assert!(super::parse_text_page_args("0", "3").is_err());
        assert!(super::parse_text_page_args("0", "8193").is_err());
    }

    #[test]
    fn operation_page_response_keeps_the_v1_shape_and_project_scope() {
        let operations = vec![OperationSummary {
            operation_id: "operation-1".to_owned(),
            draft_id: Some("draft-1".to_owned()),
            tool_id: "audio.voice-narration".to_owned(),
            status: "completed".to_owned(),
            has_error: false,
            created_at_ms: 42,
            duration_ms: Some(1250),
        }];

        let page = super::operation_page_response("project-1", 10, 2, 13, &operations);

        assert_eq!(
            page,
            json!({
                "schema_version": 1,
                "project_id": "project-1",
                "offset": 10,
                "limit": 2,
                "total": 13,
                "next_offset": 11,
                "operations": [{
                    "operation_id": "operation-1",
                    "draft_id": "draft-1",
                    "tool_id": "audio.voice-narration",
                    "status": "completed",
                    "has_error": false,
                    "created_at_ms": 42,
                    "duration_ms": 1250,
                }],
            })
        );

        assert_matches_schema(
            &page,
            include_str!("../../schemas/agent-history-pages.v1.schema.json"),
        );
    }

    #[test]
    fn artifact_page_response_uses_null_offset_for_the_last_page() {
        let artifacts = vec![ArtifactSummary {
            artifact_id: "artifact-1".to_owned(),
            tool_id: "audio.voice-narration".to_owned(),
            kind: "audio".to_owned(),
            name: "narration.mp3".to_owned(),
            mime_type: "audio/mpeg".to_owned(),
            sha256: "a".repeat(64),
            created_at_ms: 42,
            updated_at_ms: 43,
        }];

        let page = super::artifact_page_response("project-2", 12, 2, 13, &artifacts);

        assert_eq!(
            page,
            json!({
                "schema_version": 1,
                "project_id": "project-2",
                "offset": 12,
                "limit": 2,
                "total": 13,
                "next_offset": null,
                "artifacts": [{
                    "artifact_id": "artifact-1",
                    "tool_id": "audio.voice-narration",
                    "kind": "audio",
                    "name": "narration.mp3",
                    "mime_type": "audio/mpeg",
                    "sha256": "a".repeat(64),
                    "created_at_ms": 42,
                    "updated_at_ms": 43,
                }],
            })
        );

        assert_matches_schema(
            &page,
            include_str!("../../schemas/agent-history-pages.v1.schema.json"),
        );
    }
}
