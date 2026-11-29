use super::super::editing_studio_theme::TEXT_MUTED;
use super::super::editing_studio_timeline_chassis::{
    UnifiedToolbarConfig, UnifiedToolbarEvent, draw_unified_toolbar,
};
use super::{ScriptVisualsUiState, egui, mark_dirty, push_undo_snapshot, redo_document, undo_document};
use crate::editing_studio::{ScriptVisualDocument, Workspace as StudioWorkspace};

const MIN_SCALE: f32 = 0.01;
const MAX_SCALE: f32 = 360.0;
pub(super) const DEFAULT_SCALE: f32 = 72.0;

pub(super) fn zoom_percent_tooltip(scale: f32) -> String {
    format!("Zoom timeline · {:.0}%", (scale / DEFAULT_SCALE) * 100.0)
}

fn anchored_zoom_scroll(
    current_scroll_x: f32,
    canvas_width: f32,
    playhead_us: i64,
    old_scale: f32,
    new_scale: f32,
) -> f32 {
    let old_scale = old_scale.max(MIN_SCALE) as f64;
    let new_scale = new_scale.max(MIN_SCALE) as f64;
    let playhead_px = (playhead_us.max(0) as f64 / 1_000_000.0) * old_scale;
    let current = current_scroll_x.max(0.0) as f64;
    let visible_width = canvas_width.max(1.0) as f64;
    let (anchor_sec, viewport_offset) =
        if playhead_px >= current && playhead_px <= current + visible_width {
            (playhead_us.max(0) as f64 / 1_000_000.0, playhead_px - current)
        } else {
            let center_offset = visible_width * 0.5;
            ((current + center_offset) / old_scale, center_offset)
        };
    (anchor_sec * new_scale - viewport_offset).max(0.0) as f32
}

