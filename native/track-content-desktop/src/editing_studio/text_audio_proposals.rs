//! Propositions créatives comparables sous forme de partitions pour l'atelier Texte & audio.
//!
//! Un agent produit entre une et seize partitions sur une révision
//! précise d'une composition, selon la demande. Chaque partition décrit des opérations
//! typées appliquées plus tard de façon atomique, après re-vérification
//! de la révision et rejeu complet sur un clone.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::composition::{Composition, CompositionRenderEngine, TextClip};
use super::creative_system::{MotionElement, engine_supports_element};
use super::text_audio::{TextAudioEdit, TextTreatment};

pub const PROPOSALS_SCHEMA_VERSION: u32 = 1;
pub const MIN_PROPOSALS_PER_SET: usize = 1;
pub const MAX_PROPOSALS_PER_SET: usize = 16;
pub const MAX_PROPOSAL_OPERATIONS: usize = 500;
pub const MAX_PROPOSAL_LABEL_CHARS: usize = 120;
pub const MAX_PROPOSAL_INTENTION_CHARS: usize = 2_000;
pub const MAX_PROPOSAL_EXPLANATION_CHARS: usize = 4_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProposalOperation {
    AddTextClip {
        clip: TextClip,
        #[serde(default)]
        treatment: Option<TextTreatment>,
    },
    UpdateTextClip {
        clip: TextClip,
    },
    RemoveTextClip {
        clip_id: String,
    },
    AddMotionElement {
        element: MotionElement,
    },
    UpdateMotionElement {
        element: MotionElement,
    },
    RemoveMotionElement {
        element_id: String,
    },
    TextAudioEdit {
        edit: TextAudioEdit,
    },
}

impl ProposalOperation {
    pub fn to_edit(&self) -> TextAudioEdit {
        match self {
            Self::AddTextClip { clip, treatment } => TextAudioEdit::AddTextClip {
                clip: clip.clone(),
                treatment: treatment.clone(),
            },
            Self::UpdateTextClip { clip } => TextAudioEdit::UpdateTextClip { clip: clip.clone() },
            Self::RemoveTextClip { clip_id } => TextAudioEdit::RemoveTextClip {
                clip_id: clip_id.clone(),
            },
            Self::AddMotionElement { element } => TextAudioEdit::AddMotionElement {
                element: element.clone(),
            },
            Self::UpdateMotionElement { element } => TextAudioEdit::UpdateMotionElement {
                element: element.clone(),
            },
            Self::RemoveMotionElement { element_id } => TextAudioEdit::RemoveMotionElement {
                element_id: element_id.clone(),
            },
            Self::TextAudioEdit { edit } => edit.clone(),
        }
    }

