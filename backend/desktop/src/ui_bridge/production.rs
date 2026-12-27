//! Contrôleur RPC & Worker pour l'écran Nouvelle production (`Screen::Production`) en UI v2.
//! Parité stricte 1:1 avec `production_ui.rs` / `run_state.rs`, sans aucune dépendance `egui`.

use super::handlers::BridgeContext;
use super::protocol::PushEvent;
use crate::catalog;
use crate::domain::{
    InputKind, RecipeManifest, RunPlan, RunSummary,
};
use crate::planner;
use crate::project_registry_sync::read_canonical_projects;
use crate::storage::Database;
use crate::worker;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;

type RpcResult = Result<Value, (&'static str, String)>;

#[derive(Default)]
pub struct ProductionUiState {
    pub recipes: Option<Vec<RecipeManifest>>,
    pub active_check_context: Option<(String, String)>,
}

impl ProductionUiState {
    fn ensure_recipes(&mut self) -> Result<&[RecipeManifest], (&'static str, String)> {
        if self.recipes.is_none() {
            let loaded = catalog::load_recipes()
                .map_err(|e| ("catalog_load_failed", format!("Impossible de charger le catalogue natif : {e}")))?;
            self.recipes = Some(loaded);
        }
        Ok(self.recipes.as_deref().unwrap_or(&[]))
    }
}

pub fn dispatch(
    method: &str,
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> (RpcResult, Vec<PushEvent>) {
    let mut events = Vec::new();
    let result = match method {
        "production.bootstrap" => handle_bootstrap(active_project_id, params, context),
        "production.validate_brief" => handle_validate_brief(active_project_id, params, context),
        "production.create_plan" => handle_create_plan(active_project_id, params, context, &mut events),
        "production.reload_run" => handle_reload_run(active_project_id, params),
        "production.open_run" => handle_open_run(params),
        "production.start_checks" => handle_start_checks(active_project_id, params, context),
        "production.decide_review" => handle_decide_review(active_project_id, params, &mut events),
        _ => Err(("method_not_found", format!("Méthode production inconnue : {}", method))),
    };
    (result, events)
}

fn resolve_pid(active_project_id: &str, params: &Value) -> String {
    params
        .get("projectId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(active_project_id)
        .to_owned()
}

/// Vérifie l'exactitude d'identité entre le registre canonique et la bibliothèque native,
/// le statut non archivé et l'égalité des titres (parité exacte avec `run_state.rs:194-240`).
pub(crate) fn verify_canonical_active_project(
    database: &mut Database,
    project_id: &str,
) -> Result<String, String> {
    let trimmed = project_id.trim();
    if trimmed.is_empty() {
        return Err("Aucun projet actif sélectionné. Active un projet avant de construire un plan.".to_owned());
    }

    let registry_rows = database.list_project_registry(false)?;
    let canonical_projects = read_canonical_projects(&registry_rows)?;
    let canonical_project = canonical_projects
        .into_iter()
        .find(|p| p.project_id == trimmed)
        .ok_or_else(|| {
            "Le projectId n’existe plus dans le registre canonique. Actualise Projets et résous le conflit d’identité avant de réessayer.".to_owned()
        })?;

    if canonical_project.archived {
        return Err(
            "Le projet est archivé dans le registre canonique. Actualise Projets et active un projet disponible avant de réessayer.".to_owned(),
        );
    }

    let active_project = database
        .list_projects()?
        .into_iter()
        .find(|p| p.project_id == trimmed);
    let archived_project = database
        .list_archived_projects()?
        .into_iter()
        .find(|p| p.project_id == trimmed);

    if archived_project.is_some() {
        return Err(
            "Le projet est archivé dans la bibliothèque native. Actualise Projets et active un projet disponible avant de réessayer.".to_owned(),
        );
    }

    let project = active_project.ok_or_else(|| {
        "Le projectId n’existe plus dans la bibliothèque native. Actualise Projets et résous le conflit d’identité avant de réessayer.".to_owned()
    })?;

    if canonical_project.title != project.title {
        return Err(format!(
            "Conflit d’identité : le titre canonique (« {} ») diffère du titre natif (« {} »). Actualise Projets et résous le conflit avant de réessayer.",
            canonical_project.title, project.title
        ));
    }

    Ok(project.title)
}

pub(crate) fn compute_blockers(
    project_id: &str,
    project_check_error: Option<&str>,
    recipe: &RecipeManifest,
    brief: &str,
    input_values: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut blockers = Vec::new();
    if project_id.trim().is_empty() {
        blockers.push("Aucun projet actif sélectionné.".to_owned());
    } else if let Some(err) = project_check_error {
        blockers.push(err.to_owned());
    }
    if brief.trim().is_empty() {
        blockers.push("Le brief de production est obligatoire.".to_owned());
    }
    for input in &recipe.inputs {
        if input.required {
            let val = input_values.get(&input.id).map(String::as_str).unwrap_or("").trim();
            if val.is_empty() {
                blockers.push(format!("Source obligatoire manquante : {}", input.label));
            }
        }
    }
    blockers
}

fn serialize_recipe(recipe: &RecipeManifest) -> Value {
    let required_count = recipe.inputs.iter().filter(|i| i.required).count();
    json!({
        "id": recipe.id,
        "title": recipe.title,
        "version": recipe.version,
        "approach": recipe.production_approach,
        "media_mode": recipe.media_mode,
        "mediaModeLabel": recipe.media_mode.to_string(),
        "summary": recipe.summary,
        "requiredCount": required_count,
        "tasksCount": recipe.tasks.len(),
        "inputs": recipe.inputs.iter().map(|i| json!({
            "key": i.id,
            "label": i.label,
            "kind": match i.kind {
                InputKind::Text => "text",
                InputKind::File => "file",
                InputKind::Directory => "directory",
                InputKind::FileOrDirectory => "file_or_directory",
            },
            "required": i.required,
            "agent_can_create": i.agent_can_create,
            "description": i.description,
        })).collect::<Vec<_>>(),
        "tasks": recipe.tasks.iter().map(|t| json!({
            "id": t.id,
            "title": t.title,
            "executor": t.executor,
            "executorLabel": t.executor.to_string(),
            "depends_on": t.depends_on,
            "local_operation": t.local_operation,
            "localOperationLabel": t.local_operation.map(|op| format!("{op:?}")),
        })).collect::<Vec<_>>(),
    })
}

fn handle_bootstrap(
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let mut state = context
        .production_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let recipes_json: Vec<Value> = state
        .ensure_recipes()?
        .iter()
        .map(serialize_recipe)
        .collect();
    let worker_active = state.active_check_context.is_some();
    drop(state);

    let mut database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;

    let (project_title, project_check_error) = if pid.is_empty() {
        (None, Some("Aucun projet actif sélectionné.".to_owned()))
    } else {
        match verify_canonical_active_project(&mut database, &pid) {
            Ok(title) => (Some(title), None),
            Err(err) => (None, Some(err)),
        }
    };

    let runs: Vec<RunSummary> = Vec::new();
    let latest_plan: Option<RunPlan> = None;

    Ok(json!({
        "recipes": recipes_json,
        "projectId": pid,
        "projectTitle": project_title,
        "projectCheckError": project_check_error,
        "latestPlan": latest_plan,
        "recentRuns": runs.into_iter().take(20).collect::<Vec<_>>(),
        "workerActive": worker_active,
    }))
}

fn handle_validate_brief(
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let recipe_id = params.get("recipeId").and_then(Value::as_str).unwrap_or_default();
    let brief = params.get("brief").and_then(Value::as_str).unwrap_or_default();
    let input_values = extract_input_values(params);

    let mut state = context
        .production_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let recipe = state
        .ensure_recipes()?
        .iter()
        .find(|r| r.id == recipe_id)
        .cloned()
        .ok_or_else(|| ("recipe_not_found", format!("Recette introuvable : {recipe_id}")))?;
    drop(state);

    let mut database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let project_check_error = if pid.is_empty() {
        Some("Aucun projet actif sélectionné.".to_owned())
    } else {
        verify_canonical_active_project(&mut database, &pid).err()
    };

    let blockers = compute_blockers(
        &pid,
        project_check_error.as_deref(),
        &recipe,
        brief,
        &input_values,
    );
    Ok(json!({
        "readyToBuild": blockers.is_empty(),
        "blockers": blockers,
    }))
}

fn handle_create_plan(
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let recipe_id = params.get("recipeId").and_then(Value::as_str).unwrap_or_default();
    let brief = params.get("brief").and_then(Value::as_str).unwrap_or_default();
    let input_values = extract_input_values(params);

    let mut state = context
        .production_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let recipe = state
        .ensure_recipes()?
        .iter()
        .find(|r| r.id == recipe_id)
        .cloned()
        .ok_or_else(|| ("recipe_not_found", format!("Recette introuvable : {recipe_id}")))?;
    drop(state);

    let mut database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let project_title = verify_canonical_active_project(&mut database, &pid)
        .map_err(|e| ("project_identity_error", e))?;

    let blockers = compute_blockers(&pid, None, &recipe, brief, &input_values);
    if !blockers.is_empty() {
        return Err(("plan_blocked", blockers.join(" ")));
    }

    let plan = planner::build_plan(&recipe, &pid, &project_title, brief, &input_values)
        .map_err(|e| ("plan_build_failed", e))?;

    database
        .save_plan(&plan)
        .map_err(|e| ("db_save_failed", format!("Impossible d'enregistrer le plan : {e}")))?;

    events.push(PushEvent::new(
        "production.plan.updated",
        json!({ "plan": &plan }),
    ));

    Ok(json!({ "plan": plan }))
}

fn handle_reload_run(active_project_id: &str, params: &Value) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let run_id = params
        .get("runId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", "runId manquant.".to_owned()))?;

    let database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let plan = database
        .load_plan(run_id)
        .map_err(|e| ("run_not_found", format!("Impossible de recharger le plan {run_id} : {e}")))?;

    let plan_matches_active = !pid.is_empty() && plan.project_id.as_deref() == Some(pid.as_str());
    Ok(json!({
        "plan": plan,
        "planMatchesActive": plan_matches_active,
    }))
}

fn handle_open_run(params: &Value) -> RpcResult {
    let run_id = params
        .get("runId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", "runId manquant.".to_owned()))?;

    let database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let plan = database
        .load_plan(run_id)
        .map_err(|e| ("run_not_found", format!("Impossible d'ouvrir le plan {run_id} : {e}")))?;

    Ok(json!({
        "plan": plan,
        "readOnly": plan.project_id.is_none(),
    }))
}

