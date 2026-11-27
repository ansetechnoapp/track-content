use super::{TrackContentApp, app_state::EditingStudioView};
use crate::agent_runtime::contract::{
    StudioComparisonReview, StudioComparisonTransport, StudioDesignReview, StudioReviewOperation,
    StudioVideoReview, StudioVideoTransport,
};
use crate::editing_studio::{DesignAnchor, DesignAnchorTool};
use eframe::egui;

pub(super) fn apply(
    app: &mut TrackContentApp,
    ctx: &egui::Context,
    project_id: &str,
    review: &StudioReviewOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let workspace = &mut app.workspaces.editing_studio;
    match review {
        StudioReviewOperation::Comparison(control) => {
            apply_comparison(workspace, &mut app.workspaces.editing_studio_ui, ctx, control)?;
            app.workspaces.editing_studio_ui.design_board_open = false;
            workspace.set_design_board_mode(false);
            workspace.set_design_center_mode(false);
            super::editing_studio_editor_ui::select_studio_view(
                &mut app.workspaces.editing_studio_ui,
                EditingStudioView::ReferenceComparison,
            );
        }
        StudioReviewOperation::Video(control) => {
            apply_video(workspace, control)?;
            app.workspaces.editing_studio_ui.design_board_open = false;
            workspace.set_design_board_mode(false);
            workspace.set_design_center_mode(false);
            super::editing_studio_editor_ui::select_studio_view(
                &mut app.workspaces.editing_studio_ui,
                EditingStudioView::VideoReview,
            );
        }
        StudioReviewOperation::Design(control) => {
            apply_design(workspace, ctx, control)?;
            app.workspaces.editing_studio_ui.design_board_open = false;
            workspace.set_design_board_mode(false);
            workspace.set_design_center_mode(true);
            super::editing_studio_editor_ui::select_studio_view(
                &mut app.workspaces.editing_studio_ui,
                EditingStudioView::FrameReview,
            );
            workspace.refresh_design(true);
        }
    }
    app.open_or_focus_tab(super::WorkspaceTab::for_screen(super::Screen::EditingStudio));
    Ok(())
}

