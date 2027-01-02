//! Pure, revision-checked curation edits for `Visuels du script`.
//!
//! This module is the single source of truth for the mutations the UI, the CLI
//! and the live control share: placement review state, candidate replacement,
//! placement creation, passage timing, bounds, deletion and sync. Every batch
//! is applied on a clone and validated before a single save, so a failing
//! operation rolls the whole batch back.

use serde::{Deserialize, Serialize};

use std::collections::HashSet;

use super::passage_sync::{
    materialize_derived_visual_passages, visual_edits_target_derived_passage,
};
use super::{
    Composition, ScriptVisualDocument, ScriptVisualPassage, ScriptVisualPlacement,
    ScriptVisualPlacementReviewState, ScriptVisualRecommendationRole, StudioStore,
    VisualBeatRole, VisualCandidateKind, VisualTargetMedium, VisualTimingBasis, char_slice,
    script_sha256, script_visuals::refresh_voice_reference_in_document,
    sync_script_visual_document_with_composition, voice_image::VoiceImageContract,
};

const MAX_EDIT_BATCH: usize = 64;
const MAX_TIMELINE_US: i64 = 21_600_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageBeatSplitInput {
    pub passage_id: String,
    pub start_char: usize,
    pub end_char: usize,
    pub start_us: i64,
    pub end_us: i64,
    #[serde(default)]
    pub meaning: String,
    #[serde(default)]
    pub intent: String,
    #[serde(default)]
    pub act_id: String,
    #[serde(default)]
    pub act_label: String,
    #[serde(default)]
    pub visual_role: VisualBeatRole,
    #[serde(default)]
    pub target_medium: VisualTargetMedium,
    #[serde(default)]
    pub recommended_skill: String,
    #[serde(default)]
    pub visual_brief: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum ScriptVisualEdit {
    /// "Valider ce plan", "Réserver", "Remettre dans les plans actifs".
    SetPlacementReviewState {
        placement_id: String,
        review_state: ScriptVisualPlacementReviewState,
    },
    /// Replace the candidate of a placement; the previous candidate becomes an
    /// alternative and the timing is flagged for review.
    ReplacePlacementCandidate {
        placement_id: String,
        candidate_id: String,
    },
    /// Create a placement from one timed passage. Defaults to the passage bounds.
    CreatePlacementFromPassage {
        candidate_id: String,
        passage_id: String,
        #[serde(default)]
        start_us: Option<i64>,
        #[serde(default)]
        end_us: Option<i64>,
    },
    /// Create a free placement on `Visuels · Recherche` without requiring a passage.
    CreateFreePlacement {
        candidate_id: String,
        start_us: i64,
        #[serde(default)]
        end_us: Option<i64>,
    },
    /// "Appliquer le temps" on one passage, propagating exact bounds to placements.
    SetPassageTiming {
        passage_id: String,
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        confirm_timing: bool,
    },
    /// "Confirmer cette plage après vérification".
    ConfirmPassageTiming { passage_id: String },
    /// Move/trim one placement and set its source-in point.
    SetPlacementBounds {
        placement_id: String,
        start_us: i64,
        end_us: i64,
        #[serde(default)]
        source_in_us: i64,
    },
    /// Remove a placement that has not been transferred.
    DeletePlacement { placement_id: String },
    /// "🔄 Réaligner les passages" from a composition script.
    SyncPassagesWithComposition { composition_id: String },
    /// "Actualiser le repère voix" from the composition's voiceover clip.
    RefreshVoiceReference {
        composition_id: String,
        #[serde(default)]
        voice_clip_id: Option<String>,
    },
    /// Set the visual role, target medium, act grouping, skill and visual brief on one beat.
    SetPassageVisualSpec {
        passage_id: String,
        #[serde(default)]
        act_id: Option<String>,
        #[serde(default)]
        act_label: Option<String>,
        #[serde(default)]
        visual_role: Option<VisualBeatRole>,
        #[serde(default)]
        target_medium: Option<VisualTargetMedium>,
        #[serde(default)]
        recommended_skill: Option<String>,
        #[serde(default)]
        visual_brief: Option<String>,
        /// What the screen shows during this sentence; replaces the whole contract.
        #[serde(default)]
        contract: Option<VoiceImageContract>,
    },
    /// Split one long narrative passage into shorter visual beats (e.g. 3-6 s each).
    SplitPassageIntoBeats {
        passage_id: String,
        splits: Vec<PassageBeatSplitInput>,
    },
}

/// Applies one edit to a document in place. Returns an error without mutating
/// anything when the edit is invalid.
pub fn apply_script_visual_edit(
    document: &mut ScriptVisualDocument,
    edit: &ScriptVisualEdit,
    composition: Option<&Composition>,
) -> Result<(), String> {
    match edit {
        ScriptVisualEdit::SetPlacementReviewState {
            placement_id,
            review_state,
        } => {
            let placement = placement_mut(document, placement_id)?;
            placement.review_state = *review_state;
        }
        ScriptVisualEdit::ReplacePlacementCandidate {
            placement_id,
            candidate_id,
        } => replace_placement_candidate(document, placement_id, candidate_id)?,
        ScriptVisualEdit::CreatePlacementFromPassage {
            candidate_id,
            passage_id,
            start_us,
            end_us,
        } => create_placement_from_passage(document, candidate_id, passage_id, *start_us, *end_us)?,
        ScriptVisualEdit::CreateFreePlacement {
            candidate_id,
            start_us,
            end_us,
        } => create_free_placement(document, candidate_id, *start_us, *end_us)?,
        ScriptVisualEdit::SetPassageTiming {
            passage_id,
            start_us,
            end_us,
            confirm_timing,
        } => set_passage_timing(document, passage_id, *start_us, *end_us, *confirm_timing)?,
        ScriptVisualEdit::ConfirmPassageTiming { passage_id } => {
            let passage = document
                .passages
                .iter_mut()
                .find(|passage| passage.passage_id == *passage_id)
                .ok_or("Le passage indiqué n’existe pas.")?;
            passage.timing_needs_review = false;
        }
        ScriptVisualEdit::SetPlacementBounds {
            placement_id,
            start_us,
            end_us,
            source_in_us,
        } => set_placement_bounds(document, placement_id, *start_us, *end_us, *source_in_us)?,
        ScriptVisualEdit::DeletePlacement { placement_id } => {
            let index = document
                .placements
                .iter()
                .position(|placement| placement.placement_id == *placement_id)
                .ok_or("Le placement indiqué n’existe pas.")?;
            document.placements.remove(index);
        }
        ScriptVisualEdit::SyncPassagesWithComposition { composition_id } => {
            let composition = composition
                .filter(|composition| composition.composition_id == *composition_id)
                .ok_or("Le montage demandé n’est pas disponible pour cette édition.")?;
            sync_script_visual_document_with_composition(document, composition);
        }
        ScriptVisualEdit::RefreshVoiceReference {
            composition_id,
            voice_clip_id,
        } => {
            let composition = composition
                .filter(|composition| composition.composition_id == *composition_id)
                .ok_or("Le montage demandé n’est pas disponible pour cette édition.")?;
            refresh_voice_reference_in_document(document, composition, voice_clip_id.as_deref())?;
        }
        ScriptVisualEdit::SetPassageVisualSpec {
            passage_id,
            act_id,
            act_label,
            visual_role,
            target_medium,
            recommended_skill,
            visual_brief,
            contract,
        } => set_passage_visual_spec(
            document,
            passage_id,
            act_id.as_deref(),
            act_label.as_deref(),
            *visual_role,
            *target_medium,
            recommended_skill.as_deref(),
            visual_brief.as_deref(),
            contract.as_ref(),
        )?,
        ScriptVisualEdit::SplitPassageIntoBeats { passage_id, splits } => {
            split_passage_into_beats(document, passage_id, splits)?
        }
    }
    Ok(())
}

/// Applies a bounded batch atomically to the document bound to `composition_id`
/// (or the project's default document when `None`).
pub fn apply_script_visual_edits_for_composition(
    store: &mut StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
    expected_revision: u64,
    edits: &[ScriptVisualEdit],
) -> Result<ScriptVisualDocument, String> {
    if edits.is_empty() || edits.len() > MAX_EDIT_BATCH {
        return Err(format!(
            "Le lot d’édition doit contenir de 1 à {MAX_EDIT_BATCH} opérations."
        ));
    }
    let document = store
        .load_script_visual_document_for_composition(project_id, composition_id)?
        .ok_or("Aucun document Visuels du script n’existe pour cette chronologie.")?;
    if document.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            document.revision
        ));
    }
    let targets_derived = visual_edits_target_derived_passage(edits);
    let needs_composition = targets_derived
        || edits.iter().any(|edit| {
            matches!(
                edit,
                ScriptVisualEdit::SyncPassagesWithComposition { .. }
                    | ScriptVisualEdit::RefreshVoiceReference { .. }
            )
        });
    let compositions = if needs_composition {
        store.list_compositions(project_id)?
    } else {
        Vec::new()
    };

    // Refuse a deletion when an active transfer receipt still references the
    // placement, before mutating anything.
    let receipts = store.list_script_visual_transfer_receipts(project_id, &document.document_id)?;
    for edit in edits {
        if let ScriptVisualEdit::DeletePlacement { placement_id } = edit
            && receipts
                .iter()
                .any(|receipt| receipt.placement_id == *placement_id)
        {
            return Err(format!(
                "Le placement {placement_id} a déjà un reçu de transfert actif; annule le transfert avant de le supprimer."
            ));
        }
    }

    let mut candidate = document.clone();
    if targets_derived {
        let bound_id = composition_id.or(document.composition_id.as_deref());
        if let Some(bound) = bound_id.and_then(|id| {
            compositions
                .iter()
                .find(|composition| composition.composition_id == id)
        }) {
            materialize_derived_visual_passages(&mut candidate, bound);
        }
    }
    for edit in edits {
        let composition = match edit {
            ScriptVisualEdit::SyncPassagesWithComposition { composition_id }
            | ScriptVisualEdit::RefreshVoiceReference { composition_id, .. } => compositions
                .iter()
                .find(|composition| composition.composition_id == *composition_id),
            _ => None,
        };
        apply_script_visual_edit(&mut candidate, edit, composition)?;
    }
    candidate.validate()?;
    store.save_script_visual_document(&candidate)
}

