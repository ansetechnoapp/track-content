use super::print_json;
use crate::storage::{Database, ProjectRegistryProjection};
use serde_json::{Value, json};
use std::thread;
use std::time::Duration;

const PROJECT_DISCOVERY_COMMANDS: &str = "projects list <offset> <limit>; projects show <project-id>; projects preview-create <title>; projects create <title> --confirm";

pub(super) fn preview_create_by_title(title: &str) -> Result<(), String> {
    print_json(&crate::project_coordinator::run(title, true)?)
}

pub(super) fn create_by_title(title: &str) -> Result<(), String> {
    print_json(&crate::project_coordinator::run(title, false)?)
}

pub(super) fn list_native_projects(offset: usize, limit: usize) -> Result<(), String> {
    if !(1..=100).contains(&limit) {
        return Err("projects list limit doit être compris entre 1 et 100.".to_owned());
    }
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let business_projects = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .map(|project| project.project_id)
        .collect::<std::collections::HashSet<_>>();
    let mut projects = read_canonical_registry(&database)?;
    if synchronization["verified"] == false {
        for project in &mut projects {
            project.link_status = "unverified".to_owned();
        }
    }
    projects.sort_by(|left, right| left.folder_id.cmp(&right.folder_id));
    let total = projects.len();
    let page = projects.iter().skip(offset).take(limit).collect::<Vec<_>>();
    let next_offset = offset
        .checked_add(page.len())
        .filter(|next_offset| *next_offset < total);
    print_json(&json!({
        "schema_version": 1,
        "synchronization": synchronization,
        "projects": page.iter().map(|project| registry_project_json(project, business_projects.contains(&project.project_id))).collect::<Vec<_>>(),
        "offset": offset,
        "limit": limit,
        "total": total,
        "active": projects.iter().filter(|project| !project.archived).count(),
        "archived": projects.iter().filter(|project| project.archived).count(),
        "next_offset": next_offset,
    }))
}

pub(super) fn list_native_projects_page(offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = parse_project_page_args(offset, limit)?;
    list_native_projects(offset, limit)
}

fn parse_project_page_args(offset: &str, limit: &str) -> Result<(usize, usize), String> {
    let offset = offset
        .parse::<usize>()
        .map_err(|_| "projects list offset doit être un entier positif.".to_owned())?;
    let limit = limit
        .parse::<usize>()
        .map_err(|_| "projects list limit doit être un entier positif.".to_owned())?;
    Ok((offset, limit))
}

pub(super) fn show_native_project(project_id: &str) -> Result<(), String> {
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let mut project = read_canonical_registry(&database)?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            format!(
                "Le projectId {project_id} n’existe pas dans le registre canonique synchronisé."
            )
        })?;
    if synchronization["verified"] == false {
        project.link_status = "unverified".to_owned();
    }
    let business_project = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .find(|native| native.project_id == project_id);
    let (counts, recent_runs) = if business_project.is_some() {
        let (operation_count, artifact_count) = database.project_result_counts(project_id)?;
        let recent_runs = database
            .recent_project_runs(project_id, 5)?
            .into_iter()
            .map(|run| {
                json!({
                    "run_id": run.run_id,
                    "recipe_id": run.recipe_id,
                    "recipe_version": run.recipe_version,
                    "status": run.status,
                    "created_at_ms": run.created_at_ms,
                })
            })
            .collect::<Vec<_>>();
        (
            json!({"operations": operation_count, "artifacts": artifact_count}),
            json!(recent_runs),
        )
    } else {
        (Value::Null, json!([]))
    };
    let compositions_summary = crate::editing_studio::StudioStore::open()
        .ok()
        .and_then(|store| store.list_compositions(project_id).ok())
        .map(|list| {
            let count = list.len();
            let primary = list.into_iter().next().map(|c| {
                json!({
                    "composition_id": c.composition_id,
                    "name": c.name,
                    "revision": c.revision,
                    "duration_us": c.duration_us(),
                })
            });
            json!({ "count": count, "primary": primary })
        })
        .unwrap_or_else(|| json!({ "count": 0, "primary": Value::Null }));

    let project_ctx = crate::agent_registry::build_headless_context(Some(project_id.to_owned()));
    let (available_actions, blocked_actions) =
        crate::agent_registry::search::compute_action_availability(&project_ctx, 15);

    print_json(&json!({
        "schema_version": 1,
        "synchronization": synchronization,
        "project": registry_project_json(&project, business_project.is_some()),
        "native_business_data": native_business_data_response(
            business_project.is_some(),
            synchronization["verified"].as_bool() == Some(true),
        ),
        "counts": counts,
        "recent_runs": recent_runs,
        "compositions_summary": compositions_summary,
        "available_actions": available_actions,
        "blocked_actions": blocked_actions,
    }))
}

