use crate::domain::RecipeManifest;

const MANIFESTS: &[&str] = &[
    include_str!("../recipes/software-tutorial.json"),
    include_str!("../recipes/real-product-or-place.json"),
    include_str!("../recipes/data-explainer.json"),
    include_str!("../recipes/fictional-concept.json"),
    include_str!("../recipes/hybrid.json"),
    include_str!("../recipes/test-comparison.json"),
    include_str!("../recipes/before-after.json"),
    include_str!("../recipes/documentary-story.json"),
    include_str!("../recipes/documented-reaction.json"),
];

pub fn load_recipes() -> Result<Vec<RecipeManifest>, String> {
    let mut recipes = Vec::with_capacity(MANIFESTS.len());
    for manifest in MANIFESTS {
        let recipe: RecipeManifest = serde_json::from_str(manifest)
            .map_err(|error| format!("Manifeste de recette invalide : {error}"))?;
        if recipe.schema_version != 3 {
            return Err(format!(
                "Version de schéma non prise en charge pour {} : {}",
                recipe.id, recipe.schema_version
            ));
        }
        let requires_user_source = recipe.inputs.iter().any(|input| input.required);
        match recipe.media_mode {
            crate::domain::MediaMode::UserSourceRequired
            | crate::domain::MediaMode::UserSourcePlusAgentGaps
                if !requires_user_source =>
            {
                return Err(format!(
                    "La recette {} annonce des sources utilisateur requises mais ne déclare aucune entrée obligatoire.",
                    recipe.id
                ));
            }
            crate::domain::MediaMode::AgentCreatesOriginal if requires_user_source => {
                return Err(format!(
                    "La recette {} annonce une création originale mais impose une source utilisateur.",
                    recipe.id
                ));
            }
            _ => {}
        }
        for task in &recipe.tasks {
            if task
                .resource_locks
                .iter()
                .any(|lock| lock.len() > 120 || lock.contains('\r') || lock.contains('\n'))
            {
                return Err(format!(
                    "La tâche {} de {} déclare un verrou de ressource invalide.",
                    task.id, recipe.id
                ));
            }
            if task.local_operation.is_some()
                && !matches!(task.executor, crate::domain::ExecutorKind::ReadOnlyTool)
            {
                return Err(format!(
                    "La tâche {} de {} déclare une opération locale sans être marquée read_only_tool.",
                    task.id, recipe.id
                ));
            }
            match (task.executor, task.output_contract) {
                (crate::domain::ExecutorKind::AgentPlan, Some(_)) => {}
                (crate::domain::ExecutorKind::AgentPlan, None) => {
                    return Err(format!(
                        "La tâche agent {} de {} ne déclare aucun contrat de sortie.",
                        task.id, recipe.id
                    ));
                }
                (_, Some(_)) => {
                    return Err(format!(
                        "La tâche non-agent {} de {} déclare un contrat de sortie agent.",
                        task.id, recipe.id
                    ));
                }
                (_, None) => {}
            }
            match (&task.local_operation, &task.resource_estimate) {
                (Some(_), Some(estimate))
                    if estimate.memory_mib > 0
                        && estimate.memory_mib <= 65_536
                        && estimate.cpu_threads > 0
                        && estimate.cpu_threads <= 64 => {}
                (Some(_), Some(_)) => {
                    return Err(format!(
                        "L’estimation RAM/CPU de la tâche locale {} de {} dépasse les bornes prises en charge.",
                        task.id, recipe.id
                    ));
                }
                (Some(_), None) => {
                    return Err(format!(
                        "La tâche locale {} de {} doit déclarer une estimation RAM/CPU positive.",
                        task.id, recipe.id
                    ));
                }
                (None, Some(_)) => {
                    return Err(format!(
                        "La tâche non locale {} de {} ne doit pas déclarer le budget d’un worker local.",
                        task.id, recipe.id
                    ));
                }
                (None, None) => {}
            }
        }
        recipes.push(recipe);
    }

    recipes.sort_by(|left, right| left.title.cmp(&right.title));
    let mut ids = std::collections::HashSet::new();
    for recipe in &recipes {
        if !ids.insert(recipe.id.as_str()) {
            return Err(format!("Identifiant de recette dupliqué : {}", recipe.id));
        }
    }
    Ok(recipes)
}
