//! Hybrid Google Drive editing bridge subsystem.
//!
//! Both `GoogleDriveApiV3Backend` (primary: OAuth 2.0 PKCE + REST API v3 +
//! resumable uploads + Google Docs -> Markdown export) and `DesktopFolderBackend`
//! (secondary/fallback: mounted Google Drive for Desktop) run through the exact
//! same `DriveSyncBackend` trait, lightweight editing-context pack, proposal
//! importer, 3-way sync engine, auto-sync loop, SQLite settings, UI, and CLI.

pub mod api_v3;
pub mod auto_sync;
pub mod backend;
pub mod desktop_folder;
pub mod editing_bridge;
pub mod engine;
pub mod oauth;
pub mod scope;
pub mod types;

use crate::storage::Database;
use backend::DriveSyncBackend;
use std::path::{Path, PathBuf};
pub use types::{
    ConflictPolicy, DriveBackendKind, DriveDetectionStatus, DriveProjectSyncState,
    GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION, GoogleDriveConfig, SyncApplyReport, SyncDirection,
    SyncPlan,
};

const CONFIG_SETTING_KEY: &str = "google_drive.config.v1";
const PROJECT_STATE_KEY_PREFIX: &str = "google_drive.project_state.v1.";

#[derive(Clone, Debug)]
pub struct QuickSyncResult {
    pub backend: DriveBackendKind,
    pub used_fallback: bool,
    pub fallback_reason: Option<String>,
    pub report: Option<SyncApplyReport>,
    pub unchanged_count: usize,
    pub conflict_count: usize,
}

pub fn load_config(database: &Database) -> Result<GoogleDriveConfig, String> {
    let Some(value) = database.setting_value(CONFIG_SETTING_KEY)? else {
        return Ok(GoogleDriveConfig::default());
    };
    let raw_version = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1);
    let mut config = serde_json::from_value::<GoogleDriveConfig>(value)
        .map_err(|error| format!("Configuration Google Drive illisible : {error}"))?;
    if raw_version < u64::from(GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION) {
        config.migrate_from_v1();
    }
    Ok(config.normalized())
}

pub fn save_config(database: &mut Database, config: &GoogleDriveConfig) -> Result<(), String> {
    let normalized = config.clone().normalized();
    let value = serde_json::to_value(&normalized).map_err(|error| {
        format!("Sérialisation de la configuration Google Drive impossible : {error}")
    })?;
    database.set_setting_value(CONFIG_SETTING_KEY, &value)
}

pub fn load_project_state(
    database: &Database,
    folder_id: &str,
) -> Result<Option<DriveProjectSyncState>, String> {
    let key = format!("{PROJECT_STATE_KEY_PREFIX}{folder_id}");
    let Some(value) = database.setting_value(&key)? else {
        return Ok(None);
    };
    serde_json::from_value::<DriveProjectSyncState>(value)
        .map(Some)
        .map_err(|error| format!("État Google Drive du projet {folder_id} illisible : {error}"))
}

pub fn save_project_state(
    database: &mut Database,
    state: &DriveProjectSyncState,
) -> Result<(), String> {
    let key = format!("{PROJECT_STATE_KEY_PREFIX}{}", state.folder_id);
    let value = serde_json::to_value(state)
        .map_err(|error| format!("Sérialisation de l’état Google Drive impossible : {error}"))?;
    database.set_setting_value(&key, &value)
}

