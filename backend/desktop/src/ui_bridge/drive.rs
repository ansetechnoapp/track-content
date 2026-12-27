//! Handlers RPC dédiés au pont Google Drive / Gemini (`drive.*`) en parité 1:1 avec `google_drive_ui.rs`.

use super::handlers::{BridgeContext, load_project_lists};
use super::protocol::PushEvent;
use crate::storage::Database;
use crate::google_drive::editing_bridge::{
    import_proposal_for_folder, list_project_proposals_for_folder,
};
use crate::google_drive::{self, ConflictPolicy, GoogleDriveConfig};
use serde_json::{Value, json};

pub fn dispatch_drive(
    method: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Option<Result<Value, (&'static str, String)>> {
    match method {
        "drive.get_status" => Some(handle_drive_status(params, context)),
        "drive.update_config" => Some(handle_drive_update_config(params, events)),
        "drive.probe" => Some(handle_drive_probe()),
        "drive.import_oauth_json" => Some(handle_drive_import_oauth_json(events)),
        "drive.oauth_connect" => Some(handle_drive_oauth_connect(params, events)),
        "drive.pick_root_folder" => Some(handle_drive_pick_root_folder()),
        "drive.sync_now" => Some(handle_drive_sync_now(params, context, events)),
        "drive.open_target" => Some(handle_drive_open_target(params, context)),
        "drive.disconnect" => Some(handle_drive_disconnect(params, context, events)),
        "drive.proposals.list" => Some(handle_drive_proposals_list(params, context)),
        "drive.proposals.import" => Some(handle_drive_proposals_import(params, context, events)),
        _ => None,
    }
}

fn parse_probe_identity(message: &str) -> Option<String> {
    for token in message.split_whitespace() {
        let trimmed = token.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | '.' | ';' | ':'));
        if trimmed.contains('@') && trimmed.len() >= 5 {
            return Some(trimmed.to_owned());
        }
    }
    None
}

fn resolve_optional_active_project(
    params: &Value,
    context: &BridgeContext,
) -> Option<(String, String)> {
    if let Some(folder_id) = params
        .get("folderId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let title = params
            .get("projectTitle")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        return Some((folder_id.to_owned(), title));
    }

    let active_project_id = {
        let state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_project_id.clone()
    };
    if active_project_id.is_empty() {
        return None;
    }
    let database = Database::open().ok()?;
    let (active, archived) = load_project_lists(&database).ok()?;
    active
        .iter()
        .chain(archived.iter())
        .find(|row| row.project_id == active_project_id)
        .map(|row| (row.folder_id.clone(), row.title.clone()))
}

fn resolve_folder_id_for_request(
    params: &Value,
    context: &BridgeContext,
) -> Result<(String, String), (&'static str, String)> {
    if let Some(found) = resolve_optional_active_project(params, context) {
        return Ok(found);
    }
    let active_project_id = {
        let state = context
            .session
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.active_project_id.clone()
    };
    if active_project_id.is_empty() {
        Err((
            "no_active_project",
            "Sélectionne d’abord un projet actif.".to_owned(),
        ))
    } else {
        Err((
            "project_not_found",
            "Le dossier canonique du projet actif est introuvable.".to_owned(),
        ))
    }
}

fn build_status_payload(
    database: &Database,
    config: &GoogleDriveConfig,
    active_project: Option<(String, String)>,
) -> Value {
    let detection = google_drive::detect_environment(config);
    let (active_folder_id, active_project_title, project_state, proposals) =
        if let Some((folder_id, title)) = active_project {
            let state = google_drive::load_project_state(database, &folder_id)
                .ok()
                .flatten();
            let proposals = list_project_proposals_for_folder(&folder_id)
                .unwrap_or_default();
            (Some(folder_id), Some(title), state, proposals)
        } else {
            (None, None, None, Vec::new())
        };

    json!({
        "config": config,
        "detection": detection,
        "activeFolderId": active_folder_id,
        "activeProjectTitle": active_project_title,
        "projectState": project_state,
        "proposals": proposals,
    })
}

