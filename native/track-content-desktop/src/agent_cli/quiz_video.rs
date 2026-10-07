use super::{MAX_REQUEST_BYTES, print_json};
use crate::storage::Database;
use serde::Deserialize;
use serde_json::json;
use std::fs;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct QuizVideoRequest {
    schema_version: u32,
    project_id: String,
    country_id: String,
    template_id: String,
    title: String,
    hook: String,
    question: String,
    options: [String; 3],
    correct_index: usize,
    explanation: String,
    duration_seconds: u32,
}

fn read_request(request_path: &str) -> Result<(String, crate::quiz_video::Draft), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Quiz vidéo : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande Quiz vidéo dépasse 1 Mio.".to_owned());
    }
    let request: QuizVideoRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Quiz vidéo JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    if project.project_id.is_empty() {
        return Err("Le project_id natif est vide.".to_owned());
    }
    if !crate::quiz_video::COUNTRIES
        .iter()
        .any(|country| country.id == request.country_id)
    {
        return Err(format!(
            "Pays cible Quiz vidéo inconnu : {}.",
            request.country_id
        ));
    }
    if !crate::quiz_video::TEMPLATES
        .iter()
        .any(|template| template.id == request.template_id)
    {
        return Err(format!(
            "Template Quiz vidéo inconnu : {}.",
            request.template_id
        ));
    }
    for (field, value, maximum) in [
        ("title", request.title.as_str(), 160usize),
        ("hook", request.hook.as_str(), 120usize),
        ("question", request.question.as_str(), 220usize),
        ("explanation", request.explanation.as_str(), 320usize),
    ] {
        if value.chars().count() > maximum {
            return Err(format!("{field} dépasse {maximum} caractères."));
        }
    }
    if request
        .options
        .iter()
        .any(|option| option.chars().count() > 80)
    {
        return Err("Chaque option est limitée à 80 caractères.".to_owned());
    }
    let draft = crate::quiz_video::Draft {
        version: crate::quiz_video::VERSION,
        template_id: request.template_id,
        country_id: request.country_id,
        title: request.title,
        hook: request.hook,
        question: request.question,
        options: request
            .options
            .into_iter()
            .map(|value| value.trim().to_owned())
            .collect(),
        correct_index: request.correct_index,
        explanation: request.explanation.trim().to_owned(),
        duration_seconds: request.duration_seconds,
        updated_at: String::new(),
    };
    Ok((request.project_id, draft))
}

pub(super) fn validate(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_request(request_path)?;
    let project_title = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .map(|project| project.title)
        .unwrap_or_default();
    let preflight = draft.preflight();
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "quiz-video",
        "project_id": project_id,
        "project_title": project_title,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "keyframe_count": crate::quiz_video::KEYFRAMES.len(),
        "duration_seconds": draft.duration_seconds,
        "manifest": draft.manifest(),
    }))
}

pub(super) fn export(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_request(request_path)?;
    let saved = crate::quiz_video::save_outputs(&project_id, &draft)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "quiz-video",
        "project_id": project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
    }))
}

#[cfg(test)]
mod tests {
    use super::QuizVideoRequest;

    #[test]
    fn requests_require_three_options_and_reject_unknown_fields() {
        let valid = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb","Ccc"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9}"#;
        assert!(serde_json::from_slice::<QuizVideoRequest>(valid).is_ok());
        let invalid_count = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9}"#;
        assert!(serde_json::from_slice::<QuizVideoRequest>(invalid_count).is_err());
        let unknown = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb","Ccc"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9,"command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<QuizVideoRequest>(unknown).is_err());
    }
}
