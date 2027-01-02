//! Contrôles attachés à une étape quel que soit l'âge du plan.
//!
//! Les nouveaux gabarits les affichent ; le vérificateur les ajoute aux plans déjà lancés.
//! Retirer un contrôle d'un gabarit ne suffit donc pas à le contourner.

use serde_json::json;

use super::AutoCheckSpec;

pub const CONTRACT_READY: &str = "voice_image_contract_ready";
pub const ON_SCREEN: &str = "voice_image_on_screen";
pub const SEEN: &str = "voice_image_seen";

pub fn mandatory_checks(step_key: &str) -> Vec<AutoCheckSpec> {
    let kinds: &[&str] = match step_key {
        "visual_shot_list" => &["storyboard_intention_ready", CONTRACT_READY],
        "visual_coverage_check" => &["storyboard_illustrated_audited", CONTRACT_READY],
        "timeline_rough_cut" => &[ON_SCREEN],
        "pacing_and_style_self_audit" | "final_export_and_archive" => &[ON_SCREEN, SEEN],
        _ => &[],
    };
    kinds
        .iter()
        .map(|kind| AutoCheckSpec {
            kind: (*kind).to_owned(),
            operator: "eq".to_owned(),
            value: json!(true),
            label: label(kind).to_owned(),
        })
        .collect()
}

fn label(kind: &str) -> &'static str {
    match kind {
        "storyboard_intention_ready" => {
            "Porte A : Storyboard d'intention prêt (plans, matières, voix ≥ 95 %)"
        }
        "storyboard_illustrated_audited" => {
            "Porte B : Storyboard illustré, 0 carte de travail, planche PNG & audit-mark frais"
        }
        CONTRACT_READY => "Voix ↔ image : chaque phrase dit ce qu'elle montre",
        ON_SCREEN => "Voix ↔ image : l'image prévue est à l'écran pendant sa phrase",
        _ => "Voix ↔ image : un regard sans le texte reconnaît ce qui est dit",
    }
}

/// Ajoute les contrôles obligatoires absents, sans doubler ceux du gabarit.
pub fn with_mandatory_checks(step_key: &str, mut checks: Vec<AutoCheckSpec>) -> Vec<AutoCheckSpec> {
    for mandatory in mandatory_checks(step_key) {
        if !checks.iter().any(|check| check.kind == mandatory.kind) {
            checks.push(mandatory);
        }
    }
    checks
}
