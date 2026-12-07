//! Automatic background synchronization and hybrid backend fallback
//! (Google Drive API v3 primary with seamless fallback to Google Drive Desktop).

use super::api_v3::GoogleDriveApiV3Backend;
use super::backend::DriveSyncBackend;
use super::desktop_folder::DesktopFolderBackend;
use super::editing_bridge;
use super::engine;
use super::oauth;
use super::scope::ProjectLocalRoots;
use super::types::{
    ConflictPolicy, DriveBackendKind, DriveProjectSyncState, GoogleDriveConfig, SyncApplyReport,
    SyncDirection, SyncPlan,
};
use super::{load_config, load_project_state, save_project_state};
use crate::storage::Database;

pub struct ResolvedBackend {
    pub backend: Box<dyn DriveSyncBackend>,
    pub used_fallback: bool,
    pub fallback_reason: Option<String>,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum AutoSyncOutcome {
    Disabled,
    NotReady,
    UpToDate {
        backend: DriveBackendKind,
        used_fallback: bool,
        unchanged_count: usize,
        conflict_count: usize,
    },
    Synced {
        report: SyncApplyReport,
        used_fallback: bool,
        fallback_reason: Option<String>,
    },
}

fn is_api_v3_ready(config: &GoogleDriveConfig) -> bool {
    !config.api_v3_client_id.trim().is_empty() && oauth::has_saved_oauth_token()
}

fn try_build_desktop_fallback(config: &GoogleDriveConfig) -> Option<DesktopFolderBackend> {
    if !config.fallback_to_desktop || config.desktop_root_path.trim().is_empty() {
        return None;
    }
    let backend = DesktopFolderBackend::new(&config.desktop_root_path).ok()?;
    backend.probe().ok()?;
    Some(backend)
}

/// Resolves the primary backend configured by the user, automatically falling
/// back to the secondary backend when `fallback_to_desktop` is enabled.
pub fn resolve_effective_backend(config: &GoogleDriveConfig) -> Result<ResolvedBackend, String> {
    match config.backend {
        DriveBackendKind::ApiV3 => {
            if is_api_v3_ready(config) {
                return Ok(ResolvedBackend {
                    backend: Box::new(GoogleDriveApiV3Backend::new(
                        &config.api_v3_client_id,
                        &config.api_v3_root_folder_id,
                        config.api_v3_convert_google_docs,
                    )),
                    used_fallback: false,
                    fallback_reason: None,
                });
            }
            if let Some(desktop) = try_build_desktop_fallback(config) {
                return Ok(ResolvedBackend {
                    backend: Box::new(desktop),
                    used_fallback: true,
                    fallback_reason: Some(
                        "API Google Drive v3 non connectée : bascule automatique sur Drive Desktop."
                            .to_owned(),
                    ),
                });
            }
            Ok(ResolvedBackend {
                backend: Box::new(GoogleDriveApiV3Backend::new(
                    &config.api_v3_client_id,
                    &config.api_v3_root_folder_id,
                    config.api_v3_convert_google_docs,
                )),
                used_fallback: false,
                fallback_reason: None,
            })
        }
        DriveBackendKind::DesktopFolder => {
            if let Ok(desktop) = DesktopFolderBackend::new(&config.desktop_root_path)
                && desktop.probe().is_ok()
            {
                return Ok(ResolvedBackend {
                    backend: Box::new(desktop),
                    used_fallback: false,
                    fallback_reason: None,
                });
            }
            if config.fallback_to_desktop && is_api_v3_ready(config) {
                return Ok(ResolvedBackend {
                    backend: Box::new(GoogleDriveApiV3Backend::new(
                        &config.api_v3_client_id,
                        &config.api_v3_root_folder_id,
                        config.api_v3_convert_google_docs,
                    )),
                    used_fallback: true,
                    fallback_reason: Some(
                        "Dossier Drive Desktop indisponible : bascule automatique sur API Google Drive v3."
                            .to_owned(),
                    ),
                });
            }
            let desktop = DesktopFolderBackend::new(&config.desktop_root_path)?;
            Ok(ResolvedBackend {
                backend: Box::new(desktop),
                used_fallback: false,
                fallback_reason: None,
            })
        }
    }
}

pub fn plan_with_fallback(
    roots: &ProjectLocalRoots,
    config: &GoogleDriveConfig,
    state: Option<&DriveProjectSyncState>,
    direction: SyncDirection,
) -> Result<(SyncPlan, bool, Option<String>), String> {
    let resolved = resolve_effective_backend(config)?;
    match engine::build_sync_plan(roots, resolved.backend.as_ref(), config, state, direction) {
        Ok(plan) => Ok((plan, resolved.used_fallback, resolved.fallback_reason)),
        Err(primary_err) => {
            if !resolved.used_fallback
                && resolved.backend.kind() == DriveBackendKind::ApiV3
                && let Some(desktop) = try_build_desktop_fallback(config)
            {
                let plan = engine::build_sync_plan(roots, &desktop, config, state, direction)?;
                return Ok((
                    plan,
                    true,
                    Some(format!(
                        "API v3 indisponible ({primary_err}) : bascule automatique sur Drive Desktop."
                    )),
                ));
            }
            Err(primary_err)
        }
    }
}

pub fn apply_with_fallback(
    roots: &ProjectLocalRoots,
    config: &GoogleDriveConfig,
    previous_state: Option<&DriveProjectSyncState>,
    expected_plan_digest: Option<&str>,
    direction: SyncDirection,
    conflict_policy: ConflictPolicy,
) -> Result<(SyncApplyReport, DriveProjectSyncState, bool, Option<String>), String> {
    let resolved = resolve_effective_backend(config)?;
    match engine::apply_sync_plan(
        roots,
        resolved.backend.as_ref(),
        config,
        previous_state,
        expected_plan_digest,
        direction,
        conflict_policy,
    ) {
        Ok((report, next_state)) => Ok((
            report,
            next_state,
            resolved.used_fallback,
            resolved.fallback_reason,
        )),
        Err(primary_err) => {
            if !resolved.used_fallback
                && resolved.backend.kind() == DriveBackendKind::ApiV3
                && let Some(desktop) = try_build_desktop_fallback(config)
            {
                let (report, next_state) = engine::apply_sync_plan(
                    roots,
                    &desktop,
                    config,
                    previous_state,
                    None,
                    direction,
                    conflict_policy,
                )?;
                return Ok((
                    report,
                    next_state,
                    true,
                    Some(format!(
                        "API v3 indisponible ({primary_err}) : bascule automatique sur Drive Desktop."
                    )),
                ));
            }
            Err(primary_err)
        }
    }
}

/// Runs a single safe automatic sync cycle for the given project folder:
/// - Does nothing if auto-sync is disabled or no backend is ready.
/// - Refreshes the lightweight Gemini editing context pack before planning.
/// - Applies clean pushes and pulls automatically with `ConflictPolicy::Skip`
///   so conflicts and `Info.md` are never overwritten silently.
pub fn run_auto_sync_cycle(folder_id: &str) -> Result<AutoSyncOutcome, String> {
    let mut database = Database::open()?;
    let config = load_config(&database)?;
    if !config.auto_sync_enabled {
        return Ok(AutoSyncOutcome::Disabled);
    }

    let api_ready = is_api_v3_ready(&config);
    let desktop_ready = !config.desktop_root_path.trim().is_empty()
        && DesktopFolderBackend::new(&config.desktop_root_path)
            .and_then(|b| b.probe())
            .is_ok();
    let any_ready = match config.backend {
        DriveBackendKind::ApiV3 => api_ready || (config.fallback_to_desktop && desktop_ready),
        DriveBackendKind::DesktopFolder => {
            desktop_ready || (config.fallback_to_desktop && api_ready)
        }
    };
    if !any_ready {
        return Ok(AutoSyncOutcome::NotReady);
    }

    let state = load_project_state(&database, folder_id)?;
    let roots = ProjectLocalRoots::discover_for_folder(folder_id)?;
    let direction = config.default_direction;
    if direction != SyncDirection::PullOnly {
        let _ = editing_bridge::refresh_project_editing_context(&roots, &config.scope);
    }

    run_auto_sync_with_roots(&mut database, &roots, &config, state.as_ref(), direction)
}

fn run_auto_sync_with_roots(
    database: &mut Database,
    roots: &ProjectLocalRoots,
    config: &GoogleDriveConfig,
    state: Option<&DriveProjectSyncState>,
    direction: SyncDirection,
) -> Result<AutoSyncOutcome, String> {
    let (plan, used_fallback, fallback_reason) =
        plan_with_fallback(roots, config, state, direction)?;
    if plan.push_count == 0 && plan.pull_count == 0 {
        return Ok(AutoSyncOutcome::UpToDate {
            backend: plan.backend,
            used_fallback,
            unchanged_count: plan.unchanged_count,
            conflict_count: plan.conflict_count,
        });
    }

    let (report, next_state, apply_fallback, apply_reason) = apply_with_fallback(
        roots,
        config,
        state,
        Some(&plan.plan_digest),
        direction,
        ConflictPolicy::Skip,
    )?;
    save_project_state(database, &next_state)?;
    Ok(AutoSyncOutcome::Synced {
        report,
        used_fallback: used_fallback || apply_fallback,
        fallback_reason: apply_reason.or(fallback_reason),
    })
}

#[cfg(test)]
mod tests {
    use super::{AutoSyncOutcome, resolve_effective_backend, run_auto_sync_with_roots};
    use crate::google_drive::load_project_state;
    use crate::google_drive::scope::ProjectLocalRoots;
    use crate::google_drive::types::{DriveBackendKind, GoogleDriveConfig, SyncDirection};
    use crate::storage::Database;
    use std::fs;

