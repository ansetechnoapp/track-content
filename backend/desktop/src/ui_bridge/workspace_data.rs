//! Lot 2 domain handlers: Home/Copilote summaries, Dossiers, Code & Artefacts (Voie B), and local diagnostics.

use crate::editing_studio::{
    ArtifactCreativeRole, ProjectArtifactRoots, StudioStore, classify_project_artifact_at,
    delete_artifact_direct_at, discover_render_locks, project_title_from_info,
    scan_project_code_artifacts_at, verify_live_project_quiet,
};
use crate::storage::Database;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
#[cfg(windows)]
use std::process::Command;

const UI_V2_OPERATOR: &str = "ui_v2";
const CODE_PREVIEW_LIMIT: u64 = 512 * 1024;
const HOME_HISTORY_PAGE_LIMIT: usize = 200;

/// Lecture seule SSOT du plan actif (`active_plans` + `active_plan_steps`) pour aligner
/// `Accueil agents` avec `Plan & Atelier` sans jamais déclencher d'écriture SQLite.
fn load_active_planner_dashboard_plan(database: &Database, project_id: &str) -> Option<Value> {
    let (plan_id, title, status): (String, String, String) = database
        .connection
        .query_row(
            "SELECT plan_id, title, status FROM active_plans WHERE project_id = ?1 ORDER BY updated_at_ms DESC LIMIT 1",
            rusqlite::params![project_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .ok()?;

    let mut stmt = database
        .connection
        .prepare(
            "SELECT step_id, order_index, phase, title, status FROM active_plan_steps WHERE plan_id = ?1 ORDER BY order_index ASC",
        )
        .ok()?;
    let rows = stmt
        .query_map(rusqlite::params![&plan_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .ok()?;

    let mut completed = 0usize;
    let mut running = 0usize;
    let mut awaiting_review = 0usize;
    let mut needs_attention = 0usize;
    let mut waiting = 0usize;
    let mut tasks = Vec::new();

    for row in rows.flatten() {
        let (step_id, order_index, phase, step_title, raw_status) = row;
        let mapped_status = match raw_status.as_str() {
            "done" | "skipped" => {
                completed += 1;
                "completed"
            }
            "active" => {
                running += 1;
                "running"
            }
            "waiting_human" => {
                awaiting_review += 1;
                "awaiting_review"
            }
            "blocked" => {
                needs_attention += 1;
                "blocked"
            }
            _ => {
                waiting += 1;
                "pending"
            }
        };
        tasks.push(json!({
            "task_id": step_id,
            "title": format!("{order_index:02} · {step_title}"),
            "status": mapped_status,
            "phase": phase,
        }));
    }

    Some(json!({
        "source": "active_planner",
        "runId": plan_id,
        "title": title,
        "recipe": "Plan Actif",
        "status": status,
        "total": tasks.len(),
        "completed": completed,
        "running": running,
        "awaitingReview": awaiting_review,
        "needsAttention": needs_attention,
        "waiting": waiting,
        "tasks": tasks,
    }))
}

pub fn handle_home_summary(project_id: &str) -> Result<Value, (&'static str, String)> {
    let database = Database::open().map_err(|error| ("db_open_failed", error))?;
    let (script_runs, scripts_total) = read_recent_agent_script_runs(HOME_HISTORY_PAGE_LIMIT);
    let active_script_count = script_runs
        .iter()
        .filter(|run| {
            run.get("status")
                .and_then(Value::as_str)
                .is_some_and(|status| matches!(status, "queued" | "running"))
        })
        .count();

    let (active_projects, registry_projects) =
        super::handlers::load_project_lists(&database).unwrap_or_default();
    let active_project = active_projects
        .iter()
        .find(|project| project.project_id == project_id);
    let active_registry = registry_projects
        .iter()
        .find(|project| project.project_id == project_id);
    let is_diagnostic_fixture = active_project.is_some_and(|active| {
        active.project_id == "gui-fixture"
            && active.draft_id.as_deref() == Some("GUI-FIXTURE-DRAFT")
    });
    let project_kind = if is_diagnostic_fixture {
        "fixture"
    } else if active_project.is_some() {
        "active"
    } else if active_registry.is_some() {
        "registry_only"
    } else {
        "none"
    };
    let project_context = json!({
        "projectKind": project_kind,
        "hasBusinessData": active_project.is_some(),
        "projectId": project_id,
        "title": active_project
            .map(|p| p.title.as_str())
            .or_else(|| active_registry.map(|p| p.title.as_str()))
            .unwrap_or(""),
        "folderId": active_project
            .map(|p| p.folder_id.as_str())
            .unwrap_or(""),
        "draftId": active_project
            .and_then(|p| p.draft_id.as_deref())
            .or_else(|| active_registry.and_then(|p| p.draft_id.as_deref())),
    });

    if project_id.trim().is_empty() {
        return Ok(json!({
            "projectId": "",
            "projectContext": project_context,
            "counts": {
                "operationsTotal": 0,
                "artifactsTotal": 0,
                "scriptsTotal": scripts_total,
                "activeScripts": active_script_count,
                "unresolvedIssues": 0,
                "recentPlansTotal": 0,
            },
            "dashboardPlan": Value::Null,
            "planRuns": [],
            "recentPlanRuns": [],
            "operations": [],
            "artifacts": [],
            "scriptRuns": script_runs,
            "scriptBridgeAvailable": true,
            "studioSnapshot": Value::Null,
            "issues": [],
        }));
    }

    let (operations_total, artifacts_total) = database
        .project_result_counts(project_id)
        .unwrap_or((0, 0));
    let operations = database
        .operation_summaries_page(project_id, 0, HOME_HISTORY_PAGE_LIMIT)
        .unwrap_or_default();
    let artifacts = database
        .artifact_summaries_page(project_id, 0, HOME_HISTORY_PAGE_LIMIT)
        .unwrap_or_default();

    let all_runs = database.recent_runs().unwrap_or_default();
    let project_runs: Vec<_> = all_runs
        .iter()
        .filter(|run| run.project_id.as_deref() == Some(project_id))
        .cloned()
        .collect();
    let recent_plan_runs: Vec<_> = project_runs.iter().take(3).cloned().collect();
    let active_planner_plan = load_active_planner_dashboard_plan(&database, project_id);
    let has_active_planner_plan = active_planner_plan.is_some();
    let dashboard_plan = active_planner_plan.or_else(|| {
        project_runs
            .first()
            .and_then(|run| database.load_plan(&run.run_id).ok())
            .map(|plan| {
                let mut completed = 0usize;
                let mut running = 0usize;
                let mut awaiting_review = 0usize;
                let mut needs_attention = 0usize;
                let mut waiting = 0usize;
                for task in &plan.tasks {
                    match task.status.as_str() {
                        "completed" => completed += 1,
                        "running" | "in_progress" => running += 1,
                        "awaiting_review" => awaiting_review += 1,
                        "failed" | "blocked" | "needs_attention" => needs_attention += 1,
                        _ => waiting += 1,
                    }
                }
                json!({
                    "runId": plan.run_id,
                    "title": plan.project_title,
                    "recipe": plan.recipe_id,
                    "status": plan.status,
                    "total": plan.tasks.len(),
                    "completed": completed,
                    "running": running,
                    "awaitingReview": awaiting_review,
                    "needsAttention": needs_attention,
                    "waiting": waiting,
                    "tasks": plan.tasks,
                })
            })
    });

    let mut issues = Vec::new();
    if let Some(plan_val) = &dashboard_plan
        && let Some(tasks) = plan_val.get("tasks").and_then(Value::as_array)
    {
        for task in tasks {
            let status = task.get("status").and_then(Value::as_str).unwrap_or("");
            if matches!(status, "failed" | "blocked" | "needs_attention" | "awaiting_review") {
                let title = task.get("title").and_then(Value::as_str).unwrap_or("Tâche");
                let id = task.get("task_id").and_then(Value::as_str).unwrap_or("");
                issues.push(json!({
                    "kind": "plan_task",
                    "id": id,
                    "label": format!("{title} · {status}"),
                    "status": status,
                }));
            }
        }
    }
    for operation in &operations {
        if matches!(
            operation.status.as_str(),
            "failed" | "blocked" | "interrupted"
        ) {
            issues.push(json!({
                "kind": "operation",
                "id": operation.operation_id,
                "label": format!("{} · {}", operation.tool_id, operation.status),
                "status": operation.status,
            }));
        }
    }
    for (idx, run) in script_runs.iter().enumerate() {
        if !script_run_is_unresolved(run, &script_runs[..idx]) {
            continue;
        }
        let status = run.get("status").and_then(Value::as_str).unwrap_or("");
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or("script");
        let error = run
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("validation en échec");
        issues.push(json!({
            "kind": "script",
            "id": run.get("runId").and_then(Value::as_str).unwrap_or(""),
            "label": format!("{script_id} · {error}"),
            "status": status,
        }));
    }

    Ok(json!({
        "projectId": project_id,
        "projectContext": project_context,
        "counts": {
            "operationsTotal": operations_total,
            "artifactsTotal": artifacts_total,
            "scriptsTotal": scripts_total,
            "activeScripts": active_script_count,
            "unresolvedIssues": issues.len(),
            "recentPlansTotal": recent_plan_runs.len().max(usize::from(has_active_planner_plan)),
        },
        "dashboardPlan": dashboard_plan,
        "planRuns": project_runs,
        "recentPlanRuns": recent_plan_runs,
        "operations": operations,
        "artifacts": artifacts,
        "scriptRuns": script_runs,
        "scriptBridgeAvailable": true,
        "studioSnapshot": super::home::build_studio_snapshot(project_id),
        "issues": issues,
    }))
}

fn script_run_is_unresolved(run: &Value, newer_runs: &[Value]) -> bool {
    let status = run.get("status").and_then(Value::as_str).unwrap_or("");
    if !matches!(status, "failed" | "blocked") {
        return false;
    }
    let script_id = run.get("scriptId").and_then(Value::as_str).unwrap_or("");
    if script_id == "project.registry-sync" {
        let later_completed = newer_runs.iter().any(|newer| {
            newer.get("scriptId").and_then(Value::as_str) == Some("project.registry-sync")
                && newer.get("status").and_then(Value::as_str) == Some("completed")
        });
        if later_completed {
            return false;
        }
    }
    true
}

fn read_recent_agent_script_runs(limit: usize) -> (Vec<Value>, usize) {
    let mut candidate_dirs = Vec::new();
    if let Ok(desktop_root) = crate::desktop_data::root() {
        candidate_dirs.push(desktop_root.join("agent-script-runs"));
    }
    if let Some(local_root) = crate::desktop_data::local_root_os().map(PathBuf::from) {
        let alt = local_root.join("TrackContent/Desktop/agent-script-runs");
        if !candidate_dirs.contains(&alt) {
            candidate_dirs.push(alt);
        }
    }

    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let mut seen_names = HashSet::new();
    for runs_dir in candidate_dirs {
        let Ok(entries) = fs::read_dir(&runs_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !seen_names.insert(file_name.to_owned()) {
                continue;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            files.push((modified, path));
        }
    }
    files.sort_by(|left, right| right.0.cmp(&left.0));
    let total_count = files.len();

    let mut runs = Vec::new();
    for (_, path) in files.into_iter().take(limit) {
        if let Ok(raw) = fs::read_to_string(&path)
            && raw.len() <= 512 * 1024
            && let Ok(value) = serde_json::from_str::<Value>(&raw)
            && value.is_object()
        {
            runs.push(value);
        }
    }
    (runs, total_count)
}

pub fn handle_dossier_load(folder_id: &str) -> Result<Value, (&'static str, String)> {
    let trimmed = folder_id.trim();
    if trimmed.is_empty() {
        return Err(("invalid_params", "Aucun dossier projet actif.".to_owned()));
    }
    let store = crate::dossiers::DossierStore::discover()
        .map_err(|error| ("dossier_store_failed", error))?;
    let view = store
        .load(trimmed)
        .map_err(|error| ("dossier_load_failed", error))?;

    let prompts: Vec<Value> = view
        .prompt_files
        .iter()
        .map(|prompt| {
            json!({
                "fileName": prompt.file_name,
                "title": prompt.title,
                "content": prompt.content,
                "isScene": prompt.is_scene,
            })
        })
        .collect();

    Ok(json!({
        "project": {
            "folderId": view.summary.folder_id,
            "title": view.summary.title,
            "contentType": view.summary.content_type,
        },
        "documents": view.documents,
        "prompts": prompts,
        "revisionsCount": view.revisions.len(),
        "usersSha256": view.users_sha256,
    }))
}

pub fn handle_dossier_list() -> Result<Value, (&'static str, String)> {
    let store = crate::dossiers::DossierStore::discover()
        .map_err(|error| ("dossier_store_failed", error))?;
    let summaries = store
        .list()
        .map_err(|error| ("dossier_list_failed", error))?;
    let items: Vec<Value> = summaries
        .into_iter()
        .map(|s| {
            json!({
                "folderId": s.folder_id,
                "title": s.title,
                "contentType": s.content_type,
            })
        })
        .collect();
    Ok(json!({ "dossiers": items }))
}

pub fn handle_dossier_save_users(
    folder_id: &str,
    params: &Value,
) -> Result<Value, (&'static str, String)> {
    let trimmed = folder_id.trim();
    if trimmed.is_empty() {
        return Err(("invalid_params", "Aucun dossier projet actif.".to_owned()));
    }
    let content = params
        .get("content")
        .and_then(Value::as_str)
        .ok_or(("invalid_params", "Paramètre content requis.".to_owned()))?;
    let expected_sha256 = required_str(params, "expectedSha256")?;
    let store = crate::dossiers::DossierStore::discover()
        .map_err(|error| ("dossier_store_failed", error))?;
    let outcome = store
        .save_user_notes(trimmed, content, expected_sha256)
        .map_err(|error| ("dossier_save_failed", error))?;
    match outcome {
        crate::dossiers::SaveUserNotesResult::Saved { sha256 } => Ok(json!({
            "saved": true,
            "conflict": false,
            "sha256": sha256,
        })),
        crate::dossiers::SaveUserNotesResult::Conflict {
            current_content,
            current_sha256,
        } => Ok(json!({
            "saved": false,
            "conflict": true,
            "currentContent": current_content,
            "currentSha256": current_sha256,
        })),
    }
}

pub fn handle_artifacts_scan(project_id: &str) -> Result<Value, (&'static str, String)> {
    if project_id.trim().is_empty() {
        return Err(("no_active_project", "Sélectionne un projet actif.".to_owned()));
    }
    let roots = ProjectArtifactRoots::for_project_id(project_id)
        .map_err(|error| ("artifact_roots_failed", error))?;
    let project_title = project_title_from_info(&roots);
    let (compositions, timeline_verified, warning) = load_project_compositions(&roots.project_id);
    let render_locks =
        discover_render_locks(&roots).map_err(|error| ("render_locks_failed", error))?;
    let mut snapshot = scan_project_code_artifacts_at(
        &roots,
        &project_title,
        &compositions,
        timeline_verified,
        false,
        render_locks,
    )
    .map_err(|error| ("artifact_scan_failed", error))?;
    if let Some(warning) = warning {
        snapshot.warnings.push(warning);
    }
    serde_json::to_value(snapshot)
        .map_err(|error| ("serialize_failed", format!("Sérialisation scan impossible : {error}")))
}

pub fn handle_artifacts_classify(params: &Value) -> Result<Value, (&'static str, String)> {
    let project_id = required_str(params, "projectId")?;
    let relative_path = required_str(params, "relativePath")?;
    validate_relative_path(relative_path)?;
    let role_value = params
        .get("creativeRole")
        .cloned()
        .ok_or(("invalid_params", "Paramètre creativeRole requis.".to_owned()))?;
    let creative_role: ArtifactCreativeRole =
        serde_json::from_value(role_value).map_err(|error| {
            (
                "invalid_creative_role",
                format!("Rôle créatif invalide : {error}"),
            )
        })?;

    let roots = ProjectArtifactRoots::for_project_id(project_id)
        .map_err(|error| ("artifact_roots_failed", error))?;
    let project_title = project_title_from_info(&roots);
    let (compositions, timeline_verified, _) = load_project_compositions(&roots.project_id);
    classify_project_artifact_at(
        &roots,
        relative_path,
        creative_role,
        UI_V2_OPERATOR,
        &compositions,
        timeline_verified,
        &project_title,
    )
    .map_err(|error| ("artifact_classify_failed", error))?;

    let snapshot = handle_artifacts_scan(&roots.project_id)?;
    Ok(json!({
        "classified": true,
        "relativePath": relative_path,
        "creativeRole": creative_role,
        "snapshot": snapshot,
    }))
}

pub fn handle_artifacts_purge(params: &Value) -> Result<Value, (&'static str, String)> {
    if params.get("confirm").and_then(Value::as_bool) != Some(true) {
        return Err((
            "confirmation_required",
            "Confirmation explicite requise pour purger cet artefact.".to_owned(),
        ));
    }
    let project_id = required_str(params, "projectId")?;
    let relative_path = required_str(params, "relativePath")?;
    validate_relative_path(relative_path)?;
    let creative_role: Option<ArtifactCreativeRole> = params
        .get("creativeRole")
        .cloned()
        .map(serde_json::from_value)
        .transpose()
        .map_err(|error| ("invalid_creative_role", format!("Rôle invalide : {error}")))?;
    let expected_sha256 = params
        .get("expectedSha256")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let expected_size = params.get("expectedSizeBytes").and_then(Value::as_u64);

    let roots = ProjectArtifactRoots::for_project_id(project_id)
        .map_err(|error| ("artifact_roots_failed", error))?;
    let project_title = project_title_from_info(&roots);
    let (compositions, timeline_verified, _) = load_project_compositions(&roots.project_id);
    if !timeline_verified {
        return Err((
            "timeline_unverified",
            "Les chronologies du projet ne sont pas vérifiées ; purge bloquée par sécurité."
                .to_owned(),
        ));
    }
    verify_live_project_quiet(&roots.project_id)
        .map_err(|error| ("live_state_unverified", error))?;
    let render_state =
        discover_render_locks(&roots).map_err(|error| ("render_locks_failed", error))?;
    let reload_project_id = roots.project_id.clone();
    let verify_project_id = roots.project_id.clone();

    let outcome = delete_artifact_direct_at(
        &roots,
        relative_path,
        &project_title,
        &compositions,
        timeline_verified,
        false,
        UI_V2_OPERATOR,
        creative_role,
        false,
        render_state,
        move || {
            let store = StudioStore::open()?;
            store.list_compositions(&reload_project_id)
        },
        || verify_live_project_quiet(&verify_project_id),
        |artifact| {
            if let Some(expected) = expected_sha256.as_deref()
                && artifact.sha256.as_deref() != Some(expected)
            {
                return Err(
                    "L’empreinte SHA-256 de l’artefact a changé avant suppression.".to_owned(),
                );
            }
            if expected_size.is_some_and(|size| size != artifact.size_bytes) {
                return Err("La taille de l’artefact a changé avant suppression.".to_owned());
            }
            Ok(())
        },
    )
    .map_err(|error| ("artifact_purge_failed", error))?;

    let snapshot = handle_artifacts_scan(&roots.project_id)?;
    Ok(json!({
        "purged": true,
        "outcome": outcome,
        "snapshot": snapshot,
    }))
}

pub fn handle_artifacts_preview(params: &Value) -> Result<Value, (&'static str, String)> {
    let project_id = required_str(params, "projectId")?;
    let relative_path = required_str(params, "relativePath")?;
    validate_relative_path(relative_path)?;
    let roots = ProjectArtifactRoots::for_project_id(project_id)
        .map_err(|error| ("artifact_roots_failed", error))?;
    let snapshot = handle_artifacts_scan(project_id)?;
    let snapshot: crate::editing_studio::ProjectCodeArtifactsSnapshot =
        serde_json::from_value(snapshot).map_err(|error| ("artifact_scan_failed", error.to_string()))?;
    let artifact = snapshot.artifacts.iter()
        .find(|artifact| artifact.relative_project_path == relative_path)
        .ok_or(("artifact_not_found", "Artefact absent du dernier inventaire.".to_owned()))?;
    if !artifact.is_code {
        return Err(("preview_not_code", "L’aperçu est réservé aux fichiers de code.".to_owned()));
    }
    let path = checked_artifact_path(&roots, artifact)?;
    let metadata = fs::symlink_metadata(&path).map_err(|error| ("preview_read_failed", error.to_string()))?;
    if !metadata.is_file() {
        return Err(("preview_not_file", "L’aperçu de code exige un fichier ordinaire.".to_owned()));
    }
    if metadata.len() > CODE_PREVIEW_LIMIT {
        return Ok(json!({ "relativePath": relative_path, "tooLarge": metadata.len() > CODE_PREVIEW_LIMIT, "contents": null }));
    }
    let contents = fs::read_to_string(&path)
        .map_err(|error| ("preview_read_failed", format!("Lecture UTF-8 impossible : {error}")))?;
    Ok(json!({ "relativePath": relative_path, "tooLarge": false, "contents": contents }))
}

pub fn handle_artifacts_reveal(params: &Value) -> Result<Value, (&'static str, String)> {
    let project_id = required_str(params, "projectId")?;
    let relative_path = required_str(params, "relativePath")?;
    validate_relative_path(relative_path)?;
    let roots = ProjectArtifactRoots::for_project_id(project_id)
        .map_err(|error| ("artifact_roots_failed", error))?;
    let snapshot = handle_artifacts_scan(project_id)?;
    let snapshot: crate::editing_studio::ProjectCodeArtifactsSnapshot =
        serde_json::from_value(snapshot).map_err(|error| ("artifact_scan_failed", error.to_string()))?;
    let artifact = snapshot.artifacts.iter()
        .find(|artifact| artifact.relative_project_path == relative_path)
        .ok_or(("artifact_not_found", "Artefact absent du dernier inventaire.".to_owned()))?;
    let path = checked_artifact_path(&roots, artifact)?;
    #[cfg(windows)]
    {
        let display = strip_windows_verbatim_prefix(&path.to_string_lossy());
        let mut command = Command::new("explorer.exe");
        if artifact.is_directory {
            command.arg(&display);
        } else {
            command.arg(format!("/select,{display}"));
        }
        command
            .spawn()
            .map_err(|error| ("explorer_failed", format!("Impossible d’ouvrir l’Explorateur : {error}")))?;
        Ok(json!({ "revealed": true, "relativePath": relative_path }))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(("explorer_unavailable", "L’Explorateur est disponible sous Windows uniquement.".to_owned()))
    }
}

#[cfg(windows)]
fn strip_windows_verbatim_prefix(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", rest)
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    }
}

fn checked_artifact_path(
    roots: &ProjectArtifactRoots,
    artifact: &crate::editing_studio::ScannedProjectArtifact,
) -> Result<PathBuf, (&'static str, String)> {
    let path = &artifact.absolute_path;
    let allowed_roots = [
        Some(roots.project_directory.as_path()),
        roots.media_directory.as_deref(),
        roots.work_directory.as_deref(),
        roots.motion_cache_directory.as_deref(),
    ];
    let base = allowed_roots.into_iter().flatten()
        .find(|root| path.starts_with(root))
        .ok_or(("invalid_path", "Le chemin de l’artefact sort des racines autorisées.".to_owned()))?;
    let relative = path.strip_prefix(base).map_err(|_| ("invalid_path", "Chemin d’artefact invalide.".to_owned()))?;
    let mut current = base.to_path_buf();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(("invalid_path", "Chemin d’artefact invalide.".to_owned()));
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|error| ("artifact_read_failed", error.to_string()))?;
        if metadata.file_type().is_symlink() {
            return Err(("symlink_blocked", "Les liens symboliques sont refusés pour cette action.".to_owned()));
        }
    }
    let canonical_base = base.canonicalize().map_err(|error| ("artifact_read_failed", error.to_string()))?;
    let canonical_path = current.canonicalize().map_err(|error| ("artifact_read_failed", error.to_string()))?;
    if !canonical_path.starts_with(canonical_base) {
        return Err(("invalid_path", "Le chemin canonique sort de sa racine.".to_owned()));
    }
    Ok(canonical_path)
}

pub fn handle_system_diagnostics(bridge_port: u16) -> Value {
    let data_dir = crate::desktop_data::root()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let project_root = crate::project_root::discover_canonical_project_root()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let media_root = crate::project_media_paths::resolve_media_root()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let templates_hub = crate::worktree_runtime::templates_hub_dir()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    json!({
        "bridgePort": bridge_port,
        "bridgeUrl": format!("http://127.0.0.1:{bridge_port}"),
        "wsUrl": format!("ws://127.0.0.1:{bridge_port}/ws"),
        "dataDir": data_dir,
        "projectRoot": project_root,
        "mediaRoot": media_root,
        "templatesHub": templates_hub,
        "pid": std::process::id(),
    })
}

fn load_project_compositions(
    project_id: &str,
) -> (Vec<crate::editing_studio::Composition>, bool, Option<String>) {
    match StudioStore::open().and_then(|store| store.list_compositions(project_id)) {
        Ok(compositions) => (compositions, true, None),
        Err(error) => (
            Vec::new(),
            false,
            Some(format!("Chronologies non vérifiées : {error}")),
        ),
    }
}

fn required_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, (&'static str, String)> {
    params
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(("invalid_params", format!("Paramètre {key} requis.")))
}

fn validate_relative_path(relative_path: &str) -> Result<(), (&'static str, String)> {
    if relative_path.is_empty()
        || relative_path.len() > 1024
        || relative_path.contains('\\')
        || relative_path.contains('\0')
        || relative_path.ends_with('/')
    {
        return Err((
            "invalid_path",
            "Chemin relatif d’artefact invalide.".to_owned(),
        ));
    }
    let path = Path::new(relative_path);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err((
            "invalid_path",
            "Le chemin d’artefact doit rester strictement relatif au projet.".to_owned(),
        ));
    }
    Ok(())
}

pub fn handle_project_media_gallery(project_id: &str) -> Result<serde_json::Value, (&'static str, String)> {
    let pid = project_id.trim();
    if pid.is_empty() {
        return Err(("invalid_params", "Aucun projet actif".to_owned()));
    }
    let db = crate::storage::Database::open().map_err(|e| ("db_open_failed", e))?;
    let assets = db.list_project_media_assets(pid).unwrap_or_default();
    let entries: Vec<serde_json::Value> = assets
        .into_iter()
        .map(|(id, name, kind, local_path)| {
            let exists = std::path::Path::new(&local_path).exists();
            serde_json::json!({
                "id": id,
                "name": name,
                "kind": kind,
                "local_path": local_path,
                "exists": exists,
                "duration_us": 0,
                "width": 0,
                "height": 0,
            })
        })
        .collect();
    Ok(serde_json::json!({
        "ok": true,
        "project_id": pid,
        "count": entries.len(),
        "entries": entries,
    }))
}