fn handle_start_checks(
    active_project_id: &str,
    params: &Value,
    context: &BridgeContext,
) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let run_id = params
        .get("runId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", "runId manquant.".to_owned()))?
        .to_owned();

    let database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let plan = database
        .load_plan(&run_id)
        .map_err(|e| ("run_not_found", format!("Plan introuvable : {e}")))?;

    if pid.is_empty() || plan.project_id.as_deref() != Some(pid.as_str()) {
        return Err((
            "readonly_plan",
            "Lecture seule : ce plan n’est pas lié au projectId actif.".to_owned(),
        ));
    }

    let has_local_ops = plan.tasks.iter().any(|t| t.local_operation.is_some());
    if !has_local_ops {
        return Err((
            "no_local_operations",
            "Ce plan ne contient aucune opération locale à exécuter.".to_owned(),
        ));
    }

    {
        let mut state = context
            .production_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.active_check_context.is_some() {
            return Err((
                "worker_busy",
                "Des contrôles locaux sont déjà en cours d’exécution.".to_owned(),
            ));
        }
        state.active_check_context = Some((pid.clone(), run_id.clone()));
    }

    let state_ref = Arc::clone(&context.production_state);
    let hub_ref = context.hub.clone();
    let run_id_clone = run_id.clone();
    let pid_clone = pid.clone();

    thread::Builder::new()
        .name("ui-v2-local-plan-checks".to_owned())
        .spawn(move || {
            let outcome = worker::execute_local_checks(plan);
            let updated_plan = Database::open()
                .ok()
                .and_then(|db| db.load_plan(&run_id_clone).ok());

            {
                let mut state = state_ref
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.active_check_context = None;
            }

            if let Some(hub) = hub_ref {
                let payload = match outcome {
                    Ok(_) => json!({
                        "projectId": pid_clone,
                        "runId": run_id_clone,
                        "plan": updated_plan,
                        "error": Value::Null,
                    }),
                    Err(err) => json!({
                        "projectId": pid_clone,
                        "runId": run_id_clone,
                        "plan": updated_plan,
                        "error": err,
                    }),
                };
                hub.broadcast(&PushEvent::new("production.checks.updated", payload));
            }
        })
        .map_err(|e| {
            let mut state = context
                .production_state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.active_check_context = None;
            ("thread_spawn_failed", format!("Impossible de lancer le worker local : {e}"))
        })?;

    Ok(json!({ "started": true, "runId": run_id }))
}