fn apply_comparison(
    workspace: &mut crate::editing_studio::Workspace,
    editor_ui: &mut crate::app::app_state::EditingStudioUiState,
    ctx: &egui::Context,
    control: &StudioComparisonReview,
) -> Result<(), String> {
    let effective_visible_count = control
        .visible_count
        .map(usize::from)
        .unwrap_or(workspace.reference_players.visible_count);
    if let Some(Some(focused)) = control.focused_slot
        && usize::from(focused) > effective_visible_count
    {
        return Err("focused_slot doit viser un slot visible.".into());
    }
    let effective_focused_slot = match control.focused_slot {
        Some(focused) => focused.map(|slot| usize::from(slot - 1)),
        None => workspace
            .reference_players
            .focused_slot
            .filter(|index| *index < effective_visible_count),
    };
    let selected_slot = control
        .slot
        .map(|slot| {
            let index = usize::from(slot - 1);
            let target = workspace
                .reference_players
                .slots
                .get(index)
                .ok_or("Le slot de comparaison demandé n’existe pas.")?;
            let _ = target;
            Ok::<usize, String>(index)
        })
        .transpose()?;
    let selected_will_have_source = selected_slot.map(|index| {
        if control.clear_slot == Some(true) {
            false
        } else if control.source_id.is_some() {
            true
        } else {
            workspace.reference_players.slots[index].source.is_some()
        }
    });
    if let Some(index) = selected_slot {
        // Pre-validate every slot-scoped precondition before mutating grid, focus or player state.
        if let Some(source_id) = control.source_id.as_deref()
            && !workspace
                .reference_players
                .catalog
                .iter()
                .any(|candidate| candidate.id == source_id)
        {
            return Err("La source de référence demandée n’existe pas dans le catalogue.".into());
        }
        let will_have_source = selected_will_have_source.unwrap_or(false);
        let requires_loaded_source = control.linked == Some(true)
            || control.solo_audio.is_some()
            || control.seek_us.is_some()
            || control.loop_in_us.is_some()
            || control.loop_out_us.is_some()
            || control.loop_enabled.is_some();
        if requires_loaded_source && !will_have_source {
            return Err("Charge une vidéo de référence dans ce slot avant d’agir dessus.".into());
        }
        if control.loop_enabled == Some(true) {
            let slot = &workspace.reference_players.slots[index];
            let reset_existing_bounds =
                control.source_id.is_some() || control.clear_slot == Some(true);
            let future_in = match control.loop_in_us {
                Some(value) => value,
                None if reset_existing_bounds => None,
                None => slot.loop_in_us,
            };
            let future_out = match control.loop_out_us {
                Some(value) => value,
                None if reset_existing_bounds => None,
                None => slot.loop_out_us,
            };
            if !matches!((future_in, future_out), (Some(start), Some(end)) if end > start) {
                return Err("Le passage repéré exige un début et une fin ordonnés.".into());
            }
        }
    }
    if control.montage_linked == Some(true) && workspace.composition.active.is_none() {
        return Err("Aucune composition active à lier.".into());
    }
    if matches!(
        control.transport,
        Some(StudioComparisonTransport::PlayPause | StudioComparisonTransport::Step)
    ) && !comparison_would_have_armed_target(
        &workspace.reference_players,
        effective_visible_count,
        effective_focused_slot,
        selected_slot,
        selected_will_have_source,
        control.linked,
        control.montage_linked,
    ) {
        return Err("Lie au moins une référence ou le montage avant le transport.".into());
    }

    // Reflect the visible grid and focus before touching any player.
    let mut audio_dirty = control.mute_montage_on_example_audio.is_some();
    if let Some(count) = control.visible_count {
        workspace
            .reference_players
            .set_visible_count(usize::from(count));
        audio_dirty = true;
    }
    if let Some(focused) = control.focused_slot {
        workspace
            .reference_players
            .set_focused_slot(focused.map(|slot| usize::from(slot - 1)));
        audio_dirty = true;
    }
    if let Some(mute) = control.mute_montage_on_example_audio {
        editor_ui.reference_comparison.mute_montage_on_example_audio = mute;
    }
    if let Some(index) = selected_slot {
        if control.clear_slot == Some(true) {
            workspace.reference_players.clear_slot(index)?;
            audio_dirty = true;
        }
        if let Some(source_id) = control.source_id.as_deref() {
            workspace
                .reference_players
                .set_slot_source_by_id(index, source_id)?;
            audio_dirty = true;
        }
        if let Some(solo) = control.solo_audio {
            let desired_muted = !solo;
            if workspace.reference_players.slots[index].muted != desired_muted {
                workspace.reference_players.toggle_slot_audio_solo(index);
            }
            audio_dirty = true;
        }
        if let Some(seek_us) = control.seek_us {
            workspace.reference_players.seek_slot(index, seek_us)?;
        }
        if let Some(loop_in) = control.loop_in_us {
            workspace.reference_players.set_slot_loop_in(index, loop_in)?;
        }
        if let Some(loop_out) = control.loop_out_us {
            workspace.reference_players.set_slot_loop_out(index, loop_out)?;
        }
        if let Some(enabled) = control.loop_enabled {
            workspace
                .reference_players
                .set_slot_loop_enabled(index, enabled)?;
        }
    }
    if audio_dirty {
        workspace.reference_players.apply_audio_state(
            &mut workspace.player,
            editor_ui.reference_comparison.mute_montage_on_example_audio,
        );
    }
    if control.refresh_catalog == Some(true) {
        workspace.reference_players.refresh_catalog();
    }
    if control.refresh_catalog == Some(true) || selected_slot.is_some() {
        let assets = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| composition.assets.clone())
            .unwrap_or_default();
        let project_id = workspace.project_id.clone();
        workspace
            .reference_players
            .ensure_catalog_loaded(&project_id, &assets, ctx);
    }
    if let Some(index) = selected_slot
        && let Some(linked) = control.linked
    {
        workspace.reference_players.slots[index].armed_for_group = linked;
    }
    if let Some(linked) = control.montage_linked {
        workspace.reference_players.montage_armed = linked;
    }
    if let Some(transport) = control.transport {
        let mut montage_playing = workspace.player.is_playing();
        match transport {
            StudioComparisonTransport::PlayPause => workspace
                .reference_players
                .play_pause_armed(&mut workspace.player, &mut montage_playing),
            StudioComparisonTransport::Pause => workspace
                .reference_players
                .pause_all(&mut workspace.player, &mut montage_playing),
            StudioComparisonTransport::Step => {
                let delta = control.step_frames.expect("validated step frames");
                let composition = workspace.composition.active.clone();
                let initial = workspace.composition.playhead_us;
                let mut stepped = initial;
                workspace
                    .reference_players
                    .step_armed_frames(delta, composition.as_ref(), |delta_us| {
                        stepped = initial.saturating_add(delta_us).max(0);
                    });
                if workspace.reference_players.montage_armed && stepped != initial {
                    workspace.composition.set_playhead_us(stepped);
                    let _ = workspace
                        .player
                        .command("seek", Some(stepped as f64 / 1_000_000.0));
                }
            }
        }
    }
    Ok(())
}

