//! Live control of the two local audio analyses of the Studio: pause detection
//! (`composition_silence`) and speech classification (`composition_speech`).
//!
//! Every operation delegates to the existing GUI state machine; this module only
//! checks the agent preconditions (revealed project, exact composition, stale
//! revision, selected clip and index bounds) and reports a precise error.

use super::TrackContentApp;
use crate::agent_runtime::contract::{
    StudioSilenceOperation, StudioSpeechCategory, StudioSpeechOperation,
};
use crate::editing_studio::{CompositionEditorState, SpeechTrackCategory, Workspace};

pub(super) fn apply_silence(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioSilenceOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let workspace = &mut app.workspaces.editing_studio;
    match operation {
        StudioSilenceOperation::Analyze {
            composition_id,
            clip_id,
            threshold_db,
            minimum_silence_seconds,
            edge_padding_seconds,
        } => {
            ensure_active_composition(&mut workspace.composition, composition_id)?;
            if !is_audio_or_video_clip(workspace, clip_id) {
                return Err("Seuls les clips audio et vidéo peuvent être analysés.".into());
            }
            let previous_clip = workspace.composition.selected_clip_id.clone();
            let previous_selection = workspace.composition.selected_clip_ids.clone();
            let previous_threshold = workspace.composition_silence.threshold_db;
            let previous_min = workspace.composition_silence.minimum_silence_seconds;
            let previous_padding = workspace.composition_silence.edge_padding_seconds;

            workspace.composition.select_clip(Some(clip_id.clone()));
            let state = &mut workspace.composition_silence;
            if let Some(threshold_db) = threshold_db {
                state.threshold_db = f64::from(*threshold_db);
            }
            if let Some(minimum_silence_seconds) = minimum_silence_seconds {
                state.minimum_silence_seconds = f64::from(*minimum_silence_seconds);
            }
            if let Some(edge_padding_seconds) = edge_padding_seconds {
                state.edge_padding_seconds = f64::from(*edge_padding_seconds);
            }
            if let Err(error) = state.start_analysis(&workspace.composition, &workspace.project_id)
            {
                state.threshold_db = previous_threshold;
                state.minimum_silence_seconds = previous_min;
                state.edge_padding_seconds = previous_padding;
                workspace.composition.selected_clip_id = previous_clip;
                workspace.composition.selected_clip_ids = previous_selection;
                return Err(error);
            }
            workspace.notice = Some("Analyse des pauses lancée sur le clip sélectionné.".into());
        }
        StudioSilenceOperation::SetRangeIncluded { index, included } => {
            if workspace.composition_silence.is_running() {
                return Err(
                    "Attends la fin de l’opération sur les pauses avant de modifier les plages."
                        .into(),
                );
            }
            if !workspace
                .composition_silence
                .result_is_current(&workspace.composition, &workspace.project_id)
            {
                return Err(
                    "Le clip ou ses réglages ont changé. Relance l’analyse des pauses.".into(),
                );
            }
            let range_count = workspace
                .composition_silence
                .review()
                .map(|review| review.ranges.len())
                .ok_or("Lance d’abord l’analyse des pauses du clip.")?;
            if *index >= range_count {
                return Err(format!(
                    "La plage {index} n’existe pas : le rapport en contient {range_count}."
                ));
            }
            workspace
                .composition_silence
                .set_range_included(*index, *included);
        }
        StudioSilenceOperation::SetAllRangesIncluded { included } => {
            if workspace.composition_silence.is_running() {
                return Err(
                    "Attends la fin de l’opération sur les pauses avant de modifier les plages."
                        .into(),
                );
            }
            if workspace.composition_silence.review().is_none() {
                return Err("Lance d’abord l’analyse des pauses du clip.".into());
            }
            if !workspace
                .composition_silence
                .result_is_current(&workspace.composition, &workspace.project_id)
            {
                return Err(
                    "Le clip ou ses réglages ont changé. Relance l’analyse des pauses.".into(),
                );
            }
            workspace
                .composition_silence
                .set_all_ranges_included(*included);
        }
        StudioSilenceOperation::Apply {
            composition_id,
            expected_revision,
            confirm_full_clip_removal,
        } => {
            ensure_expected_revision(&mut workspace.composition, composition_id, *expected_revision)?;
            let previous_confirmed = workspace.composition_silence.full_clip_removal_confirmed();
            workspace
                .composition_silence
                .set_full_clip_removal_confirmed(*confirm_full_clip_removal);
            if let Err(error) = workspace
                .composition_silence
                .request_apply(&workspace.composition, &workspace.project_id)
            {
                workspace
                    .composition_silence
                    .set_full_clip_removal_confirmed(previous_confirmed);
                return Err(error);
            }
            workspace.notice = Some("Vérification de la source avant la coupe des pauses.".into());
        }
        StudioSilenceOperation::Cancel {} => {
            if !workspace.composition_silence.is_running() {
                return Err("Aucune analyse de pauses en cours à annuler.".into());
            }
            workspace.composition_silence.cancel_operation();
        }
    }
    Ok(())
}