fn placement_mut<'a>(
    document: &'a mut ScriptVisualDocument,
    placement_id: &str,
) -> Result<&'a mut ScriptVisualPlacement, String> {
    document
        .placements
        .iter_mut()
        .find(|placement| placement.placement_id == placement_id)
        .ok_or_else(|| "Le placement indiqué n’existe pas.".to_owned())
}

fn replace_placement_candidate(
    document: &mut ScriptVisualDocument,
    placement_id: &str,
    candidate_id: &str,
) -> Result<(), String> {
    let replacement = document
        .candidate(candidate_id)
        .cloned()
        .ok_or("Le candidat de remplacement n’existe pas.")?;
    let placement = document
        .placements
        .iter_mut()
        .find(|placement| placement.placement_id == placement_id)
        .ok_or("Le placement indiqué n’existe pas.")?;
    let old_id = placement.candidate_id.clone();
    if old_id == candidate_id {
        return Ok(());
    }
    let original_end_us = placement.end_us;
    if let Some(old) = document
        .candidates
        .iter_mut()
        .find(|candidate| candidate.candidate_id == old_id)
    {
        old.recommendation_role = ScriptVisualRecommendationRole::Alternative;
    }
    placement.candidate_id = candidate_id.to_owned();
    placement.source_in_us = 0;
    if !replacement.passage_ids.is_empty() {
        placement.passage_ids = replacement.passage_ids.clone();
    }
    if replacement.kind == VisualCandidateKind::Video {
        let available = replacement
            .media_duration_us
            .saturating_sub(placement.source_in_us)
            .max(1);
        placement.end_us = placement
            .end_us
            .min(placement.start_us.saturating_add(available));
    }
    let _shortened = placement.end_us < original_end_us;
    placement.review_state = ScriptVisualPlacementReviewState::Proposed;
    placement.timing_needs_review = true;
    Ok(())
}