fn comparison_would_have_armed_target(
    players: &crate::editing_studio::ReferencePlayersState,
    effective_visible_count: usize,
    effective_focused_slot: Option<usize>,
    selected_slot: Option<usize>,
    selected_will_have_source: Option<bool>,
    linked: Option<bool>,
    montage_linked: Option<bool>,
) -> bool {
    montage_linked.unwrap_or(players.montage_armed)
        || players
            .slots
            .iter()
            .take(effective_visible_count)
            .filter(|slot| effective_focused_slot.is_none_or(|index| slot.slot_index == index))
            .any(|slot| {
                let is_selected = Some(slot.slot_index) == selected_slot;
                let has_source = if is_selected {
                    selected_will_have_source.unwrap_or(slot.source.is_some())
                } else {
                    slot.source.is_some()
                };
                let cleared = is_selected && selected_will_have_source == Some(false);
                let armed = if is_selected {
                    if cleared {
                        false
                    } else {
                        linked.unwrap_or(slot.armed_for_group)
                    }
                } else {
                    slot.armed_for_group
                };
                armed && has_source
            })
}

fn apply_video(
    workspace: &mut crate::editing_studio::Workspace,
    control: &StudioVideoReview,
) -> Result<(), String> {
    if control.transport.is_some()
        && control
            .render_id
            .as_deref()
            .is_some_and(|render_id| workspace.render_id != render_id)
    {
        return Err("Sélectionne d’abord le rendu dans une commande séparée avant son transport.".into());
    }
    let seeks_frame_index = matches!(
        control.transport,
        Some(StudioVideoTransport::Step | StudioVideoTransport::First | StudioVideoTransport::Last)
    );
    if seeks_frame_index {
        if control
            .version_id
            .as_deref()
            .is_some_and(|version_id| workspace.version_id != version_id)
        {
            return Err(
                "Sélectionne d’abord la version vidéo et attends son index d’images avant de naviguer image par image."
                    .into(),
            );
        }
        if workspace
            .frame_index
            .as_ref()
            .is_none_or(|index| index.points.is_empty())
        {
            return Err("L’index d’images de cette version vidéo n’est pas encore disponible.".into());
        }
    }
    if let Some(render_id) = &control.render_id
        && !workspace.select_render(render_id)
    {
        return Err("Rendu introuvable ou changement de rendu bloqué par une opération en cours.".into());
    }
    if let Some(version_id) = &control.version_id
        && !workspace.select_version(version_id)
    {
        return Err("Version introuvable ou changement de version bloqué par une opération en cours.".into());
    }
    if let Some(transport) = control.transport {
        if workspace.current_version().is_none() {
            return Err("Sélectionne d’abord une version vidéo.".into());
        }
        let action = match transport {
            StudioVideoTransport::PlayPause => super::editing_studio_render_ui::StudioAction::PlayPause,
            StudioVideoTransport::Pause => super::editing_studio_render_ui::StudioAction::PlayPause,
            StudioVideoTransport::Step => super::editing_studio_render_ui::StudioAction::Step(
                control.step_frames.expect("validated step frames"),
            ),
            StudioVideoTransport::First => super::editing_studio_render_ui::StudioAction::First,
            StudioVideoTransport::Last => super::editing_studio_render_ui::StudioAction::Last,
        };
        if transport == StudioVideoTransport::Pause {
            let _ = workspace.player.command("pause", None);
            workspace.is_playing = false;
        } else {
            super::editing_studio_render_ui::apply_studio_action(workspace, action);
        }
    }
    Ok(())
}