fn apply_config_updates(config: &mut GoogleDriveConfig, params: &Value) -> Result<(), (&'static str, String)> {
    if let Some(backend) = params.get("backend").and_then(Value::as_str) {
        config.backend = match backend.trim() {
            "desktop_folder" => google_drive::DriveBackendKind::DesktopFolder,
            _ => google_drive::DriveBackendKind::ApiV3,
        };
    }
    if let Some(enabled) = params.get("autoSyncEnabled").and_then(Value::as_bool) {
        config.auto_sync_enabled = enabled;
    }
    if let Some(interval) = params.get("autoSyncIntervalSecs").and_then(Value::as_u64) {
        config.auto_sync_interval_secs = interval;
    }
    if let Some(fallback) = params.get("fallbackToDesktop").and_then(Value::as_bool) {
        config.fallback_to_desktop = fallback;
    }
    if let Some(root_path) = params.get("desktopRootPath").and_then(Value::as_str) {
        config.desktop_root_path = root_path.trim().to_owned();
    }
    if let Some(client_id) = params.get("apiV3ClientId").and_then(Value::as_str) {
        config.api_v3_client_id = client_id.trim().to_owned();
    }
    if let Some(folder_id) = params.get("apiV3RootFolderId").and_then(Value::as_str) {
        config.api_v3_root_folder_id = folder_id.trim().to_owned();
    }
    if let Some(convert_docs) = params.get("apiV3ConvertGoogleDocs").and_then(Value::as_bool) {
        config.api_v3_convert_google_docs = convert_docs;
    }
    if let Some(scope) = params.get("scope").and_then(Value::as_object) {
        if let Some(v) = scope.get("export_editing_context").and_then(Value::as_bool) {
            config.scope.export_editing_context = v;
        }
        if let Some(v) = scope.get("export_contact_sheet").and_then(Value::as_bool) {
            config.scope.export_contact_sheet = v;
        }
        if let Some(v) = scope.get("include_documents").and_then(Value::as_bool) {
            config.scope.include_documents = v;
        }
        if let Some(v) = scope.get("generate_gemini_index").and_then(Value::as_bool) {
            config.scope.generate_gemini_index = v;
        }
    }
    if let Some(secret) = params
        .get("apiV3ClientSecret")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        google_drive::oauth::save_client_secret(secret)
            .map_err(|error| ("drive_secret_save_failed", error))?;
    }
    Ok(())
}

pub fn handle_drive_status(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let config =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;
    let active_project = resolve_optional_active_project(params, context);
    Ok(build_status_payload(&database, &config, active_project))
}

pub fn handle_drive_update_config(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let mut config =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;

    apply_config_updates(&mut config, params)?;

    google_drive::save_config(&mut database, &config)
        .map_err(|error| ("drive_save_failed", error))?;
    let saved =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;
    let payload = build_status_payload(&database, &saved, None);
    events.push(PushEvent::new("drive.changed", payload.clone()));
    Ok(payload)
}

pub fn handle_drive_probe() -> Result<Value, (&'static str, String)> {
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let config =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;
    let message =
        google_drive::probe_config(&config).map_err(|error| ("drive_probe_failed", error))?;
    let account_email = parse_probe_identity(&message);
    Ok(json!({
        "message": message,
        "accountEmail": account_email,
    }))
}

pub fn handle_drive_import_oauth_json(
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON OAuth Google", &["json"])
        .pick_file()
    else {
        return Ok(json!({ "cancelled": true }));
    };

    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (config, has_secret) =
        google_drive::import_oauth_client_json_into_config(&mut database, &path)
            .map_err(|error| ("drive_import_oauth_failed", error))?;
    let detection = google_drive::detect_environment(&config);
    let message = if has_secret {
        "Identifiants OAuth Google importés (Client ID + Client Secret).".to_owned()
    } else {
        "Client ID OAuth Google importé.".to_owned()
    };
    let payload = json!({
        "cancelled": false,
        "config": config,
        "detection": detection,
        "hasSecret": has_secret,
        "message": message,
    });
    events.push(PushEvent::new("drive.changed", payload.clone()));
    Ok(payload)
}

pub fn handle_drive_oauth_connect(
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let mut database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let mut config =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;

    apply_config_updates(&mut config, params)?;
    google_drive::save_config(&mut database, &config)
        .map_err(|error| ("drive_save_failed", error))?;
    let saved =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;

    let message = google_drive::connect_api_v3_interactive(&saved)
        .map_err(|error| ("drive_oauth_connect_failed", error))?;
    let account_email = parse_probe_identity(&message);
    let detection = google_drive::detect_environment(&saved);
    let payload = json!({
        "config": saved,
        "detection": detection,
        "message": message,
        "accountEmail": account_email,
    });
    events.push(PushEvent::new("drive.changed", payload.clone()));
    Ok(payload)
}

pub fn handle_drive_pick_root_folder() -> Result<Value, (&'static str, String)> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Choisir le dossier racine Google Drive pour Track Content")
        .pick_folder()
    else {
        return Ok(json!({ "cancelled": true }));
    };
    Ok(json!({
        "cancelled": false,
        "path": path.display().to_string(),
    }))
}