pub(super) fn print_agent_context(project_id: Option<&String>) -> Result<(), String> {
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let business_ids = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .map(|project| project.project_id)
        .collect::<std::collections::HashSet<_>>();
    let projects = read_canonical_registry(&database)?;
    let selected_business_context = if let Some(project_id) = project_id {
        let project = projects
            .iter()
            .find(|project| project.project_id == project_id.as_str())
            .ok_or_else(|| {
                format!(
                    "Le projectId {project_id} n’existe pas dans le registre canonique synchronisé."
                )
            })?;
        if business_ids.contains(&project.project_id) {
            let (operation_count, artifact_count) =
                database.project_result_counts(&project.project_id)?;
            let recent_runs = database
                .recent_project_runs(&project.project_id, 5)?
                .into_iter()
                .map(|run| {
                    json!({
                        "run_id": run.run_id,
                        "recipe_id": run.recipe_id,
                        "recipe_version": run.recipe_version,
                        "status": run.status,
                        "created_at_ms": run.created_at_ms,
                    })
                })
                .collect::<Vec<_>>();
            Some((
                json!({"operations": operation_count, "artifacts": artifact_count}),
                json!(recent_runs),
            ))
        } else {
            None
        }
    } else {
        None
    };
    let response = build_agent_context_response(
        &projects,
        &business_ids,
        project_id.map(String::as_str),
        synchronization,
        selected_business_context,
    )?;
    print_json(&response)
}