pub fn detect_environment(config: &GoogleDriveConfig) -> DriveDetectionStatus {
    let secret_present = oauth::has_saved_client_secret();
    let token_present = oauth::has_saved_oauth_token();
    let mut status = desktop_folder::detect_google_drive_desktop(
        &config.desktop_root_path,
        secret_present,
        token_present,
    );
    if config.backend == DriveBackendKind::ApiV3 {
        status.summary = if config.api_v3_client_id.trim().is_empty() {
            if config.fallback_to_desktop && status.configured_root_accessible {
                "API Google Drive v3 non configurée (bascule secours Drive Desktop prête). Importe client_secret_*.json pour activer l’API v3.".to_owned()
            } else {
                "API Google Drive v3 sélectionnée : importe ton fichier client_secret_*.json (Application de bureau) pour activer OAuth.".to_owned()
            }
        } else if token_present {
            if config.fallback_to_desktop && status.configured_root_accessible {
                "API Google Drive v3 prête (+ bascule secours Drive Desktop active).".to_owned()
            } else {
                "API Google Drive v3 prête : session OAuth enregistrée dans le coffre Windows."
                    .to_owned()
            }
        } else {
            "API Google Drive v3 : Client ID configuré — clique sur « Connecter mon compte Google » pour autoriser l’accès.".to_owned()
        };
    }
    status
}

pub fn probe_config(config: &GoogleDriveConfig) -> Result<String, String> {
    let resolved = auto_sync::resolve_effective_backend(config)?;
    let message = resolved.backend.probe()?;
    if let Some(reason) = resolved.fallback_reason {
        Ok(format!("{message} ({reason})"))
    } else {
        Ok(message)
    }
}

pub fn import_oauth_client_json_into_config(
    database: &mut Database,
    json_path: &Path,
) -> Result<(GoogleDriveConfig, bool), String> {
    let (client_id, has_secret) = oauth::import_google_oauth_client_file(json_path)?;
    let mut config = load_config(database)?;
    config.api_v3_client_id = client_id;
    config.backend = DriveBackendKind::ApiV3;
    save_config(database, &config)?;
    Ok((config, has_secret))
}

pub fn connect_api_v3_interactive(config: &GoogleDriveConfig) -> Result<String, String> {
    let client_secret = oauth::load_client_secret()?;
    oauth::connect_interactive_loopback(&config.api_v3_client_id, client_secret.as_deref())?;
    let backend = api_v3::GoogleDriveApiV3Backend::new(
        &config.api_v3_client_id,
        &config.api_v3_root_folder_id,
        config.api_v3_convert_google_docs,
    );
    backend.probe()
}

pub fn disconnect_api_v3() -> Result<(), String> {
    oauth::clear_token_set()
}

pub fn plan_project_sync(
    folder_id: &str,
    direction_override: Option<SyncDirection>,
) -> Result<SyncPlan, String> {
    let database = Database::open()?;
    let config = load_config(&database)?;
    let state = load_project_state(&database, folder_id)?;
    let roots = scope::ProjectLocalRoots::discover_for_folder(folder_id)?;
    let direction = direction_override.unwrap_or(config.default_direction);
    if direction != SyncDirection::PullOnly {
        let _ = editing_bridge::refresh_project_editing_context(&roots, &config.scope);
    }
    let (plan, _, _) = auto_sync::plan_with_fallback(&roots, &config, state.as_ref(), direction)?;
    Ok(plan)
}

pub fn apply_project_sync(
    folder_id: &str,
    expected_plan_digest: Option<&str>,
    direction_override: Option<SyncDirection>,
    conflict_policy: ConflictPolicy,
) -> Result<SyncApplyReport, String> {
    let mut database = Database::open()?;
    let config = load_config(&database)?;
    let state = load_project_state(&database, folder_id)?;
    let roots = scope::ProjectLocalRoots::discover_for_folder(folder_id)?;
    let direction = direction_override.unwrap_or(config.default_direction);
    if direction != SyncDirection::PullOnly && expected_plan_digest.is_none() {
        let _ = editing_bridge::refresh_project_editing_context(&roots, &config.scope);
    }
    let (report, next_state, _, _) = auto_sync::apply_with_fallback(
        &roots,
        &config,
        state.as_ref(),
        expected_plan_digest,
        direction,
        conflict_policy,
    )?;
    save_project_state(&mut database, &next_state)?;
    Ok(report)
}