fn handle_decide_review(
    active_project_id: &str,
    params: &Value,
    events: &mut Vec<PushEvent>,
) -> RpcResult {
    let pid = resolve_pid(active_project_id, params);
    let run_id = params
        .get("runId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", "runId manquant.".to_owned()))?;
    let task_id = params
        .get("taskId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ("invalid_params", "taskId manquant.".to_owned()))?;
    let approved = params
        .get("approved")
        .and_then(Value::as_bool)
        .ok_or_else(|| ("invalid_params", "Champ approved manquant.".to_owned()))?;
    let note = params
        .get("note")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();

    if !approved && note.is_empty() {
        return Err((
            "review_note_required",
            "Une note explicative est obligatoire pour refuser cette version.".to_owned(),
        ));
    }

    let mut database = Database::open()
        .map_err(|e| ("db_error", format!("Base SQLite inaccessible : {e}")))?;
    let existing = database
        .load_plan(run_id)
        .map_err(|e| ("run_not_found", format!("Plan introuvable : {e}")))?;

    if pid.is_empty() || existing.project_id.as_deref() != Some(pid.as_str()) {
        return Err((
            "readonly_plan",
            "Lecture seule : ce plan n’est pas lié au projectId actif.".to_owned(),
        ));
    }

    database
        .decide_human_review(run_id, task_id, approved, note)
        .map_err(|e| ("review_failed", e))?;

    let updated = database
        .load_plan(run_id)
        .map_err(|e| ("db_error", format!("Impossible de recharger le plan après revue : {e}")))?;

    events.push(PushEvent::new(
        "production.plan.updated",
        json!({ "plan": &updated }),
    ));

    Ok(json!({ "plan": updated }))
}

