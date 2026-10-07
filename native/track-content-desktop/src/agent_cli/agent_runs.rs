use super::print_json;
use crate::catalog;
use crate::domain::{ExecutorKind, RecipeManifest, RunPlan};
use crate::{planner, storage::Database, worker};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRequest {
    schema_version: u32,
    recipe_id: String,
    project_title: String,
    #[serde(default)]
    project_id: Option<String>,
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
    project_id: String,
    #[serde(default)]
    agent_id: Option<String>,
    result: serde_json::Value,
}

pub(super) fn validate_request(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let project = resolve_plan_project(&request)?;
    let plan = planner::build_plan(
        &recipe,
        &project.project_id,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    print_json(&json!({
        "valid": true,
        "recipe_id": recipe.id,
        "recipe_version": recipe.version,
        "project_id": plan.project_id,
        "project_title": plan.project_title,
        "media_mode": recipe.media_mode,
        "task_count": plan.tasks.len(),
        "inputs": plan.inputs,
    }))
}

pub(super) fn create_plan(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let project = resolve_plan_project(&request)?;
    let plan = planner::build_plan(
        &recipe,
        &project.project_id,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    Database::open()?.save_plan(&plan)?;
    print_json(&plan)
}

fn resolve_plan_project(
    request: &PlanRequest,
) -> Result<crate::storage::NativeProjectSummary, String> {
    let project_id = request.project_id.as_deref().ok_or_else(|| {
        "project_id est obligatoire pour valider ou créer un plan; ajoute l’identifiant exact d’un projet Desktop actif.".to_owned()
    })?;
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le project_id natif {project_id} n’existe pas."))?;
    if request.project_title != project.title {
        return Err(format!(
            "Le titre fourni ne correspond pas exactement au project_id {project_id}; utilise « {} ».",
            project.title
        ));
    }
    Ok(project)
}

pub(super) fn show_run(run_id: &str) -> Result<(), String> {
    let plan = Database::open()?.load_plan(run_id)?;
    print_json(&plan)
}

pub(super) fn show_run_summary(run_id: &str) -> Result<(), String> {
    let plan = Database::open()?.load_plan(run_id)?;
    print_json(&run_summary_json(&plan))
}

fn run_summary_json(plan: &RunPlan) -> Value {
    let completed = plan
        .tasks
        .iter()
        .filter(|task| task.status == "completed")
        .count();
    let pending_agents = plan
        .tasks
        .iter()
        .filter(|task| {
            task.executor == ExecutorKind::AgentPlan
                && !matches!(
                    task.status.as_str(),
                    "completed" | "failed" | "blocked_dependency"
                )
        })
        .count();
    let pending_reviews = plan
        .tasks
        .iter()
        .filter(|task| {
            task.executor == ExecutorKind::HumanReview && task.status == "awaiting_review"
        })
        .count();
    json!({
        "schema_version": 1,
        "run_id": plan.run_id,
        "project_id": plan.project_id,
        "project_title": plan.project_title,
        "recipe_id": plan.recipe_id,
        "recipe_version": plan.recipe_version,
        "status": plan.status,
        "progress": {
            "completed": completed,
            "total": plan.tasks.len(),
            "pending_agent_tasks": pending_agents,
            "pending_human_reviews": pending_reviews,
        },
        "tasks": plan.tasks.iter().map(|task| json!({
            "task_id": task.id,
            "title": task.title,
            "executor": task.executor,
            "status": task.status,
            "depends_on": task.depends_on,
            "error": task.error,
        })).collect::<Vec<_>>(),
    })
}

pub(super) fn run_local_checks(run_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    database.recover_interrupted()?;
    let plan = database.load_plan(run_id)?;
    drop(database);
    let plan = worker::execute_local_checks(plan)?;
    print_json(&plan)
}

pub(super) fn run_worker_checks(run_id: &str) -> Result<(), String> {
    let plan = worker::execute_checks_with_inherited_lease(run_id)?;
    print_json(&plan)
}

pub(super) fn next_task(run_id: &str, claim_owner: Option<&String>) -> Result<(), String> {
    let mut database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    database.validate_plan_project(&plan)?;
    if plan.status == "running_checks" {
        return Err(format!(
            "Le plan {run_id} exécute encore ses contrôles locaux."
        ));
    }
    let recipe = load_matching_recipe(&plan)?;
    let mut claimed_by_other_count = 0;
    for task in &plan.tasks {
        if task.executor != ExecutorKind::AgentPlan
            || matches!(
                task.status.as_str(),
                "completed" | "failed" | "blocked_dependency"
            )
        {
            continue;
        }
        let dependencies_ready = task.depends_on.iter().all(|dependency| {
            plan.tasks
                .iter()
                .find(|candidate| candidate.id == *dependency)
                .is_some_and(|candidate| candidate.status == "completed")
        });
        if !dependencies_ready {
            continue;
        }
        let definition = recipe
            .tasks
            .iter()
            .find(|candidate| candidate.id == task.id)
            .ok_or_else(|| {
                format!(
                    "La tâche {} n’existe plus dans le catalogue de recette.",
                    task.id
                )
            })?;
        let contract = definition.output_contract.ok_or_else(|| {
            format!(
                "La tâche {} n’a pas de contrat de sortie dans le catalogue.",
                task.id
            )
        })?;
        if task.output_contract != Some(contract) {
            return Err(format!(
                "Le contrat sauvegardé de {} diffère du catalogue; recrée ce plan avec la recette actuelle.",
                task.id
            ));
        }
        let task_claim = if let Some(agent_id) = claim_owner {
            match database.claim_agent_task(run_id, &task.id, agent_id, 900) {
                Ok(claim) => Some(claim),
                Err(error) if error.starts_with("AGENT_TASK_ALREADY_CLAIMED:") => {
                    claimed_by_other_count += 1;
                    continue;
                }
                Err(error) => return Err(error),
            }
        } else {
            if database
                .active_agent_task_claim(run_id, &task.id)?
                .is_some()
            {
                claimed_by_other_count += 1;
                continue;
            }
            None
        };
        let completed_dependencies = task
            .depends_on
            .iter()
            .filter_map(|dependency| {
                plan.tasks
                    .iter()
                    .find(|candidate| candidate.id == *dependency)
            })
            .map(|dependency| {
                let result = dependency.result.as_deref().map(|text| {
                    serde_json::from_str::<serde_json::Value>(text).unwrap_or_else(|_| json!(text))
                });
                json!({"task_id": dependency.id, "title": dependency.title, "result": result})
            })
            .collect::<Vec<_>>();
        return print_json(&json!({
            "schema_version": 1,
            "ready": true,
            "run_id": plan.run_id,
            "project_id": plan.project_id,
            "project_title": plan.project_title,
            "recipe_id": plan.recipe_id,
            "recipe_version": plan.recipe_version,
            "content_family": plan.content_family,
            "production_approach": plan.production_approach,
            "media_mode": plan.media_mode,
            "brief": plan.brief,
            "inputs": plan.inputs,
            "task": {"id": task.id, "title": task.title, "depends_on": task.depends_on, "output_contract": contract},
            "task_claim": task_claim,
            "completed_dependencies": completed_dependencies,
            "result_schema": crate::agent_contract::result_schema(contract, &plan.inputs.keys().cloned().collect::<Vec<_>>())
        }));
    }
    print_json(&json!({
        "schema_version": 1,
        "ready": false,
        "run_id": plan.run_id,
        "project_id": plan.project_id,
        "plan_status": plan.status,
        "reason": if claimed_by_other_count > 0 { Some("all_ready_tasks_claimed") } else { None },
        "pending_agent_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::AgentPlan && task.status != "completed").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>(),
        "pending_review_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::HumanReview && task.status == "awaiting_review").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>()
    }))
}

pub(super) fn release_agent_task_claim(
    run_id: &str,
    task_id: &str,
    agent_id: &str,
) -> Result<(), String> {
    let mut database = Database::open()?;
    database.release_agent_task_claim(run_id, task_id, agent_id)?;
    print_json(&json!({
        "schema_version": 1,
        "released": true,
        "run_id": run_id,
        "task_id": task_id,
        "agent_id": agent_id,
    }))
}

pub(super) fn submit_task(
    run_id: &str,
    task_id: &str,
    submission_path: &str,
) -> Result<(), String> {
    let path = Path::new(submission_path);
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire le résultat {} : {error}",
            path.display()
        )
    })?;
    if !metadata.is_file() {
        return Err("Le résultat agent doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > super::MAX_SUBMISSION_BYTES {
        return Err("Le résultat agent dépasse la limite de 2 Mio.".to_owned());
    }
    let contents = fs::read(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir le résultat {} : {error}",
            path.display()
        )
    })?;
    if contents.len() as u64 > super::MAX_SUBMISSION_BYTES {
        return Err(
            "Le résultat agent a dépassé la limite de 2 Mio pendant sa lecture.".to_owned(),
        );
    }
    let submission: AgentTaskSubmission = serde_json::from_slice(&contents)
        .map_err(|error| format!("Enveloppe de résultat JSON invalide : {error}"))?;
    if submission.schema_version != 1 {
        return Err(format!(
            "Version de résultat non prise en charge : {}.",
            submission.schema_version
        ));
    }
    if submission
        .agent_id
        .as_deref()
        .is_some_and(|agent_id| agent_id.trim().is_empty() || agent_id.chars().count() > 120)
    {
        return Err("agent_id de soumission doit contenir de 1 à 120 caractères.".to_owned());
    }
    if submission.run_id != run_id || submission.task_id != task_id {
        return Err(
            "Les identifiants run_id/task_id du fichier ne correspondent pas à la commande."
                .to_owned(),
        );
    }

    let mut database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    validate_submission_project_id(&submission.project_id, plan.project_id.as_deref())?;
    database.validate_plan_project(&plan)?;
    let recipe = load_matching_recipe(&plan)?;
    let definition = recipe
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche inconnue dans le catalogue : {task_id}."))?;
    if definition.executor != ExecutorKind::AgentPlan {
        return Err(format!(
            "La tâche {task_id} n’est pas ouverte à une soumission agent."
        ));
    }
    let contract = definition
        .output_contract
        .ok_or_else(|| format!("La tâche {task_id} ne déclare aucun contrat de sortie."))?;
    let planned_task = plan
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche absente du plan : {task_id}."))?;
    if planned_task.output_contract != Some(contract) {
        return Err(format!(
            "Le contrat du plan pour {task_id} diffère du catalogue; recrée ce plan."
        ));
    }
    let validated_result =
        crate::agent_contract::validate_result(contract, &submission.result, &plan)?;
    let result_json = serde_json::to_string_pretty(&validated_result)
        .map_err(|error| format!("Impossible de sérialiser le résultat validé : {error}"))?;
    let updated = database.submit_agent_result(
        run_id,
        task_id,
        contract,
        &result_json,
        submission.agent_id.as_deref(),
    )?;
    let summary = run_summary_json(&updated);
    print_json(&json!({
        "schema_version": 1,
        "accepted": true,
        "run_id": run_id,
        "task_id": task_id,
        "project_id": submission.project_id,
        "plan_status": updated.status,
        "progress": summary["progress"],
        "next_action": if updated.status == "completed" {
            "complete"
        } else if summary["progress"]["pending_human_reviews"].as_u64().unwrap_or(0) > 0
            && summary["progress"]["pending_agent_tasks"].as_u64().unwrap_or(0) == 0
        {
            "human_review"
        } else {
            "agent_or_local_checks"
        },
    }))
}