/// Runs a 1-click project refresh: regenerates the lightweight Gemini editing
/// context pack, computes the diff, and applies clean pushes/pulls immediately.
pub fn sync_project_now(
    folder_id: &str,
    direction_override: Option<SyncDirection>,
    conflict_policy: ConflictPolicy,
) -> Result<QuickSyncResult, String> {
    let mut database = Database::open()?;
    let config = load_config(&database)?;
    let state = load_project_state(&database, folder_id)?;
    let roots = scope::ProjectLocalRoots::discover_for_folder(folder_id)?;
    let direction = direction_override.unwrap_or(config.default_direction);
    if direction != SyncDirection::PullOnly {
        let _ = editing_bridge::refresh_project_editing_context(&roots, &config.scope);
    }
    sync_project_now_with_roots(
        &mut database,
        &roots,
        &config,
        state.as_ref(),
        direction,
        conflict_policy,
    )
}

fn sync_project_now_with_roots(
    database: &mut Database,
    roots: &scope::ProjectLocalRoots,
    config: &GoogleDriveConfig,
    state: Option<&DriveProjectSyncState>,
    direction: SyncDirection,
    conflict_policy: ConflictPolicy,
) -> Result<QuickSyncResult, String> {
    let (plan, used_fallback, fallback_reason) =
        auto_sync::plan_with_fallback(roots, config, state, direction)?;
    let has_applicable_conflicts =
        plan.conflict_count > 0 && conflict_policy != ConflictPolicy::Skip;
    if plan.push_count == 0 && plan.pull_count == 0 && !has_applicable_conflicts {
        return Ok(QuickSyncResult {
            backend: plan.backend,
            used_fallback,
            fallback_reason,
            report: None,
            unchanged_count: plan.unchanged_count,
            conflict_count: plan.conflict_count,
        });
    }

    let (report, next_state, apply_fallback, apply_reason) = auto_sync::apply_with_fallback(
        roots,
        config,
        state,
        Some(&plan.plan_digest),
        direction,
        conflict_policy,
    )?;
    save_project_state(database, &next_state)?;
    let conflict_count = report.skipped_conflicts.len();
    let backend = report.backend;
    Ok(QuickSyncResult {
        backend,
        used_fallback: used_fallback || apply_fallback,
        fallback_reason: apply_reason.or(fallback_reason),
        report: Some(report),
        unchanged_count: plan.unchanged_count,
        conflict_count,
    })
}

/// Opens the active project's Drive location using the effective hybrid backend
/// (web Drive folder for API v3, or local mounted folder in Explorer for Drive Desktop).
pub fn open_project_drive_target(
    config: &GoogleDriveConfig,
    folder_id: &str,
    project_title: &str,
) -> Result<String, String> {
    let (effective_kind, used_fallback) = match auto_sync::resolve_effective_backend(config) {
        Ok(resolved) => (resolved.backend.kind(), resolved.used_fallback),
        Err(_) => (config.backend, false),
    };
    let suffix = if used_fallback { " (secours)" } else { "" };
    match effective_kind {
        DriveBackendKind::ApiV3 => {
            let msg = open_project_web_drive(config, folder_id)?;
            Ok(format!("{msg}{suffix}"))
        }
        DriveBackendKind::DesktopFolder => {
            let db = Database::open()?;
            let state = load_project_state(&db, folder_id)?;
            let mirror_dir = resolve_project_desktop_mirror_dir(
                config,
                folder_id,
                project_title,
                state.as_ref(),
            )?;
            let target = if mirror_dir.is_dir() {
                mirror_dir
            } else {
                PathBuf::from(config.desktop_root_path.trim())
            };
            if !target.is_dir() {
                return Err(format!(
                    "Dossier Drive introuvable : {}. Lance d’abord une actualisation.",
                    target.display()
                ));
            }
            std::process::Command::new("explorer.exe")
                .arg(&target)
                .spawn()
                .map_err(|error| format!("Impossible d’ouvrir l’Explorateur : {error}"))?;
            Ok(format!("Dossier ouvert{suffix} : {}", target.display()))
        }
    }
}

