use crate::catalog;
use crate::domain::{ExecutorKind, RecipeManifest, RunPlan};
use crate::{planner, storage::Database, worker};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const MAX_REQUEST_BYTES: u64 = 1024 * 1024;
const MAX_SUBMISSION_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRequest {
    schema_version: u32,
    recipe_id: String,
    project_title: String,
    brief: String,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentTaskSubmission {
    schema_version: u32,
    run_id: String,
    task_id: String,
    result: serde_json::Value,
}

/// Closed native command surface for local agents. No command accepts a shell string.
pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [command] if command == "recipes" => print_json(&catalog::load_recipes()?),
        [command, request_path] if command == "validate" => validate_request(request_path),
        [command, request_path] if command == "create" => create_plan(request_path),
        [command, run_id] if command == "show" => show_run(run_id),
        [command, run_id] if command == "run-checks" => run_local_checks(run_id),
        [command, run_id] if command == "next-task" => next_task(run_id),
        [command, run_id, task_id, result_path] if command == "submit-task" => submit_task(run_id, task_id, result_path),
        [command, run_id] if command == "--native-worker-checks" => run_worker_checks(run_id),
        [command] if command == "help" || command == "--help" || command == "-h" => {
            print_help();
            Ok(())
        }
        _ => {
            print_help();
            Err("Commande native inconnue ou paramètres invalides.".to_owned())
        }
    }
}