pub(super) fn apply_speech(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioSpeechOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let workspace = &mut app.workspaces.editing_studio;
    match operation {
        StudioSpeechOperation::Analyze {
            composition_id,
            clip_id,
            sensitivity,
        } => {
            ensure_active_composition(&mut workspace.composition, composition_id)?;
            if !is_video_clip(workspace, clip_id) {
                return Err("Seul un clip vidéo du montage peut être classé.".into());
            }
            let previous_clip = workspace.composition.selected_clip_id.clone();
            let previous_selection = workspace.composition.selected_clip_ids.clone();
            let previous_sensitivity = workspace.composition_speech.sensitivity.clone();

            workspace.composition.select_clip(Some(clip_id.clone()));
            let state = &mut workspace.composition_speech;
            if let Some(sensitivity) = sensitivity {
                state.sensitivity = sensitivity.key().to_owned();
            }
            let next_sensitivity = state.sensitivity.clone();
            let keep_ambiguous = state.keep_ambiguous;
            let merge_short_gaps = state.merge_short_gaps;
            if let Err(error) = state.start_analysis(
                &workspace.composition,
                &workspace.project_id,
                &next_sensitivity,
                keep_ambiguous,
                merge_short_gaps,
            ) {
                state.sensitivity = previous_sensitivity;
                workspace.composition.selected_clip_id = previous_clip;
                workspace.composition.selected_clip_ids = previous_selection;
                return Err(error);
            }
            workspace.notice = Some("Analyse des paroles lancée sur la vidéo sélectionnée.".into());
        }
        StudioSpeechOperation::SetCategory {
            segment_index,
            category,
        } => {
            if !workspace
                .composition_speech
                .result_is_current(&workspace.composition, &workspace.project_id)
            {
                return Err(
                    "La vidéo sélectionnée ou le montage a changé. Relance l’analyse des paroles."
                        .into(),
                );
            }
            let segment_count = workspace
                .composition_speech
                .review()
                .map(|review| review.segments.len())
                .ok_or("Lance d’abord l’analyse des paroles de la vidéo.")?;
            if *segment_index >= segment_count {
                return Err(format!(
                    "Le segment {segment_index} n’existe pas : le rapport en contient {segment_count}."
                ));
            }
            workspace.composition_speech.set_category(
                *segment_index,
                speech_category(*category),
            );
        }
        StudioSpeechOperation::Apply {
            composition_id,
            expected_revision,
        } => {
            ensure_expected_revision(&mut workspace.composition, composition_id, *expected_revision)?;
            workspace
                .composition_speech
                .request_apply(&workspace.composition, &workspace.project_id)?;
            workspace.notice = Some("Vérification de la source avant création des pistes.".into());
        }
        StudioSpeechOperation::Cancel {} => {
            if !workspace.composition_speech.is_running() {
                return Err("Aucune analyse des paroles en cours à annuler.".into());
            }
            workspace.composition_speech.cancel();
        }
        StudioSpeechOperation::Reset {} => {
            workspace.composition_speech.reset();
            workspace.notice = Some("Rapport de classification paroles réinitialisé.".into());
        }
    }
    Ok(())
}

fn speech_category(category: StudioSpeechCategory) -> SpeechTrackCategory {
    match category {
        StudioSpeechCategory::SpokenVisible => SpeechTrackCategory::SpeechHumanVisible,
        StudioSpeechCategory::SpokenHidden => SpeechTrackCategory::SpeechNoHumanDetected,
        StudioSpeechCategory::NonSpoken => SpeechTrackCategory::Rest,
    }
}

fn ensure_active_composition(
    editor: &mut CompositionEditorState,
    composition_id: &str,
) -> Result<(), String> {
    if editor
        .active
        .as_ref()
        .is_none_or(|composition| composition.composition_id != composition_id)
        && !editor.select_composition(composition_id)
    {
        return Err(
            "Montage indisponible ou modifications locales en cours; attends son chargement puis réessaie."
                .into(),
        );
    }
    if editor
        .active
        .as_ref()
        .is_some_and(|composition| composition.composition_id == composition_id)
    {
        Ok(())
    } else {
        Err("Le montage exact n’est pas encore chargé.".into())
    }
}

fn ensure_expected_revision(
    editor: &mut CompositionEditorState,
    composition_id: &str,
    expected_revision: u64,
) -> Result<(), String> {
    ensure_active_composition(editor, composition_id)?;
    let composition = editor
        .active
        .as_ref()
        .ok_or("Le montage exact n’est pas encore chargé.")?;
    if composition.revision != expected_revision {
        return Err(format!(
            "Révision périmée : attendue {expected_revision}, actuelle {}.",
            composition.revision
        ));
    }
    Ok(())
}

