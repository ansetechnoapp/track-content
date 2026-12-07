//! Gestion du registre de projets Desktop pour le pont UI v2 (`projects.*`).

use super::{BridgeContext, shell_handlers};
use crate::google_drive;
use crate::storage::{Database, ProjectRegistryProjection};
use crate::ui_bridge::protocol::PushEvent;
use serde_json::{Value, json};

/// Titre exact du projet Desktop, source d'autorité pour la liaison Audacity
/// (`audacity_title == project_title`).
pub(in crate::ui_bridge) fn project_title_for(project_id: &str) -> Result<String, String> {
    let database = Database::open()?;
    let (active, archived) = load_project_lists(&database)?;
    active
        .into_iter()
        .chain(archived)
        .find(|row| row.project_id == project_id)
        .map(|row| row.title)
        .ok_or_else(|| "Projet introuvable dans le registre Desktop.".to_owned())
}

pub(in crate::ui_bridge) fn load_project_lists(
    database: &Database,
) -> Result<(Vec<ProjectRegistryProjection>, Vec<ProjectRegistryProjection>), String> {
    let active_cached = database.list_project_registry(false)?;
    let archived_cached = database.list_project_registry(true)?;
    let mut combined = active_cached;
    combined.extend(archived_cached);
    let rows = match crate::project_registry_sync::read_canonical_projects_for_display(&combined) {
        Ok((canonical, _)) if !canonical.is_empty() => canonical,
        _ => combined,
    };
    let (archived, active) = rows.into_iter().partition(|row| row.archived);
    Ok((active, archived))
}

pub(super) fn handle_projects_list() -> Result<Value, (&'static str, String)> {
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (active, archived) =
        load_project_lists(&database).map_err(|error| ("projects_load_failed", error))?;
    Ok(json!({
        "active": active,
        "archived": archived,
    }))
}

pub(super) fn handle_projects_activate(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let project_id = params
        .get("projectId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", "Paramètre projectId requis.".to_owned()))?;

    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (active, archived) =
        load_project_lists(&database).map_err(|error| ("projects_load_failed", error))?;
    let project = active
        .iter()
        .chain(archived.iter())
        .find(|row| row.project_id == project_id)
        .cloned()
        .ok_or((
            "project_not_found",
            format!("Projet introuvable : {project_id}"),
        ))?;

    database
        .set_setting_text("active_project_id", &project.project_id)
        .map_err(|error| ("db_write_failed", error))?;

    let draft_id = project.draft_id.clone().unwrap_or_default();
    {
        let mut state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_project_id = project.project_id.clone();
        state.active_folder_id = project.folder_id.clone();
        state.active_project_title = project.title.clone();
        state.active_draft_id = draft_id.clone();
    }

    let drive_state = google_drive::load_project_state(&database, &project.folder_id)
        .ok()
        .flatten();
    let payload = json!({
        "activeProject": {
            "projectId": project.project_id,
            "folderId": project.folder_id,
            "title": project.title,
            "draftId": draft_id,
        },
        "driveProjectState": drive_state,
    });
    events.push(PushEvent::new("project.changed", payload.clone()));
    Ok(payload)
}

pub(super) fn handle_projects_create(
    params: &Value,
    preview_only: bool,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let title = params
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", "Le titre du projet est requis.".to_owned()))?;

    let receipt = crate::project_coordinator::run(title, preview_only)
        .map_err(|error| ("project_create_failed", error))?;

    if !preview_only {
        if let Some(project_id) = receipt.get("projectId").and_then(Value::as_str)
            && !project_id.is_empty()
        {
            let created_title = receipt
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(title)
                .to_owned();
            let folder_id = receipt
                .get("folderId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let draft_id = receipt
                .get("draftId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if let Ok(mut database) = Database::open() {
                let _ = database.set_setting_text("active_project_id", project_id);
            }
            {
                let mut state = context
                    .session
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.active_project_id = project_id.to_owned();
                state.active_folder_id = folder_id;
                state.active_project_title = created_title;
                state.active_draft_id = draft_id;
            }
        }
        if let Ok(bootstrap) = shell_handlers::build_bootstrap_payload(context) {
            events.push(PushEvent::new("projects.updated", bootstrap));
        }
    }

    Ok(receipt)
}

pub(super) fn handle_projects_open_explorer(
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let folder_id = params
        .get("folderId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| value.len() >= 8 && value.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or((
            "invalid_folder_id",
            "L’identifiant du dossier projet est invalide.".to_owned(),
        ))?;
    let root = crate::project_root::discover_canonical_project_root()
        .map_err(|error| ("project_root_unavailable", error))?;
    let target = root.join(folder_id).canonicalize().map_err(|error| {
        (
            "folder_not_accessible",
            format!("Le dossier projet n’est pas accessible : {error}"),
        )
    })?;
    if !target.starts_with(&root) || !target.is_dir() {
        return Err((
            "invalid_folder_path",
            "Le chemin demandé n’est pas un dossier projet canonique.".to_owned(),
        ));
    }
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(&target)
            .spawn()
            .map_err(|error| {
                (
                    "explorer_spawn_failed",
                    format!("Impossible d’ouvrir l’Explorateur Windows : {error}"),
                )
            })?;
    }
    Ok(json!({ "opened": target.display().to_string() }))
}