fn extract_input_values(params: &Value) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(obj) = params.get("inputValues").and_then(Value::as_object) {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(k.clone(), s.to_owned());
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_nine_recipes_with_labels() {
        let mut state = ProductionUiState::default();
        let recipes = state.ensure_recipes().expect("catalogue natif");
        assert_eq!(recipes.len(), 9);
        let serialized: Vec<Value> = recipes.iter().map(serialize_recipe).collect();
        assert_eq!(serialized.len(), 9);
        assert!(serialized[0].get("mediaModeLabel").is_some());
    }

    #[test]
    fn compute_blockers_enforces_project_brief_and_required_inputs() {
        let mut state = ProductionUiState::default();
        let recipe = state.ensure_recipes().unwrap()[0].clone();
        let empty = BTreeMap::new();

        let blockers_no_proj = compute_blockers("", None, &recipe, "", &empty);
        assert!(blockers_no_proj.iter().any(|b| b.contains("Aucun projet actif")));
        assert!(blockers_no_proj.iter().any(|b| b.contains("brief de production")));

        let blockers_ok = compute_blockers("proj-1", None, &recipe, "Mon brief", &empty);
        if recipe.inputs.iter().all(|i| !i.required) {
            assert!(blockers_ok.is_empty());
        }
    }

    #[test]
    fn decide_review_rejects_empty_note_on_refusal() {
        let params = json!({
            "projectId": "proj-1",
            "runId": "run-1",
            "taskId": "task-1",
            "approved": false,
            "note": "   "
        });
        let mut events = Vec::new();
        let err = handle_decide_review("proj-1", &params, &mut events).unwrap_err();
        assert_eq!(err.0, "review_note_required");
    }
}
