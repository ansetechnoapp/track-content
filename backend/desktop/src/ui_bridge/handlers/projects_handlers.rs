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

    if let Ok(mut store) = crate::workspace_hub::store::WorkspaceHubStore::open()
        && let Ok(status) = store.status_json()
        && let Some(target_channel_id) =
            resolve_channel_switch_for_project(&status, &project.project_id)?
    {
        let updated_status = store
            .activate_channel(&target_channel_id)
            .map_err(|error| (error.code, error.message))?;
        events.push(PushEvent::new("workspace.changed", updated_status));
    }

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
    context.notify_host_wakeup();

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

fn resolve_channel_switch_for_project(
    status: &Value,
    project_id: &str,
) -> Result<Option<String>, (&'static str, String)> {
    let Some(binding) = status
        .get("projectChannelMap")
        .and_then(Value::as_object)
        .and_then(|map| map.get(project_id))
    else {
        return Ok(None);
    };
    let owner_account_id = binding
        .get("accountId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let active_account_id = status
        .get("activeAccount")
        .and_then(|account| account.get("accountId"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !owner_account_id.is_empty()
        && !active_account_id.is_empty()
        && owner_account_id != active_account_id
    {
        return Err((
            "project_wrong_account",
            format!("Ce projet appartient au compte {owner_account_id}."),
        ));
    }
    let owner_channel_id = binding
        .get("channelId")
        .and_then(Value::as_str)
        .unwrap_or("");
    let active_channel_id = status
        .get("activeChannel")
        .and_then(|channel| channel.get("channelId"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if !owner_channel_id.is_empty() && owner_channel_id != active_channel_id {
        return Ok(Some(owner_channel_id.to_owned()));
    }
    Ok(None)
}

#[cfg(test)]
mod channel_alignment_tests {
    use super::*;

    #[test]
    fn resolve_channel_switch_handles_same_account_and_wrong_account() {
        let status = json!({
            "activeAccount": { "accountId": "acc-1" },
            "activeChannel": { "channelId": "chan-a" },
            "projectChannelMap": {
                "proj-same": { "channelId": "chan-a", "accountId": "acc-1" },
                "proj-other-chan": { "channelId": "chan-b", "accountId": "acc-1" },
                "proj-other-acc": { "channelId": "chan-c", "accountId": "acc-2" }
            }
        });
        assert_eq!(
            resolve_channel_switch_for_project(&status, "proj-same").unwrap(),
            None
        );
        assert_eq!(
            resolve_channel_switch_for_project(&status, "proj-other-chan").unwrap(),
            Some("chan-b".to_owned())
        );
        assert!(resolve_channel_switch_for_project(&status, "proj-other-acc").is_err());
        assert_eq!(
            resolve_channel_switch_for_project(&status, "proj-unmapped").unwrap(),
            None
        );
    }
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
            match crate::workspace_hub::assign_project_to_active_channel(project_id, "production") {
                Ok(summary) => events.push(PushEvent::new("workspace.changed", summary)),
                Err(error) => {
                    eprintln!("Affectation workspace du projet {project_id} impossible : {error}");
                }
            }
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
            context.notify_host_wakeup();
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

fn update_info_md_archived_status(content: &str, archived: bool) -> String {
    let target_line = if archived {
        "- Statut du projet : archivé"
    } else {
        "- Statut du projet : actif"
    };
    let mut found = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("- Statut du projet :") {
                found = true;
                target_line.to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect();
    if !found {
        lines.push(target_line.to_owned());
    }
    let mut out = lines.join("\n");
    if content.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub(super) fn handle_projects_set_archived(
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
    let archived = params
        .get("archived")
        .and_then(Value::as_bool)
        .ok_or(("invalid_params", "Paramètre archived (bool) requis.".to_owned()))?;

    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (active, archived_list) =
        load_project_lists(&database).map_err(|error| ("projects_load_failed", error))?;
    let target = active
        .iter()
        .chain(archived_list.iter())
        .find(|row| row.project_id == project_id)
        .cloned()
        .ok_or(("project_not_found", "Projet introuvable dans le registre Desktop.".to_owned()))?;

    let archived_flag: i64 = if archived { 1 } else { 0 };
    database
        .connection
        .execute(
            "UPDATE project_registry SET archived = ?2 WHERE project_id = ?1",
            rusqlite::params![project_id, archived_flag],
        )
        .map_err(|error| ("db_update_failed", error.to_string()))?;
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    if archived {
        let _ = database.connection.execute(
            "UPDATE projects SET archived_at_ms = COALESCE(archived_at_ms, ?2) WHERE project_id = ?1",
            rusqlite::params![project_id, now_ms],
        );
    } else {
        let _ = database.connection.execute(
            "UPDATE projects SET archived_at_ms = NULL WHERE project_id = ?1",
            rusqlite::params![project_id],
        );
    }

    if let Ok(projects_root) = crate::project_root::discover_canonical_project_root() {
        let info_path = projects_root.join(&target.folder_id).join("Info.md");
        if info_path.is_file()
            && let Ok(content) = std::fs::read_to_string(&info_path)
        {
            let updated = update_info_md_archived_status(&content, archived);
            let _ = std::fs::write(&info_path, updated);
        }
    }

    if archived {
        let was_active = {
            let session = context
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            session.active_project_id == project_id
        };
        if was_active {
            let next_active = active
                .into_iter()
                .find(|row| row.project_id != project_id);
            let next_id = next_active
                .as_ref()
                .map(|row| row.project_id.clone())
                .unwrap_or_default();
            let _ = database.set_setting_text("active_project_id", &next_id);
            let mut session = context
                .session
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            session.active_project_id = next_id;
            session.active_folder_id = next_active
                .as_ref()
                .map(|row| row.folder_id.clone())
                .unwrap_or_default();
            session.active_project_title = next_active
                .as_ref()
                .map(|row| row.title.clone())
                .unwrap_or_default();
            session.active_draft_id = next_active
                .and_then(|row| row.draft_id)
                .unwrap_or_default();
            drop(session);
            context.notify_host_wakeup();
        }
    }

    let bootstrap = shell_handlers::build_bootstrap_payload(context)?;
    events.push(PushEvent::new("projects.updated", bootstrap));

    Ok(json!({
        "projectId": project_id,
        "archived": archived,
    }))
}

#[cfg(test)]
mod tests {
    use super::update_info_md_archived_status;

    #[test]
    fn update_info_md_archived_status_replaces_only_status_line() {
        let input = "# Mon Projet\n- Dossier : 2026-12-demo\n- Statut du projet : actif\n- Notes : intact\n";
        let archived = update_info_md_archived_status(input, true);
        assert_eq!(
            archived,
            "# Mon Projet\n- Dossier : 2026-12-demo\n- Statut du projet : archivé\n- Notes : intact\n"
        );
        let restored = update_info_md_archived_status(&archived, false);
        assert_eq!(restored, input);
    }
}
