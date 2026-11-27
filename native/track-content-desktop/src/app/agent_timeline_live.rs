//! Live timeline state and clipboard actions driven by the agent runtime.
//!
//! Everything here delegates to the same `CompositionEditorState` methods the
//! Studio uses, so undo history, notices and saved revisions stay consistent.

use crate::agent_runtime::contract::{TimelineLiveAction, WorkAreaCommand};
use crate::editing_studio::{CompositionEditorState, WorkAreaRange, Workspace as StudioWorkspace};

/// Applies the selection, snapping flags and work area of a `studio_timeline`
/// command. Viewport fields (playhead, zoom, scroll) stay in the runtime.
pub(super) fn apply_timeline_state(
    workspace: &mut StudioWorkspace,
    primary_clip_id: Option<&str>,
    selected_clip_ids: Option<&[String]>,
    selected_track_id: Option<&str>,
    snap_enabled: Option<bool>,
    main_track_magnet_enabled: Option<bool>,
    work_area: Option<&WorkAreaCommand>,
) -> Result<(), String> {
    if let Some(track_id) = selected_track_id {
        let composition = workspace
            .composition
            .active
            .as_ref()
            .ok_or("Montage absent.")?;
        if !track_id.is_empty() && composition.track_index(track_id).is_none() {
            return Err("La piste sélectionnée n’existe pas dans ce montage.".into());
        }
        workspace.composition.selected_track_id = (!track_id.is_empty()).then(|| track_id.to_owned());
    }
    if let Some(clip_ids) = selected_clip_ids {
        select_clips(&mut workspace.composition, primary_clip_id, clip_ids)?;
    }
    if let Some(enabled) = snap_enabled {
        workspace.composition.set_snap_enabled(enabled);
    }
    if let Some(enabled) = main_track_magnet_enabled {
        workspace.composition.set_main_track_magnet_enabled(enabled);
    }
    if let Some(work_area) = work_area {
        apply_work_area(&mut workspace.composition, work_area)?;
    }
    Ok(())
}

fn select_clips(
    editor: &mut CompositionEditorState,
    primary_clip_id: Option<&str>,
    clip_ids: &[String],
) -> Result<(), String> {
    let composition = editor.active.as_ref().ok_or("Montage absent.")?;
    for clip_id in clip_ids {
        if !composition.clip_exists(clip_id) {
            return Err(format!("Le clip {clip_id} n’existe pas dans ce montage."));
        }
    }
    if let Some(primary) = primary_clip_id
        && !clip_ids.iter().any(|clip_id| clip_id == primary)
    {
        return Err(
            "clip_id doit figurer dans selected_clip_ids quand les deux sont fournis.".into(),
        );
    }
    let mut seen = std::collections::HashSet::with_capacity(clip_ids.len());
    editor.selected_clip_ids = clip_ids
        .iter()
        .filter(|clip_id| seen.insert(clip_id.as_str()))
        .cloned()
        .collect();
    editor.selected_clip_id = primary_clip_id
        .map(str::to_owned)
        .or_else(|| clip_ids.first().cloned());
    Ok(())
}

fn apply_work_area(
    editor: &mut CompositionEditorState,
    command: &WorkAreaCommand,
) -> Result<(), String> {
    match command {
        WorkAreaCommand::Clear => {
            editor.clear_work_area();
        }
        WorkAreaCommand::MarkSelectedClip => {
            if !editor.mark_work_area_clip() {
                return Err(
                    "Aucun clip sélectionné ou sous la tête de lecture ne peut baliser la zone de travail."
                        .into(),
                );
            }
        }
        WorkAreaCommand::SetIn { time_us } => {
            if !editor.set_work_area_in(*time_us) {
                return Err("Montage absent : la zone de travail ne peut pas être modifiée.".into());
            }
        }
        WorkAreaCommand::SetOut { time_us } => {
            if !editor.set_work_area_out(*time_us) {
                return Err("Montage absent : la zone de travail ne peut pas être modifiée.".into());
            }
        }
        WorkAreaCommand::Set {
            in_us,
            out_us,
            track_ids,
        } => {
            if !editor.set_work_area_bounds(*in_us, *out_us) {
                return Err("La zone de travail exige out_us supérieur à in_us et un montage actif.".into());
            }
            let track_ids = validated_track_ids(editor, track_ids)?;
            if let Some(area) = editor.work_area.as_mut() {
                area.track_ids = track_ids;
            }
        }
        WorkAreaCommand::SetTracks { track_ids } => {
            let track_ids = validated_track_ids(editor, track_ids)?;
            editor
                .work_area
                .get_or_insert_with(WorkAreaRange::default)
                .track_ids = track_ids;
        }
    }
    Ok(())
}