    #[test]
    fn fallback_switches_to_desktop_folder_when_api_v3_is_not_configured() {
        let root = std::env::temp_dir().join(format!(
            "track-gdrive-fallback-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let drive_root = root.join("GoogleDrive").join("TrackContent");
        fs::create_dir_all(&drive_root).unwrap();

        let config = GoogleDriveConfig {
            backend: DriveBackendKind::ApiV3,
            api_v3_client_id: String::new(),
            fallback_to_desktop: true,
            desktop_root_path: drive_root.display().to_string(),
            ..GoogleDriveConfig::default()
        };

        let resolved = resolve_effective_backend(&config).unwrap();
        assert!(resolved.used_fallback);
        assert_eq!(resolved.backend.kind(), DriveBackendKind::DesktopFolder);
        assert!(resolved.fallback_reason.is_some());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn auto_sync_cycle_pushes_new_files_then_reports_up_to_date() {
        let root = std::env::temp_dir().join(format!(
            "track-gdrive-autosync-{}",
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
        fs::write(project_dir.join("plan.md"), "# Script auto\n").unwrap();

        let roots = ProjectLocalRoots {
            folder_id: "00000016".to_owned(),
            project_id: "projet-16".to_owned(),
            project_title: "AutoSync".to_owned(),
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
        let first = run_auto_sync_with_roots(
            &mut db,
            &roots,
            &config,
            None,
            SyncDirection::Bidirectional,
        )
        .unwrap();
        match first {
            AutoSyncOutcome::Synced {
                report,
                used_fallback,
                ..
            } => {
                assert!(used_fallback);
                assert_eq!(report.pushed_files.len(), 2);
            }
            other => panic!("expected Synced outcome, got {other:?}"),
        }

        let saved_state = load_project_state(&db, "00000016").unwrap();
        let second = run_auto_sync_with_roots(
            &mut db,
            &roots,
            &config,
            saved_state.as_ref(),
            SyncDirection::Bidirectional,
        )
        .unwrap();
        match second {
            AutoSyncOutcome::UpToDate {
                unchanged_count,
                conflict_count,
                ..
            } => {
                assert_eq!(unchanged_count, 2);
                assert_eq!(conflict_count, 0);
            }
            other => panic!("expected UpToDate outcome, got {other:?}"),
        }

        drop(db);
        let _ = fs::remove_dir_all(&root);
    }
}