pub fn open_project_web_drive(
    config: &GoogleDriveConfig,
    folder_id: &str,
) -> Result<String, String> {
    let db = Database::open()?;
    let state = load_project_state(&db, folder_id)?;
    let url = if let Some(remote_id) = state
        .as_ref()
        .and_then(|s| s.remote_folder_id.as_deref())
        .filter(|id| !id.trim().is_empty())
    {
        format!("https://drive.google.com/drive/folders/{remote_id}")
    } else if !config.api_v3_root_folder_id.trim().is_empty() {
        format!(
            "https://drive.google.com/drive/folders/{}",
            config.api_v3_root_folder_id.trim()
        )
    } else {
        "https://drive.google.com/drive/my-drive".to_owned()
    };
    oauth::open_in_system_browser(&url)?;
    Ok(format!("Ouvert dans le navigateur : {url}"))
}

pub fn resolve_project_desktop_mirror_dir(
    config: &GoogleDriveConfig,
    folder_id: &str,
    project_title: &str,
    state: Option<&DriveProjectSyncState>,
) -> Result<PathBuf, String> {
    let backend = desktop_folder::DesktopFolderBackend::new(&config.desktop_root_path)?;
    let folder_name = state
        .map(|s| s.remote_folder_name.as_str())
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| desktop_folder::sanitize_drive_folder_name(folder_id, project_title));
    backend.project_folder_path(&folder_name)
}

#[cfg(test)]
mod tests {
    use super::desktop_folder::sanitize_drive_folder_name;
    use super::oauth;
    use super::scope::ProjectLocalRoots;
    use super::types::{
        ConflictPolicy, DEFAULT_AUTO_SYNC_INTERVAL_SECS, DriveBackendKind, DriveProjectSyncState,
        GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION, GoogleDriveConfig, SyncDirection,
    };
    use super::{
        CONFIG_SETTING_KEY, load_config, load_project_state, save_config, save_project_state,
        sync_project_now_with_roots,
    };
    use crate::storage::Database;
    use std::fs;

    #[test]
    fn sanitize_drive_folder_name_preserves_folder_id_and_strips_windows_forbidden_chars() {
        assert_eq!(
            sanitize_drive_folder_name("00000016", "L'énigme : 8 min / 0 mobile?"),
            "00000016 - L'énigme _ 8 min _ 0 mobile_"
        );
        assert_eq!(
            sanitize_drive_folder_name("00000016", " ... "),
            "00000016"
        );
    }