pub fn handle_drive_sync_now(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let (folder_id, _) = resolve_folder_id_for_request(params, context)?;
    let quick = google_drive::sync_project_now(&folder_id, None, ConflictPolicy::Skip)
        .map_err(|error| ("drive_sync_failed", error))?;
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let project_state = google_drive::load_project_state(&database, &folder_id)
        .ok()
        .flatten();
    let proposals =
        list_project_proposals_for_folder(&folder_id).unwrap_or_default();
    let payload = json!({
        "folderId": folder_id,
        "backend": quick.backend,
        "usedFallback": quick.used_fallback,
        "fallbackReason": quick.fallback_reason,
        "unchangedCount": quick.unchanged_count,
        "conflictCount": quick.conflict_count,
        "report": quick.report,
        "projectState": project_state,
        "proposals": proposals,
    });
    events.push(PushEvent::new("drive.synced", payload.clone()));
    Ok(payload)
}

pub fn handle_drive_open_target(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let (folder_id, title) = resolve_folder_id_for_request(params, context)?;
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let config =
        google_drive::load_config(&database).map_err(|error| ("drive_config_failed", error))?;
    let message = google_drive::open_project_drive_target(&config, &folder_id, &title)
        .map_err(|error| ("drive_open_failed", error))?;
    Ok(json!({ "message": message }))
}

pub fn handle_drive_disconnect(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    google_drive::disconnect_api_v3().map_err(|error| ("drive_disconnect_failed", error))?;
    let status = handle_drive_status(params, context)?;
    events.push(PushEvent::new("drive.changed", status.clone()));
    Ok(status)
}

pub fn handle_drive_proposals_list(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let (folder_id, _) = resolve_folder_id_for_request(params, context)?;
    let proposals = list_project_proposals_for_folder(&folder_id)
        .map_err(|error| ("drive_proposals_list_failed", error))?;
    Ok(json!({
        "folderId": folder_id,
        "proposals": proposals,
    }))
}

pub fn handle_drive_proposals_import(
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> Result<Value, (&'static str, String)> {
    let (folder_id, _) = resolve_folder_id_for_request(params, context)?;
    let file_name = params
        .get("fileName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or((
            "invalid_file_name",
            "Nom de fichier de proposition Gemini manquant.".to_owned(),
        ))?;

    let receipt = import_proposal_for_folder(&folder_id, file_name)
        .map_err(|error| ("drive_proposal_import_failed", error))?;
    let proposals =
        list_project_proposals_for_folder(&folder_id).unwrap_or_default();
    let payload = json!({
        "folderId": folder_id,
        "receipt": receipt,
        "proposals": proposals,
    });
    events.push(PushEvent::new("drive.proposal_imported", payload.clone()));
    events.push(PushEvent::new(
        "studio.composition.updated",
        json!({ "folderId": folder_id }),
    ));
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_probe_identity_extracts_email() {
        assert_eq!(
            parse_probe_identity("Connecté en tant que alice@example.com (Google Drive)"),
            Some("alice@example.com".to_owned())
        );
        assert_eq!(parse_probe_identity("Aucun compte"), None);
    }

    #[test]
    fn apply_config_updates_maps_all_fields_and_clamps_interval() {
        let mut config = GoogleDriveConfig::default();
        let params = json!({
            "backend": "desktop_folder",
            "autoSyncEnabled": false,
            "autoSyncIntervalSecs": 15,
            "fallbackToDesktop": false,
            "desktopRootPath": "  G:\\Mon Drive\\TrackContent  ",
            "apiV3ClientId": "client-123",
            "apiV3RootFolderId": "folder-456",
            "apiV3ConvertGoogleDocs": false,
            "scope": {
                "export_editing_context": false,
                "export_contact_sheet": true,
                "include_documents": false,
                "generate_gemini_index": true,
            }
        });
        apply_config_updates(&mut config, &params).expect("update should succeed");
        let normalized = config.normalized();
        assert_eq!(
            normalized.backend,
            google_drive::DriveBackendKind::DesktopFolder
        );
        assert!(!normalized.auto_sync_enabled);
        assert_eq!(normalized.auto_sync_interval_secs, 60);
        assert!(!normalized.fallback_to_desktop);
        assert_eq!(normalized.desktop_root_path, "G:\\Mon Drive\\TrackContent");
        assert_eq!(normalized.api_v3_client_id, "client-123");
        assert_eq!(normalized.api_v3_root_folder_id, "folder-456");
        assert!(!normalized.api_v3_convert_google_docs);
        assert!(!normalized.scope.export_editing_context);
        assert!(normalized.scope.export_contact_sheet);
        assert!(!normalized.scope.include_documents);
        assert!(normalized.scope.generate_gemini_index);
    }
}
