use super::{MAX_REQUEST_BYTES, print_json};
use crate::storage::Database;
use serde::Deserialize;
use serde_json::json;
use std::fs;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DynamicTextRequest {
    schema_version: u32,
    project_id: String,
    title: String,
    text: String,
    template_id: String,
    duration_seconds: u32,
    #[serde(default)]
    accent_color: Option<String>,
    #[serde(default)]
    show_progress: Option<bool>,
}

fn read_request(request_path: &str) -> Result<(String, crate::dynamic_text_cli_support::Draft), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Texte dynamique : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande Texte dynamique dépasse 1 Mio.".to_owned());
    }
    let request: DynamicTextRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Texte dynamique JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let _project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    if request.title.trim().is_empty() || request.title.chars().count() > 160 {
        return Err("title est obligatoire et limité à 160 caractères.".to_owned());
    }
    if request.text.chars().count() > 5000 {
        return Err("text est limité à 5 000 caractères.".to_owned());
    }
    if !(crate::dynamic_text_cli_support::MIN_DURATION_SECONDS..=crate::dynamic_text_cli_support::MAX_DURATION_SECONDS)
        .contains(&request.duration_seconds)
    {
        return Err("duration_seconds doit être compris entre 3 et 180.".to_owned());
    }
    let mut draft = crate::dynamic_text_cli_support::Draft::default();
    if !crate::dynamic_text_cli_support::TEMPLATES
        .iter()
        .any(|template| template.id == request.template_id)
    {
        return Err(format!(
            "Template Texte dynamique inconnu : {}.",
            request.template_id
        ));
    }
    draft.set_template(&request.template_id);
    draft.title = request.title;
    draft.text = request.text;
    draft.duration_seconds = request.duration_seconds;
    draft.show_progress = request.show_progress.unwrap_or(true);
    if let Some(color) = request.accent_color {
        if color.len() != 7
            || !color.starts_with('#')
            || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("accent_color doit respecter le format #RRGGBB.".to_owned());
        }
        draft.accent_color = color;
    }
    draft.refresh_cues();
    Ok((request.project_id, draft))
}

pub(super) fn validate(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_request(request_path)?;
    let preflight = draft.preflight();
    let project_title = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .map(|project| project.title)
        .unwrap_or_default();
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "dynamic-text",
        "project_id": project_id,
        "project_title": project_title,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "word_count": preflight.word_count,
        "estimated_lines": preflight.estimated_lines,
        "duration_seconds": draft.duration_seconds,
        "manifest": draft.manifest(),
    }))
}

pub(super) fn export(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_request(request_path)?;
    let saved = crate::dynamic_text_cli_support::save_outputs(&project_id, None, &draft)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "dynamic-text",
        "project_id": project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
    }))
}

#[cfg(test)]
mod tests {
    use super::DynamicTextRequest;

    #[test]
    fn requests_have_a_closed_versioned_schema() {
        let valid = br##"{"schema_version":1,"project_id":"p1","title":"Titre","text":"Texte","template_id":"clean-captions","duration_seconds":30,"accent_color":"#aabbcc","show_progress":true}"##;
        assert!(serde_json::from_slice::<DynamicTextRequest>(valid).is_ok());
        let unknown = br##"{"schema_version":1,"project_id":"p1","title":"Titre","text":"Texte","template_id":"clean-captions","duration_seconds":30,"arbitrary_command":"cmd.exe"}"##;
        assert!(serde_json::from_slice::<DynamicTextRequest>(unknown).is_err());
    }
}