fn create_placement_from_passage(
    document: &mut ScriptVisualDocument,
    candidate_id: &str,
    passage_id: &str,
    start_us: Option<i64>,
    end_us: Option<i64>,
) -> Result<(), String> {
    if document
        .placements
        .iter()
        .any(|placement| placement.candidate_id == candidate_id)
    {
        return Err("Ce candidat est déjà placé; modifie le placement existant.".into());
    }
    let candidate = document
        .candidate(candidate_id)
        .cloned()
        .ok_or("Le candidat indiqué n’existe pas.")?;
    let passage = document
        .passage(passage_id)
        .cloned()
        .ok_or("Le passage indiqué n’existe pas.")?;
    let start_us = start_us
        .or(passage.start_us)
        .ok_or("Le passage n’a pas de borne de début; fournis start_us.")?;
    let end_us = end_us
        .or(passage.end_us)
        .ok_or("Le passage n’a pas de borne de fin; fournis end_us.")?;
    validate_bounds(start_us, end_us)?;
    let mut placement = ScriptVisualPlacement {
        placement_id: uuid::Uuid::new_v4().to_string(),
        candidate_id: candidate_id.to_owned(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: vec![passage_id.to_owned()],
        start_us,
        end_us,
        timing_basis: VisualTimingBasis::Estimated,
        source_in_us: 0,
        timing_needs_review: true,
    };
    if candidate.kind == VisualCandidateKind::Video && candidate.media_duration_us > 0 {
        placement.end_us = placement.end_us.min(
            placement
                .start_us
                .saturating_add(candidate.media_duration_us),
        );
    }
    if placement.end_us <= placement.start_us {
        return Err("Les bornes du placement sont vides après application du média.".into());
    }
    document.placements.push(placement);
    Ok(())
}

fn create_free_placement(
    document: &mut ScriptVisualDocument,
    candidate_id: &str,
    start_us: i64,
    end_us: Option<i64>,
) -> Result<(), String> {
    if document
        .placements
        .iter()
        .any(|placement| placement.candidate_id == candidate_id)
    {
        return Err("Ce candidat est déjà placé; modifie le placement existant.".into());
    }
    let candidate = document
        .candidate(candidate_id)
        .cloned()
        .ok_or("Le candidat indiqué n’existe pas.")?;
    let default_duration = candidate
        .display_duration_us
        .filter(|d| *d > 0)
        .or_else(|| (candidate.media_duration_us > 0).then_some(candidate.media_duration_us))
        .unwrap_or(4_000_000);
    let start_us = start_us.max(0);
    let mut end_us = end_us.unwrap_or_else(|| start_us.saturating_add(default_duration));
    if candidate.kind == VisualCandidateKind::Video && candidate.media_duration_us > 0 {
        end_us = end_us.min(start_us.saturating_add(candidate.media_duration_us));
    }
    validate_bounds(start_us, end_us)?;
    document.placements.push(ScriptVisualPlacement {
        placement_id: uuid::Uuid::new_v4().to_string(),
        candidate_id: candidate_id.to_owned(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: Vec::new(),
        start_us,
        end_us,
        timing_basis: VisualTimingBasis::Manual,
        source_in_us: 0,
        timing_needs_review: false,
    });
    Ok(())
}

fn set_passage_timing(
    document: &mut ScriptVisualDocument,
    passage_id: &str,
    start_us: i64,
    end_us: i64,
    confirm_timing: bool,
) -> Result<(), String> {
    validate_bounds(start_us, end_us)?;
    let passage = document
        .passages
        .iter_mut()
        .find(|passage| passage.passage_id == passage_id)
        .ok_or("Le passage indiqué n’existe pas.")?;
    let previous = (passage.start_us, passage.end_us);
    passage.start_us = Some(start_us);
    passage.end_us = Some(end_us);
    passage.timing_basis = Some(VisualTimingBasis::Manual);
    passage.timing_needs_review = !confirm_timing;
    let candidates = &document.candidates;
    for placement in &mut document.placements {
        if !placement.passage_ids.iter().any(|id| id == passage_id) {
            continue;
        }
        if (Some(placement.start_us), Some(placement.end_us)) == previous {
            placement.start_us = start_us;
            let video_limit = candidates
                .iter()
                .find(|c| c.candidate_id == placement.candidate_id)
                .filter(|c| c.kind == VisualCandidateKind::Video && c.media_duration_us > 0)
                .map(|c| {
                    c.media_duration_us
                        .saturating_sub(placement.source_in_us)
                        .max(1)
                });
            placement.end_us = match video_limit {
                Some(limit) => end_us.min(start_us.saturating_add(limit)),
                None => end_us,
            };
            placement.timing_needs_review = !confirm_timing || placement.end_us < end_us;
        }
    }
    Ok(())
}

fn set_placement_bounds(
    document: &mut ScriptVisualDocument,
    placement_id: &str,
    start_us: i64,
    end_us: i64,
    source_in_us: i64,
) -> Result<(), String> {
    validate_bounds(start_us, end_us)?;
    if source_in_us < 0 {
        return Err("source_in_us doit être positif ou nul.".into());
    }
    let candidate_kind = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .map(|placement| placement.candidate_id.clone())
        .and_then(|candidate_id| document.candidate(&candidate_id).cloned())
        .ok_or("Le placement indiqué n’existe pas.")?;
    if candidate_kind.kind == VisualCandidateKind::Video && candidate_kind.media_duration_us > 0 {
        let available = candidate_kind
            .media_duration_us
            .saturating_sub(source_in_us);
        if end_us - start_us > available {
            return Err("Le placement dépasse la durée disponible de la vidéo.".into());
        }
    }
    let placement = placement_mut(document, placement_id)?;
    placement.start_us = start_us;
    placement.end_us = end_us;
    placement.source_in_us = source_in_us;
    placement.timing_needs_review = true;
    Ok(())
}

fn validate_bounds(start_us: i64, end_us: i64) -> Result<(), String> {
    if start_us < 0 || end_us <= start_us || end_us > MAX_TIMELINE_US {
        return Err("Les bornes doivent vérifier 0 <= start_us < end_us <= 21 600 s.".into());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn set_passage_visual_spec(
    document: &mut ScriptVisualDocument,
    passage_id: &str,
    act_id: Option<&str>,
    act_label: Option<&str>,
    visual_role: Option<VisualBeatRole>,
    target_medium: Option<VisualTargetMedium>,
    recommended_skill: Option<&str>,
    visual_brief: Option<&str>,
    contract: Option<&VoiceImageContract>,
) -> Result<(), String> {
    let passage = document
        .passages
        .iter_mut()
        .find(|passage| passage.passage_id == passage_id)
        .ok_or("Le passage indiqué n’existe pas.")?;
    if let Some(value) = act_id {
        if value.chars().count() > 120 {
            return Err("act_id dépasse la limite de 120 caractères.".into());
        }
        passage.act_id = value.trim().to_owned();
    }
    if let Some(value) = act_label {
        if value.chars().count() > 240 {
            return Err("act_label dépasse la limite de 240 caractères.".into());
        }
        passage.act_label = value.trim().to_owned();
    }
    if let Some(value) = visual_role {
        passage.visual_role = value;
    }
    if let Some(value) = target_medium {
        passage.target_medium = value;
    }
    if let Some(value) = recommended_skill {
        if value.chars().count() > 240 {
            return Err("recommended_skill dépasse la limite de 240 caractères.".into());
        }
        passage.recommended_skill = value.trim().to_owned();
    }
    if let Some(value) = visual_brief {
        if value.chars().count() > 4_000 {
            return Err("visual_brief dépasse la limite de 4 000 caractères.".into());
        }
        passage.visual_brief = value.trim().to_owned();
    }
    if let Some(value) = contract {
        value.validate_bounds()?;
        passage.contract = value.clone();
    }
    Ok(())
}

fn split_passage_into_beats(
    document: &mut ScriptVisualDocument,
    passage_id: &str,
    splits: &[PassageBeatSplitInput],
) -> Result<(), String> {
    if splits.len() < 2 || splits.len() > 64 {
        return Err("Le découpage en beats doit contenir entre 2 et 64 segments.".into());
    }
    let passage_idx = document
        .passages
        .iter()
        .position(|passage| passage.passage_id == passage_id)
        .ok_or("Le passage à découper n’existe pas.")?;
    if document
        .placements
        .iter()
        .any(|placement| placement.passage_ids.iter().any(|id| id == passage_id))
    {
        return Err("Supprime ou détache les placements liés avant de découper ce passage en beats.".into());
    }
    let parent = document.passages[passage_idx].clone();
    let script = document.script_text().to_owned();
    let sha = script_sha256(&script);
    if !parent.script_sha256.is_empty() && parent.script_sha256 != sha {
        return Err("Le passage source ne correspond plus au script courant; réaligne-le avant découpage.".into());
    }
    let existing_ids = document
        .passages
        .iter()
        .map(|passage| passage.passage_id.as_str())
        .collect::<HashSet<_>>();
    let mut new_ids = HashSet::with_capacity(splits.len());
    let mut previous_end_char = parent.start_char;
    let mut previous_end_us = parent.start_us;
    let mut built = Vec::with_capacity(splits.len());
    for (index, split) in splits.iter().enumerate() {
        if uuid::Uuid::parse_str(&split.passage_id).is_err()
            || existing_ids.contains(split.passage_id.as_str())
            || !new_ids.insert(split.passage_id.as_str())
        {
            return Err("Chaque beat découpé doit porter un nouvel UUID unique.".into());
        }
        if split.start_char < previous_end_char
            || split.start_char >= split.end_char
            || split.end_char > parent.end_char
        {
            return Err("Les bornes Unicode des beats doivent être strictement croissantes dans le passage.".into());
        }
        validate_bounds(split.start_us, split.end_us)?;
        if index == 0 {
            if let Some(parent_start) = parent.start_us
                && split.start_us != parent_start
            {
                return Err("Le premier beat doit démarrer au start_us du passage d’origine.".into());
            }
        } else if let Some(prev_end) = previous_end_us
            && split.start_us != prev_end
        {
            return Err("Les beats découpés doivent être contigus temporellement (start_us == end_us précédent).".into());
        }
        let text = char_slice(&script, split.start_char, split.end_char)
            .ok_or("Impossible d’extraire le texte Unicode d’un beat découpé.")?;
        if text.trim().is_empty() {
            return Err("Un beat découpé ne peut pas être vide.".into());
        }
        let word_cues = parent
            .word_cues
            .iter()
            .filter(|cue| cue.start_char >= split.start_char && cue.end_char <= split.end_char)
            .cloned()
            .map(|mut cue| {
                if let (Some(cs), Some(ce)) = (cue.start_us, cue.end_us)
                    && (cs < split.start_us || ce > split.end_us)
                {
                    cue.start_us = None;
                    cue.end_us = None;
                }
                cue
            })
            .collect::<Vec<_>>();
        built.push(ScriptVisualPassage {
            passage_id: split.passage_id.clone(),
            start_char: split.start_char,
            end_char: split.end_char,
            text,
            meaning: if split.meaning.trim().is_empty() {
                parent.meaning.clone()
            } else {
                split.meaning.clone()
            },
            intent: if split.intent.trim().is_empty() {
                parent.intent.clone()
            } else {
                split.intent.clone()
            },
            act_id: if split.act_id.trim().is_empty() {
                parent.act_id.clone()
            } else {
                split.act_id.trim().to_owned()
            },
            act_label: if split.act_label.trim().is_empty() {
                parent.act_label.clone()
            } else {
                split.act_label.trim().to_owned()
            },
            visual_role: if split.visual_role == VisualBeatRole::Unspecified {
                parent.visual_role
            } else {
                split.visual_role
            },
            target_medium: if split.target_medium == VisualTargetMedium::Unspecified {
                parent.target_medium
            } else {
                split.target_medium
            },
            recommended_skill: if split.recommended_skill.trim().is_empty() {
                parent.recommended_skill.clone()
            } else {
                split.recommended_skill.trim().to_owned()
            },
            visual_brief: split.visual_brief.trim().to_owned(),
            script_sha256: sha.clone(),
            word_cues,
            start_us: Some(split.start_us),
            end_us: Some(split.end_us),
            timing_basis: parent.timing_basis.or(Some(VisualTimingBasis::Estimated)),
            decision: parent.decision,
            needs_review: parent.needs_review,
            timing_needs_review: parent.timing_needs_review,
            linked_text_passage_id: None,
            contract: Default::default(),
        });
        previous_end_char = split.end_char;
        previous_end_us = Some(split.end_us);
    }
    if let Some(parent_end) = parent.end_us
        && previous_end_us != Some(parent_end)
    {
        return Err("Le dernier beat doit se terminer au end_us du passage d’origine.".into());
    }
    for candidate in &mut document.candidates {
        if let Some(pos) = candidate
            .passage_ids
            .iter()
            .position(|id| id == passage_id)
        {
            candidate.passage_ids.remove(pos);
            for (offset, beat) in built.iter().enumerate() {
                candidate
                    .passage_ids
                    .insert(pos + offset, beat.passage_id.clone());
            }
        }
    }
    document.passages.splice(passage_idx..=passage_idx, built);
    Ok(())
}

/// Copies the research track (`candidates`, referenced `passages`, and active
/// `placements`) from `source` into `target` so a research track can be copied
/// from one chronology to another and vice versa.
#[cfg(test)]
pub fn copy_visual_research_to_document(
    source: &ScriptVisualDocument,
    target: &mut ScriptVisualDocument,
) -> Result<(usize, usize), String> {
    use std::collections::HashMap;

    if target.script_text().trim().is_empty() && target.passages.is_empty() {
        target.draft_text = source.draft_text.clone();
        target.source = source.source.clone();
        target.voice_reference = source.voice_reference.clone();
    }

    let target_script = target.script_text().to_owned();
    let target_sha = script_sha256(&target_script);
    let mut passage_remap: HashMap<String, String> = HashMap::new();
    for src_passage in &source.passages {
        if let Some(existing) = target.passages.iter().find(|p| {
            p.passage_id == src_passage.passage_id
                || (p.start_char == src_passage.start_char
                    && p.end_char == src_passage.end_char
                    && p.text == src_passage.text)
        }) {
            passage_remap.insert(src_passage.passage_id.clone(), existing.passage_id.clone());
        } else {
            let new_id = if target.passage(&src_passage.passage_id).is_some() {
                uuid::Uuid::new_v4().to_string()
            } else {
                src_passage.passage_id.clone()
            };
            let mut cloned = src_passage.clone();
            cloned.passage_id = new_id.clone();
            if cloned.script_sha256 != target_sha {
                let matches_target = cloned.end_char <= target_script.chars().count()
                    && char_slice(&target_script, cloned.start_char, cloned.end_char).as_deref()
                        == Some(cloned.text.as_str());
                if matches_target {
                    cloned.script_sha256 = target_sha.clone();
                } else {
                    cloned.needs_review = true;
                }
            }
            passage_remap.insert(src_passage.passage_id.clone(), new_id);
            target.passages.push(cloned);
        }
    }

    let mut candidate_remap: HashMap<String, String> = HashMap::new();
    let mut added_candidates = 0usize;
    for src_candidate in &source.candidates {
        if let Some(existing) = target.candidates.iter().find(|c| {
            c.candidate_id == src_candidate.candidate_id
                || (!src_candidate.media_sha256.is_empty()
                    && c.media_sha256.eq_ignore_ascii_case(&src_candidate.media_sha256)
                    && c.title == src_candidate.title)
        }) {
            candidate_remap.insert(
                src_candidate.candidate_id.clone(),
                existing.candidate_id.clone(),
            );
        } else {
            let new_id = if target.candidate(&src_candidate.candidate_id).is_some() {
                uuid::Uuid::new_v4().to_string()
            } else {
                src_candidate.candidate_id.clone()
            };
            let mut cloned = src_candidate.clone();
            cloned.candidate_id = new_id.clone();
            cloned.passage_ids = cloned
                .passage_ids
                .iter()
                .filter_map(|pid| passage_remap.get(pid).cloned())
                .collect();
            cloned.linked_clip_id = None;
            candidate_remap.insert(src_candidate.candidate_id.clone(), new_id);
            target.candidates.push(cloned);
            added_candidates += 1;
        }
    }

    let mut added_placements = 0usize;
    for src_placement in &source.placements {
        if src_placement.review_state == ScriptVisualPlacementReviewState::Reserved {
            continue;
        }
        let Some(target_candidate_id) = candidate_remap.get(&src_placement.candidate_id).cloned()
        else {
            continue;
        };
        if target.placements.iter().any(|existing| {
            existing.candidate_id == target_candidate_id
                && existing.start_us == src_placement.start_us
                && existing.end_us == src_placement.end_us
        }) {
            continue;
        }
        let mut cloned = src_placement.clone();
        cloned.placement_id = uuid::Uuid::new_v4().to_string();
        cloned.candidate_id = target_candidate_id;
        cloned.passage_ids = cloned
            .passage_ids
            .iter()
            .filter_map(|pid| passage_remap.get(pid).cloned())
            .collect();
        target.placements.push(cloned);
        added_placements += 1;
    }

    target.validate()?;
    Ok((added_candidates, added_placements))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        ScriptVisualCandidate, ScriptVisualPassage, ScriptVisualRecommendationRole,
    };

    fn candidate(id: &str, kind: VisualCandidateKind, duration_us: i64) -> ScriptVisualCandidate {
        ScriptVisualCandidate {
            candidate_id: id.into(),
            kind,
            title: id.into(),
            description: String::new(),
            rationale: Some("test".into()),
            origin: Default::default(),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: duration_us,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec!["p1".into()],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        }
    }

    fn passage(id: &str) -> ScriptVisualPassage {
        ScriptVisualPassage {
            passage_id: id.into(),
            start_char: 0,
            end_char: 4,
            text: "text".into(),
            meaning: String::new(),
            intent: String::new(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(1_000_000),
            end_us: Some(2_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: Default::default(),
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        }
    }

    fn document() -> ScriptVisualDocument {
        let mut document = ScriptVisualDocument::new("project-1");
        document.revision = 1;
        document.passages.push(passage("p1"));
        document
            .candidates
            .push(candidate("img-a", VisualCandidateKind::Image, 0));
        document
            .candidates
            .push(candidate("img-b", VisualCandidateKind::Image, 0));
        document
    }

    #[test]
    fn review_state_transitions_are_direct() {
        let mut document = document();
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::CreatePlacementFromPassage {
                candidate_id: "img-a".into(),
                passage_id: "p1".into(),
                start_us: None,
                end_us: None,
            },
            None,
        )
        .unwrap();
        let placement_id = document.placements[0].placement_id.clone();
        for state in [
            ScriptVisualPlacementReviewState::Reserved,
            ScriptVisualPlacementReviewState::Approved,
            ScriptVisualPlacementReviewState::Proposed,
        ] {
            apply_script_visual_edit(
                &mut document,
                &ScriptVisualEdit::SetPlacementReviewState {
                    placement_id: placement_id.clone(),
                    review_state: state,
                },
                None,
            )
            .unwrap();
            assert_eq!(document.placements[0].review_state, state);
        }
    }

    #[test]
    fn replace_candidate_relagates_old_and_shortens_on_short_video() {
        let mut document = document();
        document
            .candidates
            .push(candidate("vid-short", VisualCandidateKind::Video, 400_000));
        document.placements.push(ScriptVisualPlacement {
            placement_id: "pl-1".into(),
            candidate_id: "img-a".into(),
            review_state: ScriptVisualPlacementReviewState::Approved,
            passage_ids: vec!["p1".into()],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Estimated,
            source_in_us: 500_000,
            timing_needs_review: false,
        });
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::ReplacePlacementCandidate {
                placement_id: "pl-1".into(),
                candidate_id: "vid-short".into(),
            },
            None,
        )
        .unwrap();
        let placement = &document.placements[0];
        assert_eq!(placement.candidate_id, "vid-short");
        assert_eq!(placement.end_us, 1_400_000);
        assert_eq!(placement.source_in_us, 0);
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
        assert!(placement.timing_needs_review);
        assert_eq!(
            document.candidate("img-a").unwrap().recommendation_role,
            ScriptVisualRecommendationRole::Alternative
        );
    }

    #[test]
    fn create_placement_rejects_a_duplicate_candidate() {
        let mut document = document();
        document.placements.push(ScriptVisualPlacement {
            placement_id: "pl-1".into(),
            candidate_id: "img-a".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["p1".into()],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Estimated,
            source_in_us: 0,
            timing_needs_review: true,
        });
        let error = apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::CreatePlacementFromPassage {
                candidate_id: "img-a".into(),
                passage_id: "p1".into(),
                start_us: None,
                end_us: None,
            },
            None,
        )
        .unwrap_err();
        assert!(error.contains("déjà placé"));
    }

    #[test]
    fn passage_timing_propagates_only_to_matching_placements() {
        let mut document = document();
        document.placements.push(ScriptVisualPlacement {
            placement_id: "pl-1".into(),
            candidate_id: "img-a".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["p1".into()],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Estimated,
            source_in_us: 0,
            timing_needs_review: false,
        });
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::SetPassageTiming {
                passage_id: "p1".into(),
                start_us: 1_200_000,
                end_us: 2_400_000,
                confirm_timing: false,
            },
            None,
        )
        .unwrap();
        assert_eq!(document.placements[0].start_us, 1_200_000);
        assert_eq!(document.placements[0].end_us, 2_400_000);
        assert!(document.placements[0].timing_needs_review);
        assert!(document.passage("p1").unwrap().timing_needs_review);
    }

    #[test]
    fn confirm_passage_timing_clears_the_flag() {
        let mut document = document();
        document.passages[0].timing_needs_review = true;
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::ConfirmPassageTiming {
                passage_id: "p1".into(),
            },
            None,
        )
        .unwrap();
        assert!(!document.passage("p1").unwrap().timing_needs_review);
    }

    #[test]
    fn every_catalogued_operation_deserializes() {
        let samples = [
            r#"{"op":"set_placement_review_state","placement_id":"p","review_state":"reserved"}"#,
            r#"{"op":"replace_placement_candidate","placement_id":"p","candidate_id":"c"}"#,
            r#"{"op":"create_placement_from_passage","candidate_id":"c","passage_id":"p1"}"#,
            r#"{"op":"set_passage_timing","passage_id":"p1","start_us":0,"end_us":1}"#,
            r#"{"op":"confirm_passage_timing","passage_id":"p1"}"#,
            r#"{"op":"set_placement_bounds","placement_id":"p","start_us":0,"end_us":1,"source_in_us":0}"#,
            r#"{"op":"delete_placement","placement_id":"p"}"#,
            r#"{"op":"sync_passages_with_composition","composition_id":"c"}"#,
            r#"{"op":"refresh_voice_reference","composition_id":"c"}"#,
            r#"{"op":"refresh_voice_reference","composition_id":"c","voice_clip_id":"v1"}"#,
            r#"{"op":"set_passage_visual_spec","passage_id":"p1","act_id":"acte-01","visual_role":"schema_motion","target_medium":"motion_graphic","recommended_skill":"search_svg_vectors_icons","visual_brief":"Carte alpine animée"}"#,
            r#"{"op":"split_passage_into_beats","passage_id":"p1","splits":[{"passage_id":"00000000-0000-0000-0000-000000000011","start_char":0,"end_char":2,"start_us":0,"end_us":500000},{"passage_id":"00000000-0000-0000-0000-000000000012","start_char":2,"end_char":4,"start_us":500000,"end_us":1000000}]}"#,
        ];
        let mut names = std::collections::BTreeSet::new();
        for sample in samples {
            let edit: ScriptVisualEdit = serde_json::from_str(sample).expect(sample);
            let value: serde_json::Value = serde_json::to_value(&edit).unwrap();
            names.insert(value["op"].as_str().unwrap().to_owned());
        }
        assert_eq!(names.len(), 11, "expected 11 distinct operations");
    }

    #[test]
    fn set_visual_spec_and_split_passage_into_beats_preserve_script_and_timing() {
        let script = "Première phrase. Deuxième phrase.";
        let mut document = ScriptVisualDocument::new("project-1");
        document.draft_text = Some(script.into());
        let parent_id = uuid::Uuid::new_v4().to_string();
        document.passages.push(ScriptVisualPassage {
            passage_id: parent_id.clone(),
            start_char: 0,
            end_char: script.chars().count(),
            text: script.into(),
            meaning: "Sens global".into(),
            intent: "Poser le contexte".into(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            script_sha256: script_sha256(script),
            word_cues: vec![],
            start_us: Some(0),
            end_us: Some(8_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: Default::default(),
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        });

        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::SetPassageVisualSpec {
                passage_id: parent_id.clone(),
                act_id: Some("acte-01".into()),
                act_label: Some("Prologue".into()),
                visual_role: Some(VisualBeatRole::ArchiveProof),
                target_medium: Some(VisualTargetMedium::LocalImage),
                recommended_skill: Some("search_wikimedia_archives".into()),
                visual_brief: Some("Photo actuelle du parking du Martinet".into()),
                contract: None,
            },
            None,
        )
        .unwrap();
        assert_eq!(document.passages[0].act_id, "acte-01");
        assert_eq!(document.passages[0].visual_role, VisualBeatRole::ArchiveProof);

        let beat_1 = uuid::Uuid::new_v4().to_string();
        let beat_2 = uuid::Uuid::new_v4().to_string();
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::SplitPassageIntoBeats {
                passage_id: parent_id,
                splits: vec![
                    PassageBeatSplitInput {
                        passage_id: beat_1.clone(),
                        start_char: 0,
                        end_char: 16,
                        start_us: 0,
                        end_us: 4_000_000,
                        meaning: "Beat 1".into(),
                        intent: String::new(),
                        act_id: String::new(),
                        act_label: String::new(),
                        visual_role: VisualBeatRole::BrollAction,
                        target_medium: VisualTargetMedium::VideoClip,
                        recommended_skill: "search_stock_video_public".into(),
                        visual_brief: "Route forestière en vue aérienne".into(),
                    },
                    PassageBeatSplitInput {
                        passage_id: beat_2.clone(),
                        start_char: 17,
                        end_char: script.chars().count(),
                        start_us: 4_000_000,
                        end_us: 8_000_000,
                        meaning: "Beat 2".into(),
                        intent: String::new(),
                        act_id: String::new(),
                        act_label: String::new(),
                        visual_role: VisualBeatRole::SchemaMotion,
                        target_medium: VisualTargetMedium::MotionGraphic,
                        recommended_skill: "search_svg_vectors_icons".into(),
                        visual_brief: "Carte animée du cul-de-sac".into(),
                    },
                ],
            },
            None,
        )
        .unwrap();
        assert_eq!(document.passages.len(), 2);
        assert_eq!(document.passages[0].passage_id, beat_1);
        assert_eq!(document.passages[0].text, "Première phrase.");
        assert_eq!(document.passages[0].act_id, "acte-01");
        assert_eq!(document.passages[1].passage_id, beat_2);
        assert_eq!(document.passages[1].text, "Deuxième phrase.");
        assert_eq!(document.passages[1].visual_role, VisualBeatRole::SchemaMotion);
        document.validate().unwrap();
    }

    #[test]
    fn refresh_voice_reference_requires_voiceover_and_flags_timing_changes() {
        let mut document = document();
        let mut composition = Composition::blank("project-1", "Montage");
        let error = apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::RefreshVoiceReference {
                composition_id: composition.composition_id.clone(),
                voice_clip_id: None,
            },
            Some(&composition),
        )
        .unwrap_err();
        assert!(error.contains("voix off"));

        composition
            .assets
            .push(crate::editing_studio::CompositionAsset {
                asset_id: "asset-v".into(),
                kind: crate::editing_studio::CompositionAssetKind::Audio,
                name: "Voix".into(),
                path: "voix.wav".into(),
                sha256: "a".repeat(64),
                duration_us: 5_000_000,
                width: 0,
                height: 0,
                fps_num: 0,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
        composition
            .audio_clips
            .push(crate::editing_studio::AudioClip {
                clip_id: "voice-1".into(),
                track_id: "track-a1".into(),
                asset_id: "asset-v".into(),
                kind: crate::editing_studio::AudioClipKind::Voiceover,
                start_us: 250_000,
                duration_us: 3_000_000,
                source_in_us: 0,
                gain: 1.0,
                fade_in_us: 0,
                fade_out_us: 0,
                narration_text: String::new(),
                voiceover_generation: None,
            });
        apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::RefreshVoiceReference {
                composition_id: composition.composition_id.clone(),
                voice_clip_id: Some("voice-1".into()),
            },
            Some(&composition),
        )
        .unwrap();
        assert_eq!(
            document
                .voice_reference
                .as_ref()
                .map(|v| v.audio_clip_id.as_str()),
            Some("voice-1")
        );
        assert!(document.passage("p1").unwrap().timing_needs_review);
    }

    #[test]
    fn invalid_bounds_leave_the_document_untouched() {
        let mut document = document();
        let before = document.clone();
        let error = apply_script_visual_edit(
            &mut document,
            &ScriptVisualEdit::SetPassageTiming {
                passage_id: "p1".into(),
                start_us: 3_000_000,
                end_us: 2_000_000,
                confirm_timing: false,
            },
            None,
        )
        .unwrap_err();
        assert!(error.contains("bornes"));
        assert_eq!(document, before);
    }

    #[test]
    fn copy_visual_research_to_document_transfers_candidates_passages_and_placements() {
        let script = "text";
        let passage_id = uuid::Uuid::new_v4().to_string();
        let candidate_id = uuid::Uuid::new_v4().to_string();
        let placement_id = uuid::Uuid::new_v4().to_string();

        let mut source = ScriptVisualDocument::new_for_composition("project", Some("comp-1"));
        source.revision = 1;
        source.draft_text = Some(script.into());
        source.passages.push(ScriptVisualPassage {
            passage_id: passage_id.clone(),
            script_sha256: script_sha256(script),
            ..passage(&passage_id)
        });
        let mut src_candidate = candidate(&candidate_id, VisualCandidateKind::Image, 0);
        src_candidate.media_path = "C:/project/media/photo.png".into();
        src_candidate.media_sha256 = "a".repeat(64);
        src_candidate.passage_ids = vec![passage_id.clone()];
        source.candidates.push(src_candidate);
        source.placements.push(ScriptVisualPlacement {
            placement_id: placement_id.clone(),
            candidate_id,
            review_state: ScriptVisualPlacementReviewState::Approved,
            passage_ids: vec![passage_id],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Imported,
            source_in_us: 0,
            timing_needs_review: false,
        });
        source.validate().unwrap();

        let mut target = ScriptVisualDocument::new_for_composition("project", Some("comp-2"));
        target.draft_text = Some(script.into());

        let (added_candidates, added_placements) =
            copy_visual_research_to_document(&source, &mut target).unwrap();
        assert_eq!(added_candidates, 1);
        assert_eq!(added_placements, 1);
        assert_eq!(target.passages.len(), 1);
        assert_eq!(target.candidates.len(), 1);
        assert_eq!(target.placements.len(), 1);
        assert_ne!(target.placements[0].placement_id, placement_id);

        // Copying a second time is idempotent for identical placements/candidates.
        let (added_again_c, added_again_p) =
            copy_visual_research_to_document(&source, &mut target).unwrap();
        assert_eq!(added_again_c, 0);
        assert_eq!(added_again_p, 0);
        assert_eq!(target.placements.len(), 1);
    }
}
