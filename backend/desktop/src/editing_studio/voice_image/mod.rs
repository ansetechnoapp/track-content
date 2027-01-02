//! Correspondance voix ↔ image : ce qui est dit doit être ce qui est montré.
//!
//! Trois preuves, dans l'ordre du montage :
//! 1. `contract` — avant la recherche de médias, chaque phrase dit ce qu'elle montre ;
//! 2. `placement` — le média prévu est vraiment à l'écran pendant sa phrase ;
//! 3. `observation` — un regard qui n'a pas le texte décrit l'image, Rust confronte au contrat.
//!
//! Le contrat vit dans `ScriptVisualPassage` (source unique). Rien ici n'écrit la timeline.

pub mod contract;
pub mod observation;
pub mod placement;
pub mod plan_gate;
pub mod sheet;
pub mod store;
pub mod viewer;
pub mod words;

#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{ScriptVisualPassage, VisualBeatRole, VisualDecision, VisualTargetMedium};

/// Façon de représenter une phrase à l'écran.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RepresentationMode {
    #[default]
    Unspecified,
    /// La chose nommée est visible (« camion » → un camion).
    LiteralSubject,
    /// L'action est visible en train de se faire (« courir » → quelqu'un court).
    Action,
    /// Le logo ou l'interface de la marque citée.
    BrandOrUi,
    /// Le chiffre, la comparaison ou le mécanisme, dessiné.
    DataDiagram,
    /// Image indirecte : elle doit être justifiée.
    Metaphor,
    /// Texte seul : rare et justifié.
    Typography,
    /// Le plan précédent continue volontairement.
    Continuation,
}

/// Ce que l'écran doit montrer pendant une phrase.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceImageContract {
    pub mode: RepresentationMode,
    /// Ce que la phrase veut dire, en peu de mots.
    pub key_idea: String,
    /// Ce que le spectateur voit, concrètement.
    pub shown: String,
    /// Éléments à reconnaître sans le son. Synonymes séparés par `|` (`camion|poids lourd`).
    pub must_show: Vec<String>,
    /// Mot de la phrase sur lequel l'image arrive.
    pub trigger_word: String,
    /// Raison d'une métaphore, d'un texte seul, d'une continuation ou d'une marque non montrée.
    pub rationale: String,
}

impl VoiceImageContract {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Limites de taille ; le sens est contrôlé par `contract::check_contracts`.
    pub fn validate_bounds(&self) -> Result<(), String> {
        let too_long = self.key_idea.chars().count() > 400
            || self.shown.chars().count() > 1_000
            || self.trigger_word.chars().count() > 80
            || self.rationale.chars().count() > 600
            || self.must_show.len() > 8
            || self
                .must_show
                .iter()
                .any(|term| term.trim().is_empty() || term.chars().count() > 160);
        if too_long {
            return Err("Contrat voix-image hors limites (8 éléments au plus, 160 caractères chacun).".into());
        }
        Ok(())
    }
}

/// Un écart précis, lisible par l'agent qui doit le corriger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VoiceImageFinding {
    pub code: String,
    pub passage_id: String,
    pub start_us: Option<i64>,
    pub message: String,
}

impl VoiceImageFinding {
    fn on(passage: &ScriptVisualPassage, code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            passage_id: passage.passage_id.clone(),
            start_us: passage.start_us,
            message: message.into(),
        }
    }

    fn global(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            passage_id: String::new(),
            start_us: None,
            message: message.into(),
        }
    }
}

/// Une phrase demande une image, sauf silence visuel décidé.
pub fn requires_visual(passage: &ScriptVisualPassage) -> bool {
    passage.decision != VisualDecision::NoVisual
        && passage.visual_role != VisualBeatRole::Breathing
        && passage.target_medium != VisualTargetMedium::AudioOnly
        && !passage.text.trim().is_empty()
}

/// Résumé court : compte, puis les premiers écarts avec leur instant.
pub fn summarize(findings: &[VoiceImageFinding]) -> String {
    let shown: Vec<String> = findings
        .iter()
        .take(5)
        .map(|finding| match finding.start_us {
            Some(us) => format!(
                "{} à {}:{:02} : {}",
                finding.code,
                us / 60_000_000,
                (us / 1_000_000) % 60,
                finding.message
            ),
            None => format!("{} : {}", finding.code, finding.message),
        })
        .collect();
    format!("{} écart(s). {}", findings.len(), shown.join(" | "))
}
