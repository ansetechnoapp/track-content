//! Contrôles `voice_image_*` : la voix et l'image disent la même chose.

use serde_json::json;

use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, ActivePlanStepRecord, PlanCheckResult};
use super::{CompleteStepRequest, result};
use crate::editing_studio::voice_image::{
    VoiceImageFinding, contract::check_contracts, observation::check_observations,
    placement::check_placement, store::VoiceImageStore, summarize,
};
use crate::editing_studio::{Composition, ScriptVisualDocument};
use crate::niche_forge::AutoCheckSpec;
use crate::niche_forge::mandatory_checks::{CONTRACT_READY, ON_SCREEN, SEEN};

pub(super) fn evaluate_voice_image_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    step: &ActivePlanStepRecord,
    request: &CompleteStepRequest,
    composition: Option<&Composition>,
    check: &AutoCheckSpec,
) -> Option<PlanCheckResult> {
    if !matches!(check.kind.as_str(), CONTRACT_READY | ON_SCREEN | SEEN) {
        return None;
    }
    let composition_id = composition
        .map(|c| c.composition_id.clone())
        .or_else(|| request.composition_id.clone())
        .unwrap_or_else(|| "main".to_owned());
    let document = match store
        .studio
        .load_script_visual_document_for_composition(&plan.project_id, Some(&composition_id))
    {
        Ok(found) => found.unwrap_or_else(|| {
            ScriptVisualDocument::new_for_composition(&plan.project_id, Some(&composition_id))
        }),
        Err(error) => return Some(result(check, false, json!({ "error": "document" }), error)),
    };
    // Un quiz natif n'a pas de phrases illustrées.
    if document.passages.is_empty() && composition.is_some_and(|c| !c.quiz_clips.is_empty()) {
        return Some(result(
            check,
            true,
            json!({ "quizExempt": true }),
            "Exemption format Quiz natif.",
        ));
    }
    let mut independent = None;
    let findings = match (check.kind.as_str(), composition) {
        (CONTRACT_READY, _) => check_contracts(&document),
        // Plan sans aucun montage (gabarit personnalisé) : rien à comparer à la livraison.
        // Les gabarits vidéo passent par les étapes 12 et 15, qui exigent une composition.
        (_, None)
            if step.step_key == "final_export_and_archive" && request.composition_id.is_none() =>
        {
            return Some(result(check, true, json!(null), "Aucun montage dans ce projet."));
        }
        (_, None) => {
            return Some(result(
                check,
                false,
                json!(null),
                "Aucune composition à comparer à la voix.",
            ));
        }
        (kind, Some(composition)) => {
            let mut findings = check_contracts(&document);
            if findings.is_empty() {
                findings = if kind == ON_SCREEN {
                    check_placement(&document, composition)
                } else {
                    match observed(store, plan, &document, composition) {
                        Ok((found, by_others)) => {
                            independent = Some(by_others);
                            found
                        }
                        Err(error) => {
                            return Some(result(check, false, json!({ "error": "store" }), error));
                        }
                    }
                };
            }
            findings
        }
    };
    let passed = findings.is_empty();
    Some(result(
        check,
        passed,
        json!({
            "passageCount": document.passages.len(),
            "findingCount": findings.len(),
            "independentLook": independent,
        }),
        if passed {
            "La voix et l'image concordent.".to_owned()
        } else {
            format!(
                "{} Détail : `editing-studio voice-image check {}`.",
                summarize(&findings),
                plan.project_id
            )
        },
    ))
}

/// Écarts du regard, et si tous les regards viennent d'un autre que l'agent monteur.
fn observed(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    document: &ScriptVisualDocument,
    composition: &Composition,
) -> Result<(Vec<VoiceImageFinding>, bool), String> {
    let path = store.database.connection.path().unwrap_or_default();
    let connection = rusqlite::Connection::open(path)
        .map_err(|e| format!("Base voix-image impossible à ouvrir : {e}"))?;
    let looks = VoiceImageStore::from_database(crate::storage::Database { connection })?
        .observations(&plan.project_id, &composition.composition_id)?;
    let independent = !looks.is_empty() && looks.iter().all(|look| look.independent);
    Ok((check_observations(document, composition, &looks), independent))
}