fn validate_submission_project_id(
    submission_project_id: &str,
    plan_project_id: Option<&str>,
) -> Result<(), String> {
    if submission_project_id.trim().is_empty() || submission_project_id.chars().count() > 150 {
        return Err(
            "Le project_id de la soumission est vide ou dépasse 150 caractères.".to_owned(),
        );
    }
    let Some(plan_project_id) = plan_project_id else {
        return Err(
            "Ce plan historique sans project_id ne peut pas accepter de résultat agent.".to_owned(),
        );
    };
    if submission_project_id != plan_project_id {
        return Err(format!(
            "Le project_id de la soumission ne correspond pas au projet du plan ({plan_project_id})."
        ));
    }
    Ok(())
}

fn load_matching_recipe(plan: &RunPlan) -> Result<RecipeManifest, String> {
    let recipes = catalog::load_recipes()?;
    if let Some(recipe) = recipes
        .iter()
        .find(|recipe| recipe.id == plan.recipe_id && recipe.version == plan.recipe_version)
    {
        return Ok(recipe.clone());
    }

    // Keep unfinished v2 plans resumable after the sound-design contract upgrade.
    // The plan retains its original task IDs/contracts; restore v1 only for those
    // existing storyboard steps, and ignore tasks introduced by the newer recipe.
    let Some(mut recipe) = recipes
        .into_iter()
        .find(|recipe| recipe.id == plan.recipe_id && recipe.version == 3)
        .filter(|_| plan.recipe_version == 2)
    else {
        return Err(format!(
            "La recette {} v{} de ce plan n’existe plus dans le catalogue.",
            plan.recipe_id, plan.recipe_version
        ));
    };
    let planned_ids = plan
        .tasks
        .iter()
        .map(|task| task.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let planned_by_id = plan
        .tasks
        .iter()
        .map(|task| (task.id.as_str(), task))
        .collect::<std::collections::HashMap<_, _>>();
    recipe
        .tasks
        .retain(|task| planned_ids.contains(task.id.as_str()));
    if recipe.tasks.len() != plan.tasks.len() {
        return Err(format!(
            "Les étapes de la recette {} v{} ne correspondent plus au plan enregistré.",
            plan.recipe_id, plan.recipe_version
        ));
    }
    for task in &mut recipe.tasks {
        let Some(planned) = planned_by_id.get(task.id.as_str()) else {
            return Err(format!(
                "La tâche {} du plan ne correspond plus au catalogue.",
                task.id
            ));
        };
        if task.executor != planned.executor {
            return Err(format!(
                "Le type d’exécution de la tâche {} a changé depuis la recette v{}.",
                task.id, plan.recipe_version
            ));
        }
        if planned.output_contract == Some(crate::domain::AgentOutputContract::ProductionPlanV1)
            && task.output_contract == Some(crate::domain::AgentOutputContract::ProductionPlanV2)
        {
            task.output_contract = Some(crate::domain::AgentOutputContract::ProductionPlanV1);
        }
        if task.output_contract != planned.output_contract {
            return Err(format!(
                "Le contrat de sortie de la tâche {} ne correspond plus à la recette v{}.",
                task.id, plan.recipe_version
            ));
        }
    }
    recipe.version = plan.recipe_version;
    Ok(recipe)
}

fn load_request(request_path: &str) -> Result<(RecipeManifest, PlanRequest), String> {
    let path = Path::new(request_path);
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la demande {} : {error}", path.display()))?;
    if !metadata.is_file() {
        return Err("La demande doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > super::MAX_REQUEST_BYTES {
        return Err("La demande dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = fs::read(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir la demande {} : {error}",
            path.display()
        )
    })?;
    if contents.len() as u64 > super::MAX_REQUEST_BYTES {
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

#[cfg(test)]
mod agent_contract_tests {
    #[test]
    fn plan_request_keeps_legacy_v1_readable_but_actions_require_exact_project_id() {
        let legacy = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","brief":"Pr\u00e9parer le tutoriel."}"#;
        let legacy_request: super::PlanRequest = serde_json::from_slice(legacy).unwrap();
        assert_eq!(legacy_request.project_id, None);
        assert!(
            super::resolve_plan_project(&legacy_request)
                .unwrap_err()
                .contains("project_id est obligatoire")
        );

        let linked = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","project_id":"project-a","brief":"Pr\u00e9parer le tutoriel."}"#;
        let linked_request: super::PlanRequest = serde_json::from_slice(linked).unwrap();
        assert_eq!(linked_request.project_id.as_deref(), Some("project-a"));

        let unknown = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","project_id":"project-a","brief":"Pr\u00e9parer le tutoriel.","shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<super::PlanRequest>(unknown).is_err());
    }

    #[test]
    fn agent_task_submission_requires_the_exact_project_id_of_its_plan() {
        let valid = br#"{"schema_version":1,"run_id":"7616e8cf-2aef-428a-a8d0-e9c87096bf86","task_id":"draft-outline","project_id":"project-a","result":{}}"#;
        let submission: super::AgentTaskSubmission = serde_json::from_slice(valid).unwrap();
        assert_eq!(submission.project_id, "project-a");
        assert!(
            super::validate_submission_project_id(&submission.project_id, Some("project-a"))
                .is_ok()
        );
        assert!(
            super::validate_submission_project_id(&submission.project_id, Some("project-b"))
                .unwrap_err()
                .contains("ne correspond pas")
        );
        assert!(
            super::validate_submission_project_id(&submission.project_id, None)
                .unwrap_err()
                .contains("plan historique")
        );
        let too_long_project_id = "x".repeat(151);
        assert!(
            super::validate_submission_project_id(&too_long_project_id, Some("project-a"))
                .unwrap_err()
                .contains("150 caractères")
        );

        let missing_project_id = br#"{"schema_version":1,"run_id":"7616e8cf-2aef-428a-a8d0-e9c87096bf86","task_id":"draft-outline","result":{}}"#;
        assert!(serde_json::from_slice::<super::AgentTaskSubmission>(missing_project_id).is_err());
    }
}
