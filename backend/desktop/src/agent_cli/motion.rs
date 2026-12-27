use super::print_json;
use serde_json::json;

pub(super) fn validate(request_path: &str) -> Result<(), String> {
    let request = crate::motion::read_export_request(request_path)?;
    let project = crate::motion::validate_export_request(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": request.project_id,
        "project_title": project.title,
        "expected_revision": request.expected_revision,
        "ready": true,
        "sequence_count": crate::motion::catalog().sequences.len(),
        "selected_sequence": request.snapshot.selected_sequence().map(|sequence| sequence.key.as_str()),
        "montage": request.snapshot.montage,
        "format": request.snapshot.format,
        "settings": request.snapshot
    }))
}

pub(super) fn show(project_id: &str) -> Result<(), String> {
    let (project, snapshot) = crate::motion::load_snapshot(project_id)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": project.project_id,
        "project_title": project.title,
        "expected_revision": project.current_revision,
        "draft_id": project.draft_id,
        "snapshot": snapshot
    }))
}

pub(super) fn export(request_path: &str) -> Result<(), String> {
    let request = crate::motion::read_export_request(request_path)?;
    let saved = crate::motion::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": [saved.artifact],
        "result_dir": saved.result_dir,
    }))
}

pub(super) fn show_templates(project_id: &str) -> Result<(), String> {
    let (project, draft) = crate::motion_templates::load_draft(project_id)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "hyperframes-templates",
        "project_id": project.project_id,
        "project_title": project.title,
        "expected_revision": project.current_revision,
        "draft_id": project.draft_id,
        "draft": draft,
        "preflight": draft.preflight()?,
    }))
}

pub(super) fn validate_templates(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let (project, preflight) = crate::motion_templates::validate_export_request(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "hyperframes-templates",
        "project_id": request.project_id,
        "project_title": project.title,
        "expected_revision": request.expected_revision,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "manifest": request.draft.manifest()?,
    }))
}

pub(super) fn export_templates(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let saved = crate::motion_templates::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "hyperframes-templates",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": [saved.artifact],
        "result_dir": saved.result_dir,
    }))
}

pub(super) fn export_template_recipe(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let saved = crate::motion_templates::save_automation_recipe(&request)?;
    print_json(&json!({
        "tool_id": "motion",
        "workspace": "hyperframes-templates",
        "action": "export-automation-recipe",
        "operation_id": saved.operation.operation_id,
        "artifact_id": saved.artifact.artifact_id,
        "storage_ref": saved.artifact.storage_ref,
        "sha256": saved.artifact.sha256,
    }))
}
