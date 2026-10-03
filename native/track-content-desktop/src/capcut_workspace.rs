use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

const MAX_TEMPLATES: usize = 100;
const MAX_STEPS: usize = 24;

const TRANSITION_SLUGS: &[&str] = &[
    "bandes-dynamiques",
    "balayage-avec-bogue",
    "balayage-avec-zoom",
    "balayage-eclat",
    "balayage-arc",
    "centre-agrandi",
    "decalage-echo",
    "decoupage-balayage",
    "distorsion-cauchemardesque",
    "effacement-ondulant",
    "flash-couleurs",
    "flou-focalisation",
    "flux-liquide",
    "fondu-panneau",
    "fonte-rotative",
    "fuite-solaire",
    "morphing-rvb",
    "parcours-domino",
    "pieces-grille",
    "pixellise",
    "publier-3d",
    "rayures-decalees",
    "retournement-collage",
    "retour-bas",
    "rotation-doigt",
    "scintillement-flou",
    "vue-bleu-rose",
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CapcutTransitionTemplate {
    pub id: String,
    pub name: String,
    pub steps: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CapcutTemplateFile {
    schema_version: u8,
    format: String,
    templates: Vec<CapcutTransitionTemplate>,
}

pub fn known_transition_slugs() -> &'static [&'static str] {
    TRANSITION_SLUGS
}

pub fn validate_templates(
    templates: Vec<CapcutTransitionTemplate>,
) -> Result<Vec<CapcutTransitionTemplate>, String> {
    if templates.len() > MAX_TEMPLATES {
        return Err(format!(
            "Un maximum de {MAX_TEMPLATES} templates CapCut est autorisé."
        ));
    }
    let mut ids = BTreeSet::new();
    for template in &templates {
        let id = template.id.trim();
        let name = template.name.trim();
        if id.is_empty()
            || id.len() > 120
            || !id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        {
            return Err("L’identifiant d’un template CapCut doit contenir de 1 à 120 lettres, chiffres, tirets ou soulignements.".to_owned());
        }
        if !ids.insert(id.to_owned()) {
            return Err(format!("Identifiant de template CapCut répété : {id}."));
        }
        if name.is_empty() || name.chars().count() > 120 {
            return Err(
                "Le nom d’un template CapCut doit contenir de 1 à 120 caractères.".to_owned(),
            );
        }
        if template.steps.is_empty() || template.steps.len() > MAX_STEPS {
            return Err(format!(
                "Le template « {name} » doit contenir de 1 à {MAX_STEPS} transitions."
            ));
        }
        for step in &template.steps {
            if !TRANSITION_SLUGS.contains(&step.as_str()) {
                return Err(format!("Transition inconnue dans « {name} » : {step}."));
            }
        }
    }
    Ok(templates)
}

pub fn parse_template_file(raw: &str) -> Result<Vec<CapcutTransitionTemplate>, String> {
    let file: CapcutTemplateFile = serde_json::from_str(raw)
        .map_err(|error| format!("Fichier de templates CapCut invalide : {error}"))?;
    if file.schema_version != 1 || file.format != "track-content-capcut-templates-v1" {
        return Err(
            "Le fichier doit utiliser track-content-capcut-templates-v1 (version 1).".to_owned(),
        );
    }
    validate_templates(file.templates)
}

pub fn serialize_template_file(templates: &[CapcutTransitionTemplate]) -> Result<String, String> {
    let templates = validate_templates(templates.to_vec())?;
    serde_json::to_string_pretty(&CapcutTemplateFile {
        schema_version: 1,
        format: "track-content-capcut-templates-v1".to_owned(),
        templates,
    })
    .map_err(|error| format!("Impossible de préparer le fichier de templates CapCut : {error}"))
}

pub fn parse_stored_templates(raw: &str) -> Result<Vec<CapcutTransitionTemplate>, String> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|error| format!("Le réglage de templates CapCut est illisible : {error}"))?;
    let templates = serde_json::from_value::<Vec<CapcutTransitionTemplate>>(value)
        .map_err(|error| format!("Le réglage de templates CapCut est invalide : {error}"))?;
    validate_templates(templates)
}

#[cfg(test)]
mod tests {
    use super::{
        CapcutTransitionTemplate, parse_stored_templates, parse_template_file,
        serialize_template_file, validate_templates,
    };

    fn template(id: &str, name: &str, steps: &[&str]) -> CapcutTransitionTemplate {
        CapcutTransitionTemplate {
            id: id.to_owned(),
            name: name.to_owned(),
            steps: steps.iter().map(|step| (*step).to_owned()).collect(),
        }
    }

    #[test]
    fn template_file_round_trips_with_a_versioned_closed_contract() {
        let source = vec![template(
            "custom-1",
            "Rythme doux",
            &["fondu-panneau", "flou-focalisation"],
        )];
        let raw = serialize_template_file(&source).unwrap();
        assert_eq!(parse_template_file(&raw).unwrap(), source);
        assert_eq!(
            parse_stored_templates(&serde_json::to_string(&source).unwrap()).unwrap(),
            source
        );
    }

    #[test]
    fn template_validation_rejects_unknown_fields_slugs_and_duplicate_ids() {
        assert!(parse_template_file(r#"{"schema_version":1,"format":"track-content-capcut-templates-v1","templates":[],"shell":"cmd"}"#).is_err());
        assert!(
            validate_templates(vec![
                template("same", "A", &["fondu-panneau"]),
                template("same", "B", &["flash-couleurs"])
            ])
            .is_err()
        );
        assert!(validate_templates(vec![template("ok", "Erreur", &["not-a-transition"])]).is_err());
        assert!(parse_template_file(r#"{"schema_version":2,"format":"track-content-capcut-templates-v1","templates":[]}"#).is_err());
    }
}