fn validate_request(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let plan = planner::build_plan(
        &recipe,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    print_json(&json!({
        "valid": true,
        "recipe_id": recipe.id,
        "recipe_version": recipe.version,
        "project_title": plan.project_title,
        "media_mode": recipe.media_mode,
        "task_count": plan.tasks.len(),
        "inputs": plan.inputs,
    }))
}

fn create_plan(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let plan = planner::build_plan(
        &recipe,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    Database::open()?.save_plan(&plan)?;
    print_json(&plan)
}

fn show_run(run_id: &str) -> Result<(), String> {
    let plan = Database::open()?.load_plan(run_id)?;
    print_json(&plan)
}

fn run_local_checks(run_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    database.recover_interrupted()?;
    let plan = database.load_plan(run_id)?;
    drop(database);
    let plan = worker::execute_local_checks(plan)?;
    print_json(&plan)
}

fn run_worker_checks(run_id: &str) -> Result<(), String> {
    let plan = worker::execute_checks_with_inherited_lease(run_id)?;
    print_json(&plan)
}

fn next_task(run_id: &str) -> Result<(), String> {
    let database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    if plan.status == "running_checks" {
        return Err(format!("Le plan {run_id} exécute encore ses contrôles locaux."));
    }
    let recipe = load_matching_recipe(&plan)?;
    for task in &plan.tasks {
        if task.executor != ExecutorKind::AgentPlan || matches!(task.status.as_str(), "completed" | "failed" | "blocked_dependency") {
            continue;
        }
        let dependencies_ready = task.depends_on.iter().all(|dependency| {
            plan.tasks.iter().find(|candidate| candidate.id == *dependency)
                .is_some_and(|candidate| candidate.status == "completed")
        });
        if !dependencies_ready {
            continue;
        }
        let definition = recipe.tasks.iter().find(|candidate| candidate.id == task.id)
            .ok_or_else(|| format!("La tâche {} n’existe plus dans le catalogue de recette.", task.id))?;
        let contract = definition.output_contract
            .ok_or_else(|| format!("La tâche {} n’a pas de contrat de sortie dans le catalogue.", task.id))?;
        if task.output_contract != Some(contract) {
            return Err(format!("Le contrat sauvegardé de {} diffère du catalogue; recrée ce plan avec la recette actuelle.", task.id));
        }
        let completed_dependencies = task.depends_on.iter().filter_map(|dependency| {
            plan.tasks.iter().find(|candidate| candidate.id == *dependency)
        }).map(|dependency| {
            let result = dependency.result.as_deref().map(|text| {
                serde_json::from_str::<serde_json::Value>(text).unwrap_or_else(|_| json!(text))
            });
            json!({"task_id": dependency.id, "title": dependency.title, "result": result})
        }).collect::<Vec<_>>();
        return print_json(&json!({
            "schema_version": 1,
            "ready": true,
            "run_id": plan.run_id,
            "project_title": plan.project_title,
            "recipe_id": plan.recipe_id,
            "recipe_version": plan.recipe_version,
            "content_family": plan.content_family,
            "production_approach": plan.production_approach,
            "media_mode": plan.media_mode,
            "brief": plan.brief,
            "inputs": plan.inputs,
            "task": {"id": task.id, "title": task.title, "depends_on": task.depends_on, "output_contract": contract},
            "completed_dependencies": completed_dependencies,
            "result_schema": crate::agent_contract::result_schema(contract, &plan.inputs.keys().cloned().collect::<Vec<_>>())
        }));
    }
    print_json(&json!({
        "schema_version": 1,
        "ready": false,
        "run_id": plan.run_id,
        "plan_status": plan.status,
        "pending_agent_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::AgentPlan && task.status != "completed").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>(),
        "pending_review_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::HumanReview && task.status == "awaiting_review").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>()
    }))
}

fn submit_task(run_id: &str, task_id: &str, submission_path: &str) -> Result<(), String> {
    let path = Path::new(submission_path);
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire le résultat {} : {error}", path.display()))?;
    if !metadata.is_file() {
        return Err("Le résultat agent doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > MAX_SUBMISSION_BYTES {
        return Err("Le résultat agent dépasse la limite de 2 Mio.".to_owned());
    }
    let contents = fs::read(path)
        .map_err(|error| format!("Impossible d’ouvrir le résultat {} : {error}", path.display()))?;
    if contents.len() as u64 > MAX_SUBMISSION_BYTES {
        return Err("Le résultat agent a dépassé la limite de 2 Mio pendant sa lecture.".to_owned());
    }
    let submission: AgentTaskSubmission = serde_json::from_slice(&contents)
        .map_err(|error| format!("Enveloppe de résultat JSON invalide : {error}"))?;
    if submission.schema_version != 1 {
        return Err(format!("Version de résultat non prise en charge : {}.", submission.schema_version));
    }
    if submission.run_id != run_id || submission.task_id != task_id {
        return Err("Les identifiants run_id/task_id du fichier ne correspondent pas à la commande.".to_owned());
    }

    let mut database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    let recipe = load_matching_recipe(&plan)?;
    let definition = recipe.tasks.iter().find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche inconnue dans le catalogue : {task_id}."))?;
    if definition.executor != ExecutorKind::AgentPlan {
        return Err(format!("La tâche {task_id} n’est pas ouverte à une soumission agent."));
    }
    let contract = definition.output_contract
        .ok_or_else(|| format!("La tâche {task_id} ne déclare aucun contrat de sortie."))?;
    let planned_task = plan.tasks.iter().find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche absente du plan : {task_id}."))?;
    if planned_task.output_contract != Some(contract) {
        return Err(format!("Le contrat du plan pour {task_id} diffère du catalogue; recrée ce plan."));
    }
    let validated_result = crate::agent_contract::validate_result(contract, &submission.result, &plan)?;
    let result_json = serde_json::to_string_pretty(&validated_result)
        .map_err(|error| format!("Impossible de sérialiser le résultat validé : {error}"))?;
    let updated = database.submit_agent_result(run_id, task_id, contract, &result_json)?;
    print_json(&json!({"accepted": true, "run_id": run_id, "task_id": task_id, "plan_status": updated.status, "plan": updated}))
}

fn load_matching_recipe(plan: &RunPlan) -> Result<RecipeManifest, String> {
    catalog::load_recipes()?.into_iter()
        .find(|recipe| recipe.id == plan.recipe_id && recipe.version == plan.recipe_version)
        .ok_or_else(|| format!("La recette {} v{} de ce plan n’existe plus dans le catalogue.", plan.recipe_id, plan.recipe_version))
}

fn load_request(request_path: &str) -> Result<(RecipeManifest, PlanRequest), String> {
    let path = Path::new(request_path);
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la demande {} : {error}", path.display()))?;
    if !metadata.is_file() {
        return Err("La demande doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > MAX_REQUEST_BYTES {
        return Err("La demande dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = fs::read(path)
        .map_err(|error| format!("Impossible d’ouvrir la demande {} : {error}", path.display()))?;
    if contents.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande a dépassé la limite de 1 Mio pendant sa lecture.".to_owned());
    }
    let request: PlanRequest = serde_json::from_slice(&contents)
        .map_err(|error| format!("Demande JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err(format!(
            "Version de demande non prise en charge : {}.",
            request.schema_version
        ));
    }
    let recipe = catalog::load_recipes()?
        .into_iter()
        .find(|recipe| recipe.id == request.recipe_id)
        .ok_or_else(|| format!("Recette inconnue : {}.", request.recipe_id))?;
    Ok((recipe, request))
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Impossible de sérialiser la réponse JSON : {error}"))?;
    println!("{json}");
    Ok(())
}

fn print_help() {
    eprintln!(
        "Track Content native agent commands:\n\
         recipes\n\
         validate <request.json>\n\
         create <request.json>\n\
         show <run-id>\n\
         run-checks <run-id>\n\
         next-task <run-id>\n\
         submit-task <run-id> <task-id> <result.json>\n\n\
         Requests use schema_version, recipe_id, project_title, brief, and optional inputs."
    );
}
