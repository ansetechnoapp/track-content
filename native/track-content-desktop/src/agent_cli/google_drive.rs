//! Closed native CLI commands for hybrid Google Drive project synchronization.

use super::print_json;
use crate::google_drive::oauth;
use crate::google_drive::types::{ConflictPolicy, GoogleDriveConfig, SyncDirection};
use crate::storage::Database;
use serde_json::json;
use std::fs;
use std::path::Path;

pub(super) fn status() -> Result<(), String> {
    let database = Database::open()?;
    let config = crate::google_drive::load_config(&database)?;
    let detection = crate::google_drive::detect_environment(&config);
    let probe = crate::google_drive::probe_config(&config);
    let oauth_preview_ready = !config.api_v3_client_id.trim().is_empty()
        && oauth::build_pkce_authorize_url(
            &config.api_v3_client_id,
            "http://127.0.0.1:0/oauth2/callback",
            "preview",
            "preview-challenge",
        )
        .is_ok();

    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-status-v1",
        "config": config,
        "detection": detection,
        "probe_ok": probe.is_ok(),
        "probe_message": match probe {
            Ok(msg) => msg,
            Err(err) => err,
        },
        "api_v3_oauth_preview_ready": oauth_preview_ready,
    }))
}

pub(super) fn configure(request_path: &str) -> Result<(), String> {
    let path = Path::new(request_path);
    let raw = fs::read_to_string(path).map_err(|error| {
        format!("Impossible de lire le fichier de configuration {request_path} : {error}")
    })?;
    let incoming: GoogleDriveConfig = serde_json::from_str(&raw)
        .map_err(|error| format!("JSON de configuration Google Drive invalide : {error}"))?;
    let normalized = incoming.normalized();
    let mut database = Database::open()?;
    crate::google_drive::save_config(&mut database, &normalized)?;
    let detection = crate::google_drive::detect_environment(&normalized);
    let probe = crate::google_drive::probe_config(&normalized);

    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-configure-v1",
        "config": normalized,
        "detection": detection,
        "probe_ok": probe.is_ok(),
        "probe_message": match probe {
            Ok(msg) => msg,
            Err(err) => err,
        },
    }))
}

pub(super) fn import_oauth_client(client_json_path: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    let (config, has_secret) = crate::google_drive::import_oauth_client_json_into_config(
        &mut database,
        Path::new(client_json_path),
    )?;
    let detection = crate::google_drive::detect_environment(&config);
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-import-oauth-client-v1",
        "client_id": config.api_v3_client_id,
        "client_secret_stored_in_keyring": has_secret,
        "backend": config.backend,
        "detection": detection,
    }))
}

pub(super) fn auth_connect() -> Result<(), String> {
    let database = Database::open()?;
    let config = crate::google_drive::load_config(&database)?;
    let probe_message = crate::google_drive::connect_api_v3_interactive(&config)?;
    let detection = crate::google_drive::detect_environment(&config);
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-auth-connect-v1",
        "connected": true,
        "probe_message": probe_message,
        "detection": detection,
    }))
}

pub(super) fn auth_disconnect() -> Result<(), String> {
    crate::google_drive::disconnect_api_v3()?;
    let database = Database::open()?;
    let config = crate::google_drive::load_config(&database)?;
    let detection = crate::google_drive::detect_environment(&config);
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-auth-disconnect-v1",
        "connected": false,
        "detection": detection,
    }))
}

pub(super) fn plan(folder_id: &str, direction_arg: Option<&str>) -> Result<(), String> {
    let direction = match direction_arg {
        Some(raw) => Some(SyncDirection::parse_cli(raw)?),
        None => None,
    };
    let plan = crate::google_drive::plan_project_sync(folder_id, direction)?;
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-plan-v1",
        "confirmation_required": true,
        "apply_args": [
            "google-drive",
            "apply",
            plan.folder_id.clone(),
            plan.plan_digest.clone(),
            direction_arg.unwrap_or("bidirectional"),
            "--confirm"
        ],
        "plan": plan,
    }))
}

pub(super) fn apply(
    folder_id: &str,
    plan_digest: &str,
    direction_arg: Option<&str>,
    conflict_policy_arg: Option<&str>,
) -> Result<(), String> {
    if plan_digest.len() != 64 || !plan_digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(
            "Empreinte de plan invalide : indique les 64 caractères hexadécimaux retournés par `google-drive plan`."
                .to_owned(),
        );
    }
    let direction = match direction_arg {
        Some(raw) => Some(SyncDirection::parse_cli(raw)?),
        None => None,
    };
    let conflict_policy = match conflict_policy_arg {
        Some(raw) => ConflictPolicy::parse_cli(raw)?,
        None => ConflictPolicy::Skip,
    };
    let report = crate::google_drive::apply_project_sync(
        folder_id,
        Some(plan_digest),
        direction,
        conflict_policy,
    )?;
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-google-drive-apply-v1",
        "confirmed_in_cli": true,
        "report": report,
    }))
}
