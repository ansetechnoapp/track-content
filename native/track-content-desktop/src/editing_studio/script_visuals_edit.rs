//! Pure, revision-checked curation edits for `Visuels du script`.
//!
//! This module is the single source of truth for the mutations the UI, the CLI
//! and the live control share: placement review state, candidate replacement,
//! placement creation, passage timing, bounds, deletion and sync. Every batch
//! is applied on a clone and validated before a single save, so a failing
//! operation rolls the whole batch back.

use serde::{Deserialize, Serialize};

use super::{
    Composition, ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, StudioStore, VisualCandidateKind, VisualTimingBasis,
    script_visuals::refresh_voice_reference_in_document,
    sync_script_visual_document_with_composition,
};

const MAX_EDIT_BATCH: usize = 64;
const MAX_TIMELINE_US: i64 = 21_600_000_000;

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
    }
    Ok(())
}

/// Applies a bounded batch atomically and persists it with a revision check.
pub fn apply_script_visual_edits(
    store: &mut StudioStore,
    project_id: &str,
    expected_revision: u64,
    edits: &[ScriptVisualEdit],
) -> Result<ScriptVisualDocument, String> {
    if edits.is_empty() || edits.len() > MAX_EDIT_BATCH {
        return Err(format!(
            "Le lot d’édition doit contenir de 1 à {MAX_EDIT_BATCH} opérations."
        ));
    }
    let document = store
        .load_script_visual_document(project_id)?
        .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
    if document.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            document.revision
        ));
    }
    let needs_composition = edits.iter().any(|edit| {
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
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(1_000_000),
            end_us: Some(2_000_000),
            timing_basis: Some(VisualTimingBasis::Imported),
            decision: Default::default(),
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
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
        ];
        let mut names = std::collections::BTreeSet::new();
        for sample in samples {
            let edit: ScriptVisualEdit = serde_json::from_str(sample).expect(sample);
            let value: serde_json::Value = serde_json::to_value(&edit).unwrap();
            names.insert(value["op"].as_str().unwrap().to_owned());
        }
        assert_eq!(names.len(), 9, "expected 9 distinct operations");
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
}