    #[test]
    fn api_v3_pkce_authorize_url_uses_drive_scope_and_s256() {
        let url = oauth::build_pkce_authorize_url(
            "demo-client.apps.googleusercontent.com",
            "http://127.0.0.1:43123/oauth2/callback",
            "state123",
            "challengeXYZ",
        )
        .unwrap();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("auth%2Fdrive"));
        assert!(url.contains("code_challenge_method=S256"));
    }

    #[test]
    fn sqlite_persists_google_drive_config_and_migrates_v1_to_5min_editing_bridge() {
        let path = std::env::temp_dir().join(format!(
            "track-gdrive-db-{}.sqlite",
            uuid::Uuid::new_v4().simple()
        ));
        let mut db = Database::open_at(&path).unwrap();

        // Simulate legacy v1 config (60 s + raw media mirror enabled)
        let v1_json = serde_json::json!({
            "schema_version": 1,
            "backend": "api_v3",
            "fallback_to_desktop": true,
            "auto_sync_enabled": true,
            "auto_sync_interval_secs": 60,
            "desktop_root_path": r"G:\My Drive\TrackContent",
            "default_direction": "push_only",
            "api_v3_client_id": "demo-client.apps.googleusercontent.com",
            "scope": {
                "include_documents": true,
                "include_images_and_refs": true,
                "include_audio_and_voice": true,
                "include_flow_images": true,
                "include_light_previews": true,
                "include_broll": false,
                "max_media_file_mb": 50,
                "generate_gemini_index": true
            }
        });
        db.set_setting_value(CONFIG_SETTING_KEY, &v1_json).unwrap();

        let migrated = load_config(&db).unwrap();
        assert_eq!(migrated.schema_version, GOOGLE_DRIVE_CONFIG_SCHEMA_VERSION);
        assert_eq!(migrated.auto_sync_interval_secs, DEFAULT_AUTO_SYNC_INTERVAL_SECS);
        assert_eq!(migrated.api_v3_client_id, "demo-client.apps.googleusercontent.com");
        assert!(migrated.scope.export_editing_context);
        assert!(migrated.scope.export_contact_sheet);
        assert!(!migrated.scope.include_images_and_refs);
        assert!(!migrated.scope.include_audio_and_voice);
        assert!(!migrated.scope.include_flow_images);
        assert!(!migrated.scope.include_light_previews);

        let mut cfg = GoogleDriveConfig::default();
        assert_eq!(cfg.backend, DriveBackendKind::ApiV3);
        assert_eq!(cfg.auto_sync_interval_secs, 300);
        cfg.desktop_root_path = r"G:\Mon Drive\TrackContent".to_owned();
        cfg.scope.max_media_file_mb = 9999; // clamps to 500
        save_config(&mut db, &cfg).unwrap();

        let loaded = load_config(&db).unwrap();
        assert_eq!(loaded.desktop_root_path, r"G:\Mon Drive\TrackContent");
        assert_eq!(loaded.scope.max_media_file_mb, 500);

        let state = DriveProjectSyncState::for_project(
            "00000016",
            "projet-16",
            "Chevaline",
            "00000016 - Chevaline".to_owned(),
        );
        save_project_state(&mut db, &state).unwrap();
        let loaded_state = load_project_state(&db, "00000016").unwrap().unwrap();
        assert_eq!(loaded_state.remote_folder_name, "00000016 - Chevaline");

        drop(db);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn quick_sync_pushes_in_one_click_then_reports_up_to_date() {
        let root = std::env::temp_dir().join(format!(
            "track-gdrive-quick-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let project_dir = root.join("project").join("00000016");
        let drive_root = root.join("GoogleDrive").join("TrackContent");
        let db_path = root.join("test.sqlite");
        fs::create_dir_all(&project_dir).unwrap();
        fs::create_dir_all(&drive_root).unwrap();
        fs::write(
            project_dir.join("Info.md"),
            "- Identifiant Studio (`projectId`) : `projet-16`\n",
        )
        .unwrap();
        fs::write(project_dir.join("plan.md"), "# Quick sync\n").unwrap();

        let roots = ProjectLocalRoots {
            folder_id: "00000016".to_owned(),
            project_id: "projet-16".to_owned(),
            project_title: "QuickSync".to_owned(),
            project_dir,
            media_dir: None,
        };
        let config = GoogleDriveConfig {
            backend: DriveBackendKind::ApiV3,
            api_v3_client_id: String::new(),
            fallback_to_desktop: true,
            desktop_root_path: drive_root.display().to_string(),
            ..GoogleDriveConfig::default()
        };

        let mut db = Database::open_at(&db_path).unwrap();
        let first = sync_project_now_with_roots(
            &mut db,
            &roots,
            &config,
            None,
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert!(first.used_fallback);
        assert_eq!(first.backend, DriveBackendKind::DesktopFolder);
        assert_eq!(first.report.as_ref().unwrap().pushed_files.len(), 2);

        let saved_state = load_project_state(&db, "00000016").unwrap();
        let second = sync_project_now_with_roots(
            &mut db,
            &roots,
            &config,
            saved_state.as_ref(),
            SyncDirection::Bidirectional,
            ConflictPolicy::Skip,
        )
        .unwrap();
        assert!(second.report.is_none());
        assert_eq!(second.unchanged_count, 2);
        assert_eq!(second.conflict_count, 0);

        drop(db);
        let _ = fs::remove_dir_all(&root);
    }
}