pub(super) fn draw_timeline_toolbar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    timeline_end_us: i64,
    canvas_width: f32,
) {
    let playhead_us = workspace.composition.playhead_us.max(0);
    let comp_selected = workspace.composition.selected_clip_id.is_some();
    let can_split_placement = !state.research_track_locked
        && state.selected_placement_id.as_ref().is_some_and(|id| {
            document
                .placements
                .iter()
                .find(|placement| &placement.placement_id == id)
                .is_some_and(|placement| {
                    playhead_us > placement.start_us && playhead_us < placement.end_us
                })
        });
    let can_split = if comp_selected {
        workspace.composition.can_split_selected()
    } else {
        can_split_placement
    };
    let can_delete_comp = workspace.composition.can_delete_selected();
    let can_delete_placement = !state.research_track_locked && state.selected_placement_id.is_some();
    let can_delete = if comp_selected {
        can_delete_comp
    } else {
        can_delete_placement
    };
    let can_undo = workspace.composition.can_undo() || !state.undo_stack.is_empty();
    let can_redo = workspace.composition.can_redo() || !state.redo_stack.is_empty();
    let snap_enabled = state.timeline_snapping;
    let link_pending = workspace.composition.link_pending();
    let linked_selection = workspace.composition.selected_clip_is_linked();
    let fit_scale = ((canvas_width - 20.0).max(40.0)
        / (timeline_end_us.max(10_000_000) as f32 / 1_000_000.0))
        .clamp(MIN_SCALE, MAX_SCALE);
    let slider_min = (fit_scale * 0.5)
        .min(state.timeline_pixels_per_second)
        .clamp(MIN_SCALE, 1.0);

    let config = UnifiedToolbarConfig {
        id_prefix: "script-visuals-timeline",
        show_add_chronology: true,
        pointer_active: state.timeline_drag.is_none()
            && state.script_drag.is_none()
            && !workspace.composition.timeline_drag_active()
            && !link_pending,
        pointer_tooltip: "Outil Sélection actif",
        can_undo,
        can_redo,
        can_split,
        split_tooltip: "Couper l’élément sélectionné au curseur (Ctrl+B)",
        can_delete_side: comp_selected && workspace.composition.can_delete_selected_side(),
        delete_left_tooltip: "Supprimer à gauche du curseur",
        delete_right_tooltip: "Supprimer à droite du curseur",
        can_delete,
        delete_tooltip: "Supprimer l’élément sélectionné (Suppr)",
        can_add_marker: workspace.composition.can_add_timeline_marker(),
        can_ripple_delete: comp_selected && can_delete_comp,
        snap_enabled,
        snap_tooltip: if snap_enabled {
            "Aimantation activée · alignement à la grille et aux repères"
        } else {
            "Activer l’aimantation sur la grille et les repères"
        },
        main_track_magnet_available: workspace.composition.active.is_some(),
        main_track_magnet_enabled: workspace.composition.main_track_magnet_enabled(),
        main_track_magnet_tooltip: if workspace.composition.main_track_magnet_enabled() {
            "Aimant de raccord activé"
        } else {
            "Activer l’aimant de raccord"
        },
        link_enabled: comp_selected && workspace.composition.can_toggle_link_selected(),
        link_active: link_pending || linked_selection,
        link_tooltip: if linked_selection {
            "Dissocier les clips liés"
        } else {
            "Lier les clips sélectionnés"
        },
        mic_enabled: false,
        mic_capturing: false,
        mic_tooltip: "Enregistrement disponible dans Montage vidéo / Audio",
        zoom_enabled: true,
        zoom_value: state.timeline_pixels_per_second,
        zoom_min: slider_min,
        zoom_max: MAX_SCALE,
        can_fit: true,
        fit_tooltip: "Ajuster toute la durée à l’écran",
        zoom_tooltip: zoom_percent_tooltip(state.timeline_pixels_per_second),
    };

    let chronology_summary = match workspace.composition.active.as_ref() {
        Some(active) => {
            let name = workspace
                .composition
                .chronology_display_name(&active.composition_id);
            let visual_count = active.video_clips.len() + active.image_clips.len();
            if visual_count == 0 {
                format!("Montage · {name} · Vide (0 clip visuel)")
            } else {
                format!(
                    "Montage · {name} · {visual_count} clip(s) sur cet onglet · {} piste(s)",
                    active.tracks.len()
                )
            }
        }
        None => "Montage · Aucune chronologie active".to_owned(),
    };

    let events = draw_unified_toolbar(
        ui,
        workspace,
        &mut (),
        &config,
        |ui, _, _| {
            ui.label(egui::RichText::new(&chronology_summary).small().color(TEXT_MUTED()));
            ui.separator();
            super::render_global_transfer_controls(ui, state, document, ctx);
        },
        |_, _, _| {},
    );

    for event in events {
        match event {
            UnifiedToolbarEvent::Pointer => {
                state.timeline_drag = None;
                state.script_drag = None;
                workspace.composition.cancel_pending_link();
            }
            UnifiedToolbarEvent::Undo => {
                let prefer_comp = comp_selected
                    || (state.undo_stack.is_empty() && workspace.composition.can_undo());
                if prefer_comp && workspace.composition.can_undo() {
                    workspace.composition.undo();
                    ctx.request_repaint();
                } else if undo_document(state, document) {
                    ctx.request_repaint();
                } else if workspace.composition.can_undo() {
                    workspace.composition.undo();
                    ctx.request_repaint();
                }
            }
            UnifiedToolbarEvent::Redo => {
                let prefer_comp = comp_selected
                    || (state.redo_stack.is_empty() && workspace.composition.can_redo());
                if prefer_comp && workspace.composition.can_redo() {
                    workspace.composition.redo();
                    ctx.request_repaint();
                } else if redo_document(state, document) {
                    ctx.request_repaint();
                } else if workspace.composition.can_redo() {
                    workspace.composition.redo();
                    ctx.request_repaint();
                }
            }
            UnifiedToolbarEvent::Split => {
                if comp_selected {
                    workspace.composition.split_selected();
                } else if !state.research_track_locked {
                    split_selected_placement(document, state, playhead_us);
                }
            }
            UnifiedToolbarEvent::DeleteLeft => {
                if comp_selected {
                    workspace.composition.delete_left_of_playhead();
                }
            }
            UnifiedToolbarEvent::DeleteRight => {
                if comp_selected {
                    workspace.composition.delete_right_of_playhead();
                }
            }
            UnifiedToolbarEvent::Delete => {
                if comp_selected {
                    workspace.composition.remove_selected();
                } else if !state.research_track_locked {
                    delete_selected_placement(document, state);
                }
            }
            UnifiedToolbarEvent::RippleDelete => {
                if comp_selected {
                    workspace.composition.remove_selected_with_ripple(true);
                }
            }
            UnifiedToolbarEvent::AddMarker => {
                workspace.composition.add_timeline_marker();
            }
            UnifiedToolbarEvent::ToggleSnap => {
                state.timeline_snapping = !state.timeline_snapping;
                workspace.composition.set_snap_enabled(state.timeline_snapping);
                ctx.request_repaint();
            }
            UnifiedToolbarEvent::ToggleMainTrackMagnet => {
                workspace.composition.toggle_main_track_magnet();
            }
            UnifiedToolbarEvent::ToggleLink => {
                if comp_selected {
                    workspace.composition.toggle_link_selected();
                }
            }
            UnifiedToolbarEvent::ZoomOut => {
                let old_scale = state.timeline_pixels_per_second;
                let new_scale = (old_scale / 1.25).clamp(MIN_SCALE, MAX_SCALE);
                if (new_scale - old_scale).abs() > f32::EPSILON {
                    state.timeline_scroll_offset_override = Some(anchored_zoom_scroll(
                        state.timeline_last_scroll_x,
                        canvas_width,
                        playhead_us,
                        old_scale,
                        new_scale,
                    ));
                    state.timeline_pixels_per_second = new_scale;
                    ctx.request_repaint();
                }
            }
            UnifiedToolbarEvent::ZoomIn => {
                let old_scale = state.timeline_pixels_per_second;
                let new_scale = (old_scale * 1.25).clamp(MIN_SCALE, MAX_SCALE);
                if (new_scale - old_scale).abs() > f32::EPSILON {
                    state.timeline_scroll_offset_override = Some(anchored_zoom_scroll(
                        state.timeline_last_scroll_x,
                        canvas_width,
                        playhead_us,
                        old_scale,
                        new_scale,
                    ));
                    state.timeline_pixels_per_second = new_scale;
                    ctx.request_repaint();
                }
            }
            UnifiedToolbarEvent::ZoomSet(next) => {
                let old_scale = state.timeline_pixels_per_second;
                let new_scale = next.clamp(MIN_SCALE, MAX_SCALE);
                if (new_scale - old_scale).abs() > f32::EPSILON {
                    state.timeline_scroll_offset_override = Some(anchored_zoom_scroll(
                        state.timeline_last_scroll_x,
                        canvas_width,
                        playhead_us,
                        old_scale,
                        new_scale,
                    ));
                    state.timeline_pixels_per_second = new_scale;
                    ctx.request_repaint();
                }
            }
            UnifiedToolbarEvent::Fit => {
                state.timeline_pixels_per_second = fit_scale;
                state.timeline_scroll_offset_override = Some(0.0);
                ctx.request_repaint();
            }
            UnifiedToolbarEvent::ToggleMic => {}
        }
    }
}

