use crate::domain::{PlannedTask, RecipeManifest, RunPlan};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn build_plan(
    recipe: &RecipeManifest,
    project_id: &str,
    project_title: &str,
    brief: &str,
    input_values: &BTreeMap<String, String>,
) -> Result<RunPlan, String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("Un projectId Desktop actif est obligatoire pour préparer un plan.".to_owned());
    }
    let project_title = project_title.trim();
    if project_title.is_empty() {
        return Err("Donne un titre au projet.".to_owned());
    }
    if brief.trim().is_empty() {
        return Err("Décris le résultat attendu dans le brief.".to_owned());
    }

    let declared_inputs: HashSet<&str> = recipe
        .inputs
        .iter()
        .map(|input| input.id.as_str())
        .collect();
    for supplied_id in input_values.keys() {
        if !declared_inputs.contains(supplied_id.as_str()) {
            return Err(format!(
                "Entrée non déclarée dans la recette : {supplied_id}"
            ));
        }
    }

    let mut normalized_inputs = BTreeMap::new();
    for input in &recipe.inputs {
        let value = input_values
            .get(&input.id)
            .map(String::as_str)
            .unwrap_or_default()
            .trim();

        if input.required && value.is_empty() {
            return Err(format!("Il manque l’entrée requise : {}.", input.label));
        }
        if value.is_empty() {
            continue;
        }

        match input.kind {
            crate::domain::InputKind::File if !Path::new(value).is_file() => {
                return Err(format!(
                    "Le fichier indiqué pour « {} » est introuvable.",
                    input.label
                ));
            }
            crate::domain::InputKind::Directory if !Path::new(value).is_dir() => {
                return Err(format!(
                    "Le dossier indiqué pour « {} » est introuvable.",
                    input.label
                ));
            }
            crate::domain::InputKind::FileOrDirectory
                if !Path::new(value).is_file() && !Path::new(value).is_dir() =>
            {
                return Err(format!(
                    "Le fichier ou dossier indiqué pour « {} » est introuvable.",
                    input.label
                ));
            }
            _ => {}
        }
        normalized_inputs.insert(input.id.clone(), value.to_owned());
    }

    let ordered_tasks = topological_order(recipe)?;
    let tasks = ordered_tasks
        .into_iter()
        .enumerate()
        .map(|(index, task)| PlannedTask {
            sequence: index as u32 + 1,
            id: task.id.clone(),
            title: task.title.clone(),
            executor: task.executor.clone(),
            output_contract: task.output_contract,
            depends_on: task.depends_on.clone(),
            resource_locks: task.resource_locks.clone(),
            resource_estimate: task.resource_estimate.clone(),
            local_operation: task.local_operation,
            status: "planned".to_owned(),
            result: None,
            error: None,
            started_at_ms: None,
            finished_at_ms: None,
            duration_ms: None,
        })
        .collect();

    let created_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("Horloge système invalide : {error}"))?
        .as_millis() as i64;

    Ok(RunPlan {
        run_id: uuid::Uuid::new_v4().to_string(),
        project_id: Some(project_id.to_owned()),
        project_title: project_title.to_owned(),
        recipe_id: recipe.id.clone(),
        recipe_version: recipe.version,
        content_family: recipe.content_family.clone(),
        production_approach: recipe.production_approach.clone(),
        media_mode: recipe.media_mode,
        brief: brief.trim().to_owned(),
        inputs: normalized_inputs,
        tasks,
        status: "plan_ready".to_owned(),
        created_at_ms,
        worker_pid: None,
    })
}

fn topological_order(
    recipe: &RecipeManifest,
) -> Result<Vec<&crate::domain::TaskDefinition>, String> {
    let mut indices = HashMap::new();
    for (index, task) in recipe.tasks.iter().enumerate() {
        if indices.insert(task.id.as_str(), index).is_some() {
            return Err(format!("Tâche déclarée plusieurs fois : {}", task.id));
        }
    }

    for task in &recipe.tasks {
        for dependency in &task.depends_on {
            if !indices.contains_key(dependency.as_str()) {
                return Err(format!(
                    "La tâche {} dépend d’une tâche inconnue : {}",
                    task.id, dependency
                ));
            }
        }
    }

    let mut emitted = HashSet::new();
    let mut ordered = Vec::with_capacity(recipe.tasks.len());
    while ordered.len() < recipe.tasks.len() {
        let next = recipe.tasks.iter().find(|task| {
            !emitted.contains(task.id.as_str())
                && task
                    .depends_on
                    .iter()
                    .all(|dependency| emitted.contains(dependency.as_str()))
        });
        let Some(task) = next else {
            return Err("Le graphe de tâches contient une dépendance circulaire.".to_owned());
        };
        emitted.insert(task.id.as_str());
        ordered.push(task);
    }
    Ok(ordered)
}