fn validated_track_ids(
    editor: &CompositionEditorState,
    track_ids: &[String],
) -> Result<Option<Vec<String>>, String> {
    if track_ids.is_empty() {
        return Ok(None);
    }
    let composition = editor.active.as_ref().ok_or("Montage absent.")?;
    for track_id in track_ids {
        if composition.track_index(track_id).is_none() {
            return Err(format!("La piste {track_id} n’existe pas dans ce montage."));
        }
    }
    Ok(Some(track_ids.to_vec()))
}

/// Applies one timeline action and reports what changed.
pub(super) fn apply_timeline_action(
    workspace: &mut StudioWorkspace,
    action: TimelineLiveAction,
) -> Result<String, String> {
    if workspace.composition.active.is_none() {
        return Err("Ouvre d’abord la timeline du projet exact avec studio_reveal.".into());
    }
    let editor = &mut workspace.composition;
    let transport_target = {
        let composition = editor.active.as_ref().expect("composition checked above");
        let duration_us = composition.duration_us().max(0);
        match &action {
            TimelineLiveAction::StepFrames { frames } => {
                let frame_us = (1_000_000.0 * composition.fps_den.max(1) as f64
                    / composition.fps_num.max(1) as f64)
                    .round()
                    .max(1.0);
                let current_frame = (editor.playhead_us as f64 / frame_us).round() as i64;
                let target_us = ((current_frame.saturating_add(*frames)).max(0) as f64
                    * frame_us)
                    .round() as i64;
                let clamped_us = target_us.clamp(0, duration_us);
                Some((
                    Some(clamped_us),
                    clamped_us as f64 / 1_000_000.0,
                    false,
                    format!("Tête de lecture déplacée ({frames:+} image(s))."),
                ))
            }
            TimelineLiveAction::StepSeconds { seconds } => {
                let delta_us = (seconds * 1_000_000.0).round() as i64;
                let clamped_us = editor.playhead_us.saturating_add(delta_us).clamp(0, duration_us);
                Some((
                    None,
                    clamped_us as f64 / 1_000_000.0,
                    false,
                    format!("Tête de lecture déplacée ({seconds:+.3} s)."),
                ))
            }
            TimelineLiveAction::SeekStart => Some((
                Some(0),
                0.0,
                true,
                "Tête de lecture placée au début.".to_string(),
            )),
            TimelineLiveAction::SeekEnd => Some((
                Some(duration_us),
                duration_us as f64 / 1_000_000.0,
                true,
                "Tête de lecture placée à la fin.".to_string(),
            )),
            _ => None,
        }
    };
    if let Some((exact_us, seconds, exact_seek, outcome)) = transport_target {
        if exact_seek {
            let target_us = exact_us.unwrap_or(0).max(0);
            workspace.composition.set_playhead_us(target_us);
            workspace.current_time_seconds =
                workspace.composition.playhead_us as f64 / 1_000_000.0;
            let _ = workspace
                .player
                .command("seek", Some(workspace.current_time_seconds));
        } else {
            super::editing_studio_rush_ui::seek(workspace, seconds);
        }
        return Ok(outcome);
    }

    match action {
        TimelineLiveAction::Undo => {
            if !editor.can_undo() {
                return Err("Rien à annuler dans ce montage.".into());
            }
            editor.undo();
            Ok(announce(editor, "Annulation appliquée."))
        }
        TimelineLiveAction::Redo => {
            if !editor.can_redo() {
                return Err("Rien à rétablir dans ce montage.".into());
            }
            editor.redo();
            Ok(announce(editor, "Rétablissement appliqué."))
        }
        TimelineLiveAction::Play => {
            set_playback(workspace, true);
            Ok("Lecture démarrée.".into())
        }
        TimelineLiveAction::Pause => {
            set_playback(workspace, false);
            Ok("Lecture mise en pause.".into())
        }
        TimelineLiveAction::TogglePlay => {
            let playing = !workspace.is_playing;
            set_playback(workspace, playing);
            Ok(if playing {
                "Lecture démarrée.".into()
            } else {
                "Lecture mise en pause.".into()
            })
        }
        TimelineLiveAction::CopySelected => {
            let count = editor.copy_selected_clips();
            if count == 0 {
                return Err(action_error(editor, "Aucun clip sélectionné à copier."));
            }
            Ok(format!("{count} clip(s) copié(s)."))
        }
        TimelineLiveAction::CutSelected => {
            let count = editor.cut_selected_clips();
            if count == 0 {
                return Err(action_error(editor, "Aucun clip sélectionné à couper."));
            }
            Ok(format!("{count} clip(s) coupé(s)."))
        }
        TimelineLiveAction::PasteAtPlayhead => {
            let pasted = editor.paste_clips_at_playhead();
            if pasted.is_empty() {
                return Err(action_error(
                    editor,
                    "Le presse-papiers ne contient aucun clip.",
                ));
            }
            Ok(format!("{} clip(s) collé(s).", pasted.len()))
        }
        TimelineLiveAction::DuplicateSelected => {
            let duplicated = editor.duplicate_selected_clips();
            if duplicated.is_empty() {
                return Err(action_error(editor, "Aucun clip sélectionné à dupliquer."));
            }
            Ok(format!("{} clip(s) dupliqué(s).", duplicated.len()))
        }
        TimelineLiveAction::CopyAttributes => {
            if !editor.copy_selected_clip_attributes() {
                return Err(action_error(
                    editor,
                    "Sélectionne un clip pour copier ses attributs.",
                ));
            }
            Ok(announce(editor, "Attributs copiés."))
        }
        TimelineLiveAction::PasteAttributes => {
            let pasted = editor.paste_attributes_to_selected_clips();
            if pasted == 0 {
                return Err(action_error(
                    editor,
                    "Aucun attribut copié ou aucun clip compatible sélectionné.",
                ));
            }
            Ok(format!("Attributs collés sur {pasted} clip(s)."))
        }
        TimelineLiveAction::GroupSelected => {
            if !editor.group_selected_clips() {
                return Err(action_error(
                    editor,
                    "Sélectionne au moins deux clips à lier.",
                ));
            }
            Ok(announce(editor, "Clips liés."))
        }
        TimelineLiveAction::UngroupSelected => {
            if !editor.ungroup_selected_clips() {
                return Err(action_error(
                    editor,
                    "Aucun clip sélectionné n’appartient à un groupe lié.",
                ));
            }
            Ok(announce(editor, "Clips séparés."))
        }
        TimelineLiveAction::CreateCompoundSequence => {
            let Some(sequence_id) = editor.create_compound_sequence_from_selection() else {
                return Err(action_error(
                    editor,
                    "Sélectionne au moins un clip pour créer une séquence composée.",
                ));
            };
            Ok(format!("Séquence composée {sequence_id} créée."))
        }
        TimelineLiveAction::DeleteSelected { ripple } => {
            if !editor.remove_selected_with_ripple(ripple) {
                return Err(action_error(editor, "Aucun clip sélectionné à supprimer."));
            }
            Ok(announce(
                editor,
                if ripple {
                    "Sélection supprimée avec ripple."
                } else {
                    "Sélection supprimée."
                },
            ))
        }
        TimelineLiveAction::ValidateVoiceoverCandidate => {
            let Some(clip_id) = editor.selected_clip_id.clone() else {
                return Err("Sélectionne le clip de voix off à valider.".into());
            };
            if !editor.validate_voiceover_candidate(&clip_id) {
                return Err(action_error(
                    editor,
                    "Ce clip ne peut pas être validé comme voix off.",
                ));
            }
            Ok(format!("Voix off {clip_id} validée."))
        }
        TimelineLiveAction::DeleteLeftOfPlayhead => {
            if !editor.delete_left_of_playhead() {
                return Err(action_error(
                    editor,
                    "Rien à supprimer à gauche de la tête de lecture.",
                ));
            }
            Ok(announce(editor, "Clips supprimés avant la tête de lecture."))
        }
        TimelineLiveAction::DeleteRightOfPlayhead => {
            if !editor.delete_right_of_playhead() {
                return Err(action_error(
                    editor,
                    "Rien à supprimer à droite de la tête de lecture.",
                ));
            }
            Ok(announce(editor, "Clips supprimés après la tête de lecture."))
        }
        TimelineLiveAction::StepFrames { .. }
        | TimelineLiveAction::StepSeconds { .. }
        | TimelineLiveAction::SeekStart
        | TimelineLiveAction::SeekEnd => unreachable!("transport handled before editing"),
    }
}