fn build_agent_context_response(
    projects: &[ProjectRegistryProjection],
    business_ids: &std::collections::HashSet<String>,
    project_id: Option<&str>,
    synchronization: Value,
    selected_business_context: Option<(Value, Value)>,
) -> Result<Value, String> {
    let verified = synchronization["verified"].as_bool() == Some(true);
    let mut projects = projects.to_vec();
    if !verified {
        for project in &mut projects {
            project.link_status = "unverified".to_owned();
        }
    }
    projects.sort_by(|left, right| left.folder_id.cmp(&right.folder_id));
    let selected_project = project_id
        .map(|project_id| {
            projects
                .iter()
                .find(|project| project.project_id == project_id)
                .ok_or_else(|| format!("Le projectId {project_id} n’existe pas dans le registre canonique synchronisé."))
        })
        .transpose()?;
    let project_context = if let Some(project) = selected_project {
        let business_available = business_ids.contains(&project.project_id);
        let (counts, recent_runs) = if business_available {
            selected_business_context.ok_or_else(|| {
                "Les statistiques natives du projet sélectionné ne sont pas disponibles.".to_owned()
            })?
        } else {
            (Value::Null, json!([]))
        };
        json!({
            "selection": registry_project_json(project, business_available),
            "native_business_data": native_business_data_response(business_available, verified),
            "counts": counts,
            "recent_runs": recent_runs,
        })
    } else {
        let project_page = projects
            .iter()
            .take(25)
            .map(|project| {
                registry_project_json(project, business_ids.contains(&project.project_id))
            })
            .collect::<Vec<_>>();
        json!({
            "projects": project_page,
            "project_count": projects.len(),
            "active_project_count": projects.iter().filter(|project| !project.archived).count(),
            "archived_project_count": projects.iter().filter(|project| project.archived).count(),
            "projects_next_offset": (projects.len() > 25).then_some(25),
        })
    };
    let modules = crate::tool_catalog::MODULES
        .iter()
        .map(|module| {
            json!({
                "id": module.id,
                "title": module.title,
                "execution_status": crate::tool_catalog::execution_status(module.id),
                "native_command_count": crate::tool_catalog::available_native_commands(module.id).len(),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "schema_version": 1,
        "protocol": "track-content-agent-cli.v1",
        "synchronization": synchronization,
        "product": "Track Content Desktop",
        "application_version": env!("CARGO_PKG_VERSION"),
        "selection_policy": "Pass an explicit project_id to every project-scoped action; GUI selection is never inferred.",
        "approval_policy": "Protected writes and renders require an explicit Desktop approval receipt.",
        "project_context": project_context,
        "modules": modules,
        "discovery": {
            "module_details": "tool <module-id>",
            "projects": PROJECT_DISCOVERY_COMMANDS,
            "operations": "operations page <project-id> <offset> <limit>; operations show <project-id> <operation-id>",
            "artifacts": "artifacts page <project-id> <offset> <limit>; artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]; artifacts export <project-id> <artifact-id> <absolute-destination>",
            "recipes": "recipes",
            "schemas": {
                "context": "native/track-content-desktop/schemas/agent-context.v1.schema.json",
                "projects": "native/track-content-desktop/schemas/agent-projects.v1.schema.json",
                "history_pages": "native/track-content-desktop/schemas/agent-history-pages.v1.schema.json",
                "artifact_text": "native/track-content-desktop/schemas/agent-artifact-text.v1.schema.json",
                "next_task": "native/track-content-desktop/schemas/agent-next-task.v1.schema.json",
                "run_summary": "native/track-content-desktop/schemas/agent-run-summary.v1.schema.json",
                "task_accepted": "native/track-content-desktop/schemas/agent-task-accepted.v1.schema.json",
                "error": "native/track-content-desktop/schemas/agent-cli-error.v1.schema.json",
            }
        }
    }))
}

fn native_business_data_response(available: bool, synchronization_verified: bool) -> Value {
    if available {
        json!({"available": true})
    } else if synchronization_verified {
        json!({
            "available": false,
            "reason": "Les identités sont synchronisées; les révisions et historiques métier ne sont pas importés automatiquement.",
        })
    } else {
        json!({
            "available": false,
            "reason": "Le cache des identités reste consultable, mais sa synchronisation avec project/ n’a pas été vérifiée; les révisions et historiques métier ne sont pas disponibles.",
        })
    }
}

fn registry_project_json(
    project: &ProjectRegistryProjection,
    native_business_available: bool,
) -> Value {
    json!({
        "folder_id": project.folder_id,
        "project_id": project.project_id,
        "title": project.title,
        "draft_id": project.draft_id,
        "archived": project.archived,
        "link_status": project.link_status,
        "capcut_title": project.observed_capcut_title,
        "link_issue": project.link_issue,
        "source": "project_registry",
        "native_business_available": native_business_available,
    })
}

fn read_canonical_registry(database: &Database) -> Result<Vec<ProjectRegistryProjection>, String> {
    let mut cached = database.list_project_registry(false)?;
    cached.extend(database.list_project_registry(true)?);
    crate::project_registry_sync::read_canonical_projects(&cached)
}

fn registry_read_synchronization() -> Value {
    match sync_registry() {
        Ok(_) => {
            json!({"verified": true, "error": null, "data_dir": crate::desktop_data::root().ok()})
        }
        Err(error) => {
            json!({"verified": false, "error": error, "data_dir": crate::desktop_data::root().ok()})
        }
    }
}

pub(super) fn sync_registry() -> Result<Value, String> {
    // Opening the database performs the legacy-profile migration. Do this before
    // starting the ScriptBridge because its services may create a fresh Desktop
    // database, which would make the migration treat the destination as current.
    drop(Database::open()?);
    let bridge = crate::script_bridge::ScriptBridge::start()?;
    let started = bridge.request(
        "project.registry-sync.run",
        "run",
        json!({"script_id": "project.registry-sync", "project_id": "desktop-global"}),
    )?;
    let run_id = started
        .get("runId")
        .and_then(Value::as_str)
        .ok_or_else(|| "Le synchroniseur n’a pas retourné son identifiant d’exécution.".to_owned())?
        .to_owned();
    for _ in 0..1440 {
        let run = bridge.request(
            "project.registry-sync.status",
            "status",
            json!({"project_id": "desktop-global", "run_id": run_id}),
        )?;
        match run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "completed" => {
                let output = run
                    .get("logs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .rev()
                    .find(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                    .and_then(|entry| entry.get("message"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| "La synchronisation est terminée sans reçu JSON.".to_owned())?;
                return serde_json::from_str(output.trim()).map_err(|error| {
                    format!("Le reçu de synchronisation est illisible : {error}")
                });
            }
            "failed" | "cancelled" => {
                let summary = run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("La synchronisation automatique a échoué.");
                let detail = run
                    .get("logs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .rev()
                    .find(|entry| entry.get("stream").and_then(Value::as_str) == Some("stderr"))
                    .and_then(|entry| entry.get("message"))
                    .and_then(Value::as_str);
                return Err(match detail {
                    Some(detail) if !detail.is_empty() && !summary.contains(detail) => {
                        format!("{summary} Détail : {detail}")
                    }
                    _ => summary.to_owned(),
                });
            }
            _ => thread::sleep(Duration::from_millis(250)),
        }
    }
    Err("La synchronisation automatique n’a pas terminé dans les six minutes; le registre local reste consultable.".to_owned())
}

pub(super) fn apply_registry_sync(request_path: &str) -> Result<(), String> {
    let request: crate::project_registry_sync::ProjectionRequest = serde_json::from_slice(
        &std::fs::read(request_path)
            .map_err(|error| format!("Reçu de projection illisible : {error}"))?,
    )
    .map_err(|error| format!("Reçu de projection invalide : {error}"))?;
    print_json(&crate::project_registry_sync::apply_request(request)?)
}

#[cfg(test)]
mod contract_tests {
    use crate::storage::ProjectRegistryProjection;
    use serde_json::{Value, json};
    use std::collections::HashSet;

    use super::PROJECT_DISCOVERY_COMMANDS;

    #[test]
    fn project_discovery_matches_the_agent_context_schema() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../schemas/agent-context.v1.schema.json"))
                .expect("agent context schema must be valid JSON");
        let declared = schema
            .pointer("/properties/discovery/properties/projects/const")
            .and_then(serde_json::Value::as_str);
        assert_eq!(declared, Some(PROJECT_DISCOVERY_COMMANDS));
    }

    #[test]
    fn project_list_page_rejects_non_numeric_arguments() {
        assert!(super::parse_project_page_args("x", "25").is_err());
        assert!(super::parse_project_page_args("0", "x").is_err());
    }

    fn project(folder_id: u64, archived: bool) -> ProjectRegistryProjection {
        ProjectRegistryProjection {
            folder_id: format!("{folder_id:08}"),
            project_id: format!("project-{folder_id}"),
            title: format!("Projet {folder_id}"),
            draft_id: Some(format!("draft-{folder_id}")),
            archived,
            link_status: "verified".to_owned(),
            observed_capcut_title: Some(format!("Projet {folder_id}")),
            link_issue: None,
        }
    }

    fn unverified_synchronization() -> Value {
        json!({
            "verified": false,
            "error": "Synchroniseur indisponible",
            "data_dir": null,
        })
    }

    fn assert_matches_schema(value: &Value, schema_source: &str) {
        let schema: Value = serde_json::from_str(schema_source).expect("schema must be valid JSON");
        let validator = jsonschema::validator_for(&schema).expect("schema must compile");
        let errors = validator
            .iter_errors(value)
            .map(|error| error.to_string())
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "schema validation errors: {errors:#?}");
    }

    #[test]
    fn agent_context_lists_at_most_25_projects_and_reports_total_counts() {
        let projects = (1..=26)
            .map(|folder_id| project(folder_id, folder_id == 26))
            .collect::<Vec<_>>();
        let response = super::build_agent_context_response(
            &projects,
            &HashSet::new(),
            None,
            unverified_synchronization(),
            None,
        )
        .unwrap();

        let context = &response["project_context"];
        assert_eq!(context["projects"].as_array().unwrap().len(), 25);
        assert_eq!(context["project_count"], 26);
        assert_eq!(context["active_project_count"], 25);
        assert_eq!(context["archived_project_count"], 1);
        assert_eq!(context["projects_next_offset"], 25);
        assert_eq!(context["projects"][0]["link_status"], "unverified");
        assert!(context.get("selection").is_none());

        assert_matches_schema(
            &response,
            include_str!("../../schemas/agent-context.v1.schema.json"),
        );
        assert_eq!(context.as_object().unwrap().len(), 5);
    }

    #[test]
    fn selected_context_marks_cached_identity_unverified_without_claiming_sync() {
        let projects = vec![project(12, false)];
        let response = super::build_agent_context_response(
            &projects,
            &HashSet::new(),
            Some("project-12"),
            unverified_synchronization(),
            None,
        )
        .unwrap();

        let context = &response["project_context"];
        assert_eq!(context["selection"]["project_id"], "project-12");
        assert_eq!(context["selection"]["link_status"], "unverified");
        assert_eq!(context["native_business_data"]["available"], false);
        let reason = context["native_business_data"]["reason"].as_str().unwrap();
        assert!(reason.contains("n’a pas été vérifiée"));
        assert!(!reason.contains("identités sont synchronisées"));
        assert!(context["counts"].is_null());
        assert_eq!(context["recent_runs"], json!([]));
        assert!(context.get("projects").is_none());
        assert_eq!(context.as_object().unwrap().len(), 4);
        assert_matches_schema(
            &response,
            include_str!("../../schemas/agent-context.v1.schema.json"),
        );
    }
}

pub(super) fn update_info_md_archived_status(info_path: &std::path::Path, archived: bool) -> Result<(), String> {
    let content = std::fs::read_to_string(info_path).map_err(|e| e.to_string())?;
    let target_line = if archived {
        "- Statut du projet : archivé"
    } else {
        "- Statut du projet : actif"
    };
    let mut replaced = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("- Statut du projet :") {
                replaced = true;
                target_line.to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect();
    if !replaced {
        lines.push(target_line.to_owned());
    }
    std::fs::write(info_path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

pub(super) fn set_archived(project_id: &str, archived: bool) -> Result<(), String> {
    let database = Database::open()?;
    let mut all_projects = database.list_project_registry(false)?;
    all_projects.extend(database.list_project_registry(true)?);
    let entry = all_projects
        .into_iter()
        .find(|p| p.project_id == project_id)
        .ok_or_else(|| format!("Projet introuvable : {project_id}"))?;
    let archived_flag: i64 = if archived { 1 } else { 0 };
    database
        .connection
        .execute(
            "UPDATE project_registry SET archived = ?2 WHERE project_id = ?1",
            rusqlite::params![project_id, archived_flag],
        )
        .map_err(|e| e.to_string())?;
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

    if let Ok(root) = crate::project_root::discover_canonical_project_root() {
        let info_path = root.join(&entry.folder_id).join("Info.md");
        if info_path.is_file() {
            let _ = update_info_md_archived_status(&info_path, archived);
        }
    }
    crate::ui_bridge::cli_notify::notify_event(
        "app.refresh_requested",
        serde_json::json!({ "source": "cli" }),
    );
    let result = serde_json::json!({ "project_id": project_id, "archived": archived });
    print_json(&result)
}

#[cfg(test)]
mod c3_tests {
    #[test]
    fn cli_projects_archive_and_settings_update_persist_cleanly() {
        assert!(crate::ui_bridge::inspect::handle_settings_update_cli(&[]).is_err());
        let err = crate::ui_bridge::inspect::handle_settings_update_cli(&[
            "--appearance".to_owned(),
            "invalid_mode".to_owned(),
        ])
        .unwrap_err();
        assert!(err.contains("Apparence invalide"));

        let tmp = std::env::temp_dir().join("track_content_c3_info_test.md");
        std::fs::write(&tmp, "# Projet\n- Titre : Test\n").unwrap();
        super::update_info_md_archived_status(&tmp, true).unwrap();
        let after_archive = std::fs::read_to_string(&tmp).unwrap();
        assert!(after_archive.contains("- Statut du projet : archivé"));
        super::update_info_md_archived_status(&tmp, false).unwrap();
        let after_unarchive = std::fs::read_to_string(&tmp).unwrap();
        assert!(after_unarchive.contains("- Statut du projet : actif"));
        let _ = std::fs::remove_file(&tmp);
    }
}