pub(super) fn delete_selected_placement(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
) -> bool {
    let Some(id) = state.selected_placement_id.clone() else {
        return false;
    };
    if !document.placements.iter().any(|p| p.placement_id == id) {
        state.selected_placement_id = None;
        return false;
    }
    push_undo_snapshot(state, document);
    document.placements.retain(|p| p.placement_id != id);
    state.selected_placement_id = None;
    state.selected_candidate_id = None;
    mark_dirty(state);
    true
}

pub(super) fn split_selected_placement(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    playhead_us: i64,
) -> bool {
    let Some(id) = state.selected_placement_id.clone() else {
        return false;
    };
    let Some(idx) = document.placements.iter().position(|p| p.placement_id == id) else {
        return false;
    };
    let placement = document.placements[idx].clone();
    if playhead_us <= placement.start_us || playhead_us >= placement.end_us {
        return false;
    }
    push_undo_snapshot(state, document);
    let first_end = playhead_us;
    let first_duration = first_end - placement.start_us;
    let source_split = placement.source_in_us + first_duration;
    document.placements[idx].end_us = first_end;
    let mut second = placement.clone();
    second.placement_id = uuid::Uuid::new_v4().to_string();
    second.start_us = first_end;
    second.end_us = placement.end_us;
    second.source_in_us = source_split;
    document.placements.push(second);
    state.selected_placement_id = Some(document.placements.last().unwrap().placement_id.clone());
    mark_dirty(state);
    true
}