fn set_playback(workspace: &mut StudioWorkspace, playing: bool) {
    let _ = workspace
        .player
        .command(if playing { "play" } else { "pause" }, None);
    workspace.is_playing = playing;
}

fn announce(editor: &CompositionEditorState, fallback: &str) -> String {
    editor
        .notice
        .clone()
        .filter(|notice| !notice.trim().is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

fn action_error(editor: &mut CompositionEditorState, fallback: &str) -> String {
    editor
        .error
        .take()
        .filter(|error| !error.trim().is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{apply_timeline_action, apply_timeline_state};
    use crate::agent_runtime::contract::{TimelineLiveAction, WorkAreaCommand};
    use crate::editing_studio::{Composition, TextAlignment, TextClip, Workspace as StudioWorkspace};

    fn studio_with_two_text_clips() -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project-a", "Montage");
        composition.text_clips.push(TextClip {
            clip_id: "text-1".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Un".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        composition.text_clips.push(TextClip {
            clip_id: "text-2".into(),
            track_id: "track-1".into(),
            start_us: 3_000_000,
            duration_us: 2_000_000,
            text: "Deux".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        workspace.composition.active = Some(composition);
        workspace
    }

    #[test]
    fn timeline_state_updates_selection_flags_and_work_area_without_silencing_conflicts() {
        let mut workspace = studio_with_two_text_clips();
        assert!(
            apply_timeline_state(
                &mut workspace,
                Some("text-1"),
                Some(&["text-2".into()]),
                None,
                None,
                None,
                None,
            )
            .is_err()
        );

        apply_timeline_state(
            &mut workspace,
            Some("text-2"),
            Some(&["text-1".into(), "text-2".into()]),
            Some("track-1"),
            Some(false),
            Some(false),
            Some(&WorkAreaCommand::Set {
                in_us: 1_000_000,
                out_us: 3_000_000,
                track_ids: vec!["track-1".into()],
            }),
        )
        .unwrap();
        assert_eq!(workspace.composition.selected_clip_id.as_deref(), Some("text-2"));
        assert_eq!(workspace.composition.selected_clip_ids.len(), 2);
        assert_eq!(workspace.composition.selected_track_id.as_deref(), Some("track-1"));
        assert!(!workspace.composition.snap_enabled());
        assert!(!workspace.composition.main_track_magnet_enabled());
        assert_eq!(
            workspace
                .composition
                .work_area
                .as_ref()
                .and_then(|area| area.track_ids.as_ref()),
            Some(&vec!["track-1".to_owned()])
        );

        apply_timeline_state(
            &mut workspace,
            None,
            None,
            Some(""),
            Some(true),
            None,
            Some(&WorkAreaCommand::SetTracks { track_ids: vec![] }),
        )
        .unwrap();
        assert!(workspace.composition.selected_track_id.is_none());
        assert!(workspace.composition.snap_enabled());
        assert!(
            workspace
                .composition
                .work_area
                .as_ref()
                .is_some_and(|area| area.track_ids.is_none())
        );
    }

    #[test]
    fn timeline_live_actions_respect_preconditions_and_delegate_to_editor() {
        let mut workspace = studio_with_two_text_clips();
        assert!(apply_timeline_action(&mut workspace, TimelineLiveAction::Undo).is_err());

        apply_timeline_state(
            &mut workspace,
            Some("text-1"),
            Some(&["text-1".into(), "text-2".into()]),
            None,
            None,
            None,
            None,
        )
        .unwrap();
        apply_timeline_action(&mut workspace, TimelineLiveAction::GroupSelected).unwrap();
        assert_eq!(
            workspace.composition.active.as_ref().unwrap().linked_clip_groups.len(),
            1
        );

        apply_timeline_action(&mut workspace, TimelineLiveAction::Undo).unwrap();
        assert!(
            workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .linked_clip_groups
                .is_empty()
        );
        apply_timeline_action(&mut workspace, TimelineLiveAction::Redo).unwrap();
        assert_eq!(
            workspace.composition.active.as_ref().unwrap().linked_clip_groups.len(),
            1
        );

        apply_timeline_action(&mut workspace, TimelineLiveAction::Play).unwrap();
        assert!(workspace.is_playing);
        apply_timeline_action(&mut workspace, TimelineLiveAction::TogglePlay).unwrap();
        assert!(!workspace.is_playing);

        apply_timeline_action(&mut workspace, TimelineLiveAction::CopySelected).unwrap();
        apply_timeline_action(&mut workspace, TimelineLiveAction::DeleteSelected { ripple: false })
            .unwrap();
        assert!(workspace.composition.active.as_ref().unwrap().text_clips.is_empty());
        apply_timeline_action(&mut workspace, TimelineLiveAction::PasteAtPlayhead).unwrap();
        assert_eq!(
            workspace.composition.active.as_ref().unwrap().text_clips.len(),
            2
        );
    }

    #[test]
    fn timeline_transport_uses_fractional_frame_rate_and_clamps_to_duration() {
        let mut workspace = studio_with_two_text_clips();
        let composition = workspace.composition.active.as_mut().unwrap();
        composition.fps_num = 30_000;
        composition.fps_den = 1_001;
        let duration_us = composition.duration_us();
        workspace.composition.set_playhead_us(0);

        apply_timeline_action(&mut workspace, TimelineLiveAction::SeekStart).unwrap();
        apply_timeline_action(&mut workspace, TimelineLiveAction::StepFrames { frames: 1 })
            .unwrap();
        assert_eq!(workspace.composition.playhead_us, 33_367);
        apply_timeline_action(&mut workspace, TimelineLiveAction::StepSeconds { seconds: -0.5 })
            .unwrap();
        assert_eq!(workspace.composition.playhead_us, 0);
        apply_timeline_action(&mut workspace, TimelineLiveAction::SeekEnd).unwrap();
        assert_eq!(workspace.composition.playhead_us, duration_us);
        apply_timeline_action(&mut workspace, TimelineLiveAction::StepFrames { frames: 10_000 })
            .unwrap();
        assert_eq!(workspace.composition.playhead_us, duration_us);
        apply_timeline_action(&mut workspace, TimelineLiveAction::StepSeconds { seconds: 3600.0 })
            .unwrap();
        assert_eq!(workspace.composition.playhead_us, duration_us);

        let composition = workspace.composition.active.as_mut().unwrap();
        composition.fps_num = 24;
        composition.fps_den = 1;
        composition.text_clips.clear();
        composition.text_clips.push(TextClip {
            clip_id: "unaligned".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 100_000,
            text: "Court".into(),
            font_size_px: 36.0,
            color_hex: "#FFFFFF".into(),
            alignment: TextAlignment::Center,
            x_percent: 50.0,
            y_percent: 50.0,
            bold: false,
            box_style: None,
        });
        apply_timeline_action(&mut workspace, TimelineLiveAction::SeekEnd).unwrap();
        assert_eq!(workspace.composition.playhead_us, 100_000);
    }
}