    #[cfg(test)]
    pub fn action(&self) -> &'static str {
        match self {
            Self::AddTextClip { .. } => "add_text_clip",
            Self::UpdateTextClip { .. } => "update_text_clip",
            Self::RemoveTextClip { .. } => "remove_text_clip",
            Self::AddMotionElement { .. } => "add_motion_element",
            Self::UpdateMotionElement { .. } => "update_motion_element",
            Self::RemoveMotionElement { .. } => "remove_motion_element",
            Self::TextAudioEdit { .. } => "text_audio_edit",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeProposal {
    pub proposal_id: String,
    pub label: String,
    pub engine: CompositionRenderEngine,
    pub intention: String,
    pub explanation: String,
    pub base_revision: u64,
    pub operations: Vec<ProposalOperation>,
    #[serde(default)]
    pub previews: Vec<ProposalPreview>,
}

/// Prévisualisation rendue pour une proposition : petit côté limité à 360 px, fenêtre de
/// huit secondes centrée sur le passage choisi, exécutée en série.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProposalPreview {
    pub run_id: String,
    pub status: ProposalPreviewStatus,
    pub start_us: i64,
    pub end_us: i64,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProposalPreviewStatus {
    #[default]
    Pending,
    Rendering,
    Completed,
    Failed,
    EngineUnavailable,
}

pub const PREVIEW_WINDOW_US: i64 = 8_000_000;

/// Fenêtre de prévisualisation : huit secondes centrées sur le passage,
/// bornées à la durée de la composition.
pub fn preview_window_for_passage(
    composition: &Composition,
    passage_start_us: i64,
    passage_end_us: i64,
) -> (i64, i64) {
    let duration = composition.duration_us().max(0);
    let window = if duration == 0 {
        PREVIEW_WINDOW_US
    } else {
        duration.min(PREVIEW_WINDOW_US)
    };
    let passage_center = passage_start_us.saturating_add(passage_end_us) / 2;
    let start = passage_center
        .saturating_sub(window / 2)
        .clamp(0, duration.saturating_sub(window).max(0));
    (start, start.saturating_add(window))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProposalSetStatus {
    #[default]
    Active,
    Applied {
        proposal_id: String,
    },
    Discarded,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProposalSet {
    pub schema_version: u32,
    pub set_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub created_at_ms: i64,
    pub proposals: Vec<CreativeProposal>,
    #[serde(default)]
    pub status: ProposalSetStatus,
}

impl ProposalSet {
    pub fn is_active(&self) -> bool {
        matches!(self.status, ProposalSetStatus::Active)
    }

    pub fn proposal(&self, proposal_id: &str) -> Option<&CreativeProposal> {
        self.proposals
            .iter()
            .find(|proposal| proposal.proposal_id == proposal_id)
    }
}

fn validate_proposal_ref(value: &str, name: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 160
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return Err(format!(
            "{name} doit contenir de 1 à 160 caractères ASCII (lettres, chiffres, . _ : -)."
        ));
    }
    Ok(())
}

/// Refuse l'application si la composition a changé depuis la proposition.
pub fn ensure_revision_current(
    composition: &Composition,
    proposal: &CreativeProposal,
) -> Result<(), String> {
    if proposal.base_revision != composition.revision {
        return Err(format!(
            "La proposition « {} » repose sur la révision {} alors que la composition est à {}. Demandez un nouvel ensemble de propositions.",
            proposal.proposal_id, proposal.base_revision, composition.revision
        ));
    }
    Ok(())
}

/// Valide l'ensemble contre la composition courante et rejoue chaque
/// proposition sur un clone pour garantir une application propre.
pub fn validate_proposal_set(composition: &Composition, set: &ProposalSet) -> Result<(), String> {
    if set.schema_version != PROPOSALS_SCHEMA_VERSION {
        return Err(format!(
            "Version de propositions inconnue : attendue {PROPOSALS_SCHEMA_VERSION}, trouvée {}.",
            set.schema_version
        ));
    }
    validate_proposal_ref(&set.set_id, "set_id")?;
    validate_proposal_ref(&set.project_id, "project_id")?;
    validate_proposal_ref(&set.composition_id, "composition_id")?;
    if set.project_id != composition.project_id || set.composition_id != composition.composition_id
    {
        return Err(
            "L’ensemble de propositions vise une autre composition que celle fournie.".into(),
        );
    }
    if !(MIN_PROPOSALS_PER_SET..=MAX_PROPOSALS_PER_SET).contains(&set.proposals.len()) {
        return Err(format!(
            "Une demande doit contenir de {MIN_PROPOSALS_PER_SET} à {MAX_PROPOSALS_PER_SET} partitions comparables."
        ));
    }
    let mut proposal_ids = HashSet::new();
    let mut labels = HashSet::new();
    let mut rendered_variants = HashSet::new();
    for proposal in &set.proposals {
        validate_proposal_ref(&proposal.proposal_id, "proposal_id")?;
        if !proposal_ids.insert(proposal.proposal_id.as_str()) {
            return Err("Chaque proposition doit conserver un identifiant unique.".into());
        }
        let label = proposal.label.trim();
        if label.is_empty() || proposal.label.len() > MAX_PROPOSAL_LABEL_CHARS {
            return Err(
                "Le libellé d’une proposition est obligatoire (120 caractères maximum).".into(),
            );
        }
        if !labels.insert(label) {
            return Err("Les libellés des propositions doivent être distincts.".into());
        }
        if proposal.intention.trim().is_empty()
            || proposal.intention.len() > MAX_PROPOSAL_INTENTION_CHARS
        {
            return Err(
                "L’intention d’une proposition est obligatoire (2 000 caractères maximum).".into(),
            );
        }
        if proposal.explanation.len() > MAX_PROPOSAL_EXPLANATION_CHARS {
            return Err("L’explication d’une proposition dépasse 4 000 caractères.".into());
        }
        if proposal.operations.is_empty() || proposal.operations.len() > MAX_PROPOSAL_OPERATIONS {
            return Err(format!(
                "Une proposition doit contenir de 1 à {MAX_PROPOSAL_OPERATIONS} opérations."
            ));
        }
        if !proposal.previews.is_empty() {
            return Err(
                "Les prévisualisations sont produites par Studio et ne peuvent pas être soumises dans une proposition.".into(),
            );
        }
        ensure_revision_current(composition, proposal)?;
        let mut candidate = composition.clone();
        apply_proposal_to(&mut candidate, proposal)?;
        let rendered_variant = proposal_render_signature(&candidate)?;
        if !rendered_variants.insert(rendered_variant) {
            return Err(
                "Les partitions doivent produire des résultats visuels ou sonores distincts, pas seulement des explications ou des étiquettes différentes.".into(),
            );
        }
    }
    Ok(())
}

fn proposal_render_signature(composition: &Composition) -> Result<Vec<u8>, String> {
    let text_audio = &composition.text_audio;
    serde_json::to_vec(&serde_json::json!({
        "render_engine": composition.render_engine,
        "tracks": &composition.tracks,
        "video_playback_rates": &composition.video_playback_rates,
        "source_audio_muted_clip_ids": &composition.source_audio_muted_clip_ids,
        "video_clips": &composition.video_clips,
        "image_clips": &composition.image_clips,
        "text_clips": &composition.text_clips,
        "audio_clips": &composition.audio_clips,
        "keyframes": &composition.keyframes,
        "text_audio": {
            "passages": &text_audio.passages,
            "treatments": &text_audio.treatments,
            "decorations": &text_audio.decorations,
            "animations": &text_audio.animations,
            "audio": &text_audio.audio,
            "motion_elements": &text_audio.motion_elements,
            "cost_profile": text_audio.creative.cost_profile,
        },
    }))
    .map_err(|error| format!("Impossible de comparer les résultats des propositions : {error}"))
}

/// Rejoue la proposition sur un clone de la composition sans la muter.
#[cfg(test)]
pub fn dry_run_proposal(
    composition: &Composition,
    proposal: &CreativeProposal,
) -> Result<(), String> {
    let mut candidate = composition.clone();
    apply_proposal_to(&mut candidate, proposal)?;
    Ok(())
}

/// Applique les opérations d’une proposition sur la composition fournie
/// (déjà clonée par l’appelant), bascule le moteur de rendu, puis valide
/// le résultat complet. En cas d’échec la composition reste intacte.
pub fn apply_proposal_to(
    composition: &mut Composition,
    proposal: &CreativeProposal,
) -> Result<(), String> {
    let mut candidate = composition.clone();
    let edits = proposal
        .operations
        .iter()
        .map(|operation| operation.to_edit())
        .collect::<Vec<_>>();
    candidate.apply_text_audio_edits(&edits)?;
    for element in &candidate.text_audio.motion_elements {
        if !engine_supports_element(proposal.engine, element.kind()) {
            return Err(format!(
                "L’élément « {} » n’est pas pris en charge par le moteur {}.",
                element.element_id,
                proposal.engine.label()
            ));
        }
    }
    candidate.render_engine = proposal.engine;
    candidate.validate()?;
    *composition = candidate;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::TextAlignment;

    fn sample_text_clip(clip_id: &str) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 20.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        }
    }

    fn sample_proposal(proposal_id: &str, label: &str, base_revision: u64) -> CreativeProposal {
        let mut clip = sample_text_clip(&format!("title-{proposal_id}"));
        clip.text = match proposal_id {
            "prop-a" => "Rythme".into(),
            "prop-b" => "Lecture".into(),
            _ => "Chapitre".into(),
        };
        CreativeProposal {
            proposal_id: proposal_id.into(),
            label: label.into(),
            engine: CompositionRenderEngine::PixiWebcodecs,
            intention: "Titres rythmés pour capter l’attention dès l’ouverture.".into(),
            explanation: "Ajoute un titre synchronisé au premier passage.".into(),
            base_revision,
            operations: vec![ProposalOperation::AddTextClip {
                clip,
                treatment: None,
            }],
            previews: Vec::new(),
        }
    }

    fn sample_set(composition: &Composition) -> ProposalSet {
        ProposalSet {
            schema_version: PROPOSALS_SCHEMA_VERSION,
            set_id: "set-1".into(),
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            created_at_ms: 1_700_000_000_000,
            proposals: vec![
                sample_proposal("prop-a", "A — Rythme dynamique", composition.revision),
                sample_proposal("prop-b", "B — Lecture épurée", composition.revision),
                sample_proposal("prop-c", "C — Chapitre cinématique", composition.revision),
            ],
            status: ProposalSetStatus::Active,
        }
    }

    #[test]
    fn proposal_set_round_trips_through_serde() {
        let composition = Composition::blank("project", "Aller-retour");
        let set = sample_set(&composition);
        let raw = serde_json::to_string(&set).unwrap();
        let parsed = serde_json::from_str::<ProposalSet>(&raw).unwrap();
        assert_eq!(parsed, set);
        assert!(parsed.is_active());
        assert_eq!(
            parsed.proposal("prop-b").unwrap().label,
            "B — Lecture épurée"
        );
        assert_eq!(parsed.proposals[0].operations[0].action(), "add_text_clip");
    }

    #[test]
    fn validate_proposal_set_accepts_comparable_partitions() {
        let composition = Composition::blank("project", "Partitions comparables");
        let set = sample_set(&composition);
        validate_proposal_set(&composition, &set).unwrap();
        ensure_revision_current(&composition, &set.proposals[0]).unwrap();
    }

    #[test]
    fn validate_proposal_set_refuses_wrong_target_or_duplicates() {
        let composition = Composition::blank("project", "Cible");
        let mut set = sample_set(&composition);
        set.composition_id = "autre-composition".into();
        assert!(validate_proposal_set(&composition, &set).is_err());

        let mut set = sample_set(&composition);
        set.proposals[1].proposal_id = "prop-a".into();
        assert!(validate_proposal_set(&composition, &set).is_err());

        let mut set = sample_set(&composition);
        set.proposals.clear();
        assert!(validate_proposal_set(&composition, &set).is_err());

        let mut set = sample_set(&composition);
        set.proposals[2].label = set.proposals[0].label.clone();
        assert!(validate_proposal_set(&composition, &set).is_err());
    }

    #[test]
    fn validate_proposal_set_refuses_duplicate_rendered_results() {
        let composition = Composition::blank("project", "Résultats distincts");
        let mut set = sample_set(&composition);
        set.proposals[1].operations = set.proposals[0].operations.clone();
        set.proposals[2].operations = set.proposals[0].operations.clone();
        let error = validate_proposal_set(&composition, &set).unwrap_err();
        assert!(error.contains("résultats visuels ou sonores distincts"));
    }

    #[test]
    fn validate_proposal_set_refuses_agent_supplied_previews() {
        let composition = Composition::blank("project", "Prévisualisation vérifiée");
        let mut set = sample_set(&composition);
        set.proposals[0].previews.push(ProposalPreview {
            run_id: "claimed-preview".into(),
            status: ProposalPreviewStatus::Completed,
            start_us: 0,
            end_us: 8_000_000,
            error: None,
        });

        let error = validate_proposal_set(&composition, &set).unwrap_err();
        assert!(error.contains("produites par Studio"));
    }

    #[test]
    fn ensure_revision_current_refuses_stale_base() {
        let composition = Composition::blank("project", "Révision");
        let set = sample_set(&composition);
        let proposal = set.proposal("prop-a").unwrap().clone();
        ensure_revision_current(&composition, &proposal).unwrap();

        let mut advanced = composition.clone();
        advanced.revision = 7;
        assert!(ensure_revision_current(&advanced, &proposal).is_err());

        let mut set = sample_set(&composition);
        set.proposals[1].base_revision = 7;
        assert!(validate_proposal_set(&composition, &set).is_err());
    }

    #[test]
    fn dry_run_leaves_composition_unchanged_on_failure() {
        let composition = Composition::blank("project", "Rejeu");
        let mut proposal = sample_proposal("prop-a", "A — Opération invalide", 0);
        proposal.operations = vec![ProposalOperation::AddTextClip {
            clip: TextClip {
                track_id: "piste-absente".into(),
                ..sample_text_clip("title-a")
            },
            treatment: None,
        }];
        assert!(dry_run_proposal(&composition, &proposal).is_err());
        assert!(composition.text_clips.is_empty());
        let mut set = sample_set(&composition);
        set.proposals[0] = proposal;
        assert!(validate_proposal_set(&composition, &set).is_err());
        assert!(composition.text_clips.is_empty());
    }

    #[test]
    fn preview_window_centers_passage_and_clamps_to_duration() {
        let composition = Composition::blank("project", "Fenêtre");
        // Composition sans clip : la durée de secours couvre la fenêtre entière.
        let (start, end) = preview_window_for_passage(&composition, 4_000_000, 5_000_000);
        assert_eq!((start, end), (0, PREVIEW_WINDOW_US));

        let mut short = Composition::blank("project", "Court");
        short.text_clips.push(TextClip {
            clip_id: "short-duration".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 3_000_000,
            text: "Court".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 20.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        let (start, end) = preview_window_for_passage(&short, 1_000_000, 2_000_000);
        assert_eq!((start, end), (0, 3_000_000));

        let mut long = Composition::blank("project", "Long");
        long.text_clips = vec![TextClip {
            clip_id: "duration-holder".into(),
            track_id: "track-1".into(),
            start_us: 52_000_000,
            duration_us: 8_000_000,
            text: "Fin".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 20.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        }];
        let (start, end) = preview_window_for_passage(&long, 30_000_000, 31_000_000);
        assert_eq!((start, end), (26_500_000, 34_500_000));

        let (start, end) = preview_window_for_passage(&long, 58_000_000, 59_500_000);
        assert_eq!((start, end), (52_000_000, 60_000_000));
    }

    #[test]
    fn apply_proposal_to_switches_engine_and_stays_atomic() {
        let mut composition = Composition::blank("project", "Application");
        let mut proposal = sample_proposal("prop-a", "A — Cinématique", 0);
        proposal.engine = CompositionRenderEngine::Hyperframes;
        proposal.operations = vec![
            ProposalOperation::AddTextClip {
                clip: sample_text_clip("title-ok"),
                treatment: None,
            },
            ProposalOperation::UpdateTextClip {
                clip: sample_text_clip("absent"),
            },
        ];
        assert!(apply_proposal_to(&mut composition, &proposal).is_err());
        assert!(composition.text_clips.is_empty());
        assert_eq!(
            composition.render_engine,
            CompositionRenderEngine::PixiWebcodecs
        );

        proposal.operations.remove(1);
        apply_proposal_to(&mut composition, &proposal).unwrap();
        assert_eq!(
            composition.render_engine,
            CompositionRenderEngine::Hyperframes
        );
        assert!(
            composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "title-ok")
        );
        assert!(composition.validate().is_ok());
    }
}