fn is_video_clip(workspace: &Workspace, clip_id: &str) -> bool {
    workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == clip_id)
        })
}

fn is_audio_or_video_clip(workspace: &Workspace, clip_id: &str) -> bool {
    workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == clip_id)
                || composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == clip_id)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_runtime::contract::StudioSpeechSensitivity;
    use crate::editing_studio::{Composition, CompositionEditorState};

    fn editor() -> CompositionEditorState {
        let mut editor = CompositionEditorState::default();
        editor.project_id = "project-a".into();
        let mut composition = Composition::blank("project-a", "Montage");
        composition.revision = 6;
        editor.active = Some(composition.clone());
        editor.compositions = vec![composition];
        editor
    }

    #[test]
    fn speech_categories_map_to_the_native_classification_tracks() {
        assert_eq!(
            speech_category(StudioSpeechCategory::SpokenVisible),
            SpeechTrackCategory::SpeechHumanVisible
        );
        assert_eq!(
            speech_category(StudioSpeechCategory::SpokenHidden),
            SpeechTrackCategory::SpeechNoHumanDetected
        );
        assert_eq!(
            speech_category(StudioSpeechCategory::NonSpoken),
            SpeechTrackCategory::Rest
        );
    }

    #[test]
    fn stale_revisions_and_unknown_compositions_are_refused() {
        let mut editor = editor();
        let composition_id = editor.active.as_ref().unwrap().composition_id.clone();
        assert!(ensure_expected_revision(&mut editor, &composition_id, 6).is_ok());
        let error = ensure_expected_revision(&mut editor, &composition_id, 5).unwrap_err();
        assert!(error.contains("Révision périmée"));
        let error = ensure_active_composition(&mut editor, "unknown-composition").unwrap_err();
        assert!(error.contains("indisponible"));
    }

    #[test]
    fn the_video_guard_only_accepts_video_clips() {
        let mut workspace = Workspace::default();
        workspace.project_id = "project-a".into();
        workspace.composition = editor();
        assert!(!is_video_clip(&workspace, "clip-a"));
        assert!(!is_audio_or_video_clip(&workspace, "clip-a"));
    }

    #[test]
    fn failed_silence_and_speech_operations_keep_selection_and_settings_unchanged() {
        let mut app = TrackContentApp::new();
        app.shell.project_id = "project-a".into();
        app.workspaces.editing_studio.project_id = "project-a".into();
        app.workspaces.editing_studio.composition = editor();
        let composition_id = app
            .workspaces
            .editing_studio
            .composition
            .active
            .as_ref()
            .unwrap()
            .composition_id
            .clone();
        app.workspaces
            .editing_studio
            .composition
            .select_clip(Some("original-clip".into()));
        app.workspaces.editing_studio.composition_silence.threshold_db = -30.0;
        app.workspaces.editing_studio.composition_speech.sensitivity = "normal".into();

        // Missing / non-audio clip for silence analysis must leave selection and threshold untouched.
        assert!(
            apply_silence(
                &mut app,
                "project-a",
                &StudioSilenceOperation::Analyze {
                    composition_id: composition_id.clone(),
                    clip_id: "missing-clip".into(),
                    threshold_db: Some(-42.0),
                    minimum_silence_seconds: None,
                    edge_padding_seconds: None,
                },
            )
            .is_err()
        );
        assert_eq!(
            app.workspaces
                .editing_studio
                .composition
                .selected_clip_id
                .as_deref(),
            Some("original-clip")
        );
        assert_eq!(
            app.workspaces.editing_studio.composition_silence.threshold_db,
            -30.0
        );

        // Missing / non-video clip for speech analysis must leave selection and sensitivity untouched.
        assert!(
            apply_speech(
                &mut app,
                "project-a",
                &StudioSpeechOperation::Analyze {
                    composition_id,
                    clip_id: "missing-clip".into(),
                    sensitivity: Some(StudioSpeechSensitivity::Agressif),
                },
            )
            .is_err()
        );
        assert_eq!(
            app.workspaces
                .editing_studio
                .composition
                .selected_clip_id
                .as_deref(),
            Some("original-clip")
        );
        assert_eq!(
            app.workspaces.editing_studio.composition_speech.sensitivity,
            "normal"
        );

        // Range/category edits without a current report must fail cleanly.
        assert!(
            apply_silence(
                &mut app,
                "project-a",
                &StudioSilenceOperation::SetRangeIncluded {
                    index: 0,
                    included: false,
                },
            )
            .is_err()
        );
        assert!(
            apply_speech(
                &mut app,
                "project-a",
                &StudioSpeechOperation::SetCategory {
                    segment_index: 0,
                    category: StudioSpeechCategory::NonSpoken,
                },
            )
            .is_err()
        );
    }
}