fn apply_design(
    workspace: &mut crate::editing_studio::Workspace,
    ctx: &egui::Context,
    control: &StudioDesignReview,
) -> Result<(), String> {
    if control.sync_composition == Some(true) && !workspace.composition_can_accept_sync(false) {
        return Err(
            "La synchronisation design exige un montage enregistré et sans import en cours.".into(),
        );
    }
    if let Some(revision_id) = &control.revision_id {
        workspace.select_design_review_revision(revision_id)?;
    }
    if let Some(compare) = control.compare {
        workspace.design.compare = compare;
    }
    if let Some([x, y]) = control.pan {
        workspace.design.pan = egui::Vec2::new(x, y);
    }
    if control.sync_composition == Some(true) {
        workspace.start_design_composition_sync(ctx, false);
    }
    if let Some(mode) = &control.anchor_mode {
        workspace.design.anchor_tool = match mode.as_str() {
            "none" => DesignAnchorTool::None,
            "general" => {
                workspace.design.anchor = DesignAnchor::General;
                DesignAnchorTool::None
            }
            "point" => DesignAnchorTool::Point,
            "region" => DesignAnchorTool::Region,
            _ => return Err("Mode d’ancrage design inconnu.".into()),
        };
    }
    if let Some(zoom) = control.zoom {
        workspace.design.zoom = zoom;
    }
    if control.fit == Some(true) {
        workspace.design.zoom = 1.0;
        workspace.design.pan = egui::Vec2::ZERO;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{ReferenceMediaCandidate, ReferenceMediaOrigin, Render, Workspace};
    use std::path::PathBuf;

    fn loaded_reference(workspace: &mut Workspace) {
        workspace.reference_players.slots[0].source = Some(ReferenceMediaCandidate {
            id: "reference-1".into(),
            label: "Référence".into(),
            path: PathBuf::from("reference.mp4"),
            sha256: "0".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 25,
            fps_den: 1,
            origin: ReferenceMediaOrigin::ProjectReferencesFolder,
        });
        workspace.reference_players.slots[0].armed_for_group = true;
    }

    #[test]
    fn comparison_rejects_transport_before_changing_linkage() {
        let mut workspace = Workspace::default();
        loaded_reference(&mut workspace);
        let mut editor_ui = crate::app::app_state::EditingStudioUiState::default();
        let error = apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &egui::Context::default(),
            &StudioComparisonReview {
                transport: Some(StudioComparisonTransport::PlayPause),
                slot: Some(1),
                linked: Some(false),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("avant le transport"));
        assert!(workspace.reference_players.slots[0].armed_for_group);
    }

    #[test]
    fn comparison_pause_remains_available_without_an_armed_target() {
        let mut workspace = Workspace::default();
        loaded_reference(&mut workspace);
        workspace.reference_players.slots[0].armed_for_group = false;
        workspace.reference_players.slots[0].playing = true;
        let mut editor_ui = crate::app::app_state::EditingStudioUiState::default();
        apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &egui::Context::default(),
            &StudioComparisonReview {
                transport: Some(StudioComparisonTransport::Pause),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!workspace.reference_players.slots[0].playing);
    }

    #[test]
    fn comparison_validates_montage_link_before_changing_slot_linkage() {
        let mut workspace = Workspace::default();
        loaded_reference(&mut workspace);
        let mut editor_ui = crate::app::app_state::EditingStudioUiState::default();
        let error = apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &egui::Context::default(),
            &StudioComparisonReview {
                slot: Some(1),
                linked: Some(false),
                montage_linked: Some(true),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("composition active"));
        assert!(workspace.reference_players.slots[0].armed_for_group);
    }

    #[test]
    fn video_rejects_render_switch_and_transport_before_mutating_selection() {
        let mut workspace = Workspace::default();
        workspace.render_id = "render-a".into();
        workspace.renders = vec![Render {
            render_id: "render-b".into(),
            project_id: "project-a".into(),
            name: "Rendu B".into(),
            created_at_ms: 0,
            latest_version: None,
            open_comment_count: 0,
        }];
        let error = apply_video(
            &mut workspace,
            &StudioVideoReview {
                transport: Some(StudioVideoTransport::First),
                step_frames: None,
                render_id: Some("render-b".into()),
                version_id: None,
            },
        )
        .unwrap_err();
        assert!(error.contains("commande séparée"));
        assert_eq!(workspace.render_id, "render-a");
    }

    #[test]
    fn video_rejects_frame_seek_without_index_or_when_switching_version() {
        let mut workspace = Workspace::default();
        workspace.version_id = "version-a".into();
        workspace.versions = vec![crate::editing_studio::Version {
            version_id: "version-b".into(),
            render_id: "render-a".into(),
            version_number: 2,
            previous_version_id: None,
            storage_path: "v2.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            frame_count: 25,
            fps_num: 25,
            fps_den: 1,
            time_base_num: 1,
            time_base_den: 1_000_000,
            codec: "h264".into(),
            origin: "agent".into(),
            artifact_id: None,
            correction_batch_id: None,
            created_at_ms: 0,
        }];
        let error = apply_video(
            &mut workspace,
            &StudioVideoReview {
                transport: Some(StudioVideoTransport::First),
                step_frames: None,
                render_id: None,
                version_id: Some("version-b".into()),
            },
        )
        .unwrap_err();
        assert!(error.contains("index d’images"));
        assert_eq!(workspace.version_id, "version-a");
    }

    #[test]
    fn comparison_rejects_out_of_range_focus_or_empty_slot_seek_atomically() {
        let mut workspace = Workspace::default();
        let mut editor_ui = crate::app::app_state::EditingStudioUiState::default();
        let ctx = egui::Context::default();
        workspace.reference_players.visible_count = 2;

        let error = apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &ctx,
            &StudioComparisonReview {
                focused_slot: Some(Some(3)),
                mute_montage_on_example_audio: Some(true),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("slot visible"));
        assert!(!editor_ui.reference_comparison.mute_montage_on_example_audio);

        let error = apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &ctx,
            &StudioComparisonReview {
                visible_count: Some(4),
                slot: Some(2),
                seek_us: Some(100_000),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("Charge une vidéo"));
        assert_eq!(workspace.reference_players.visible_count, 2);
    }

    #[test]
    fn comparison_replacing_source_resets_loop_and_applies_audio_state() {
        let mut workspace = Workspace::default();
        let mut editor_ui = crate::app::app_state::EditingStudioUiState::default();
        let ctx = egui::Context::default();
        loaded_reference(&mut workspace);
        workspace.reference_players.slots[0].loop_in_us = Some(0);
        workspace.reference_players.slots[0].loop_out_us = Some(500_000);
        let second = ReferenceMediaCandidate {
            id: "reference-2".into(),
            label: "Référence 2".into(),
            path: PathBuf::from("reference2.mp4"),
            sha256: "1".repeat(64),
            duration_us: 1_000_000,
            width: 1920,
            height: 1080,
            fps_num: 25,
            fps_den: 1,
            origin: ReferenceMediaOrigin::ProjectReferencesFolder,
        };
        workspace.reference_players.catalog.push(second);

        // Replacing source clears old loop bounds, so loop_enabled=true without new bounds fails atomically.
        let error = apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &ctx,
            &StudioComparisonReview {
                slot: Some(1),
                source_id: Some("reference-2".into()),
                loop_enabled: Some(true),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(error.contains("ordonnés"));
        assert_eq!(
            workspace.reference_players.slots[0]
                .source
                .as_ref()
                .map(|s| s.id.as_str()),
            Some("reference-1")
        );

        // Valid replacement + mute_montage_on_example_audio updates montage mute immediately.
        workspace.reference_players.slots[0].muted = false;
        apply_comparison(
            &mut workspace,
            &mut editor_ui,
            &ctx,
            &StudioComparisonReview {
                slot: Some(1),
                source_id: Some("reference-2".into()),
                mute_montage_on_example_audio: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(editor_ui.reference_comparison.mute_montage_on_example_audio);
        assert!(workspace.player.listen_muted());
    }
}
