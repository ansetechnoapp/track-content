use std::{
    hash::{DefaultHasher, Hash, Hasher},
    time::Duration,
};

use unicode_segmentation::UnicodeSegmentation;

use super::{
    agent_context_share::{
        ContinuationAvailabilityKey, ShareSurface, composition_instant_payload,
        continue_cuts_availability, continue_cuts_payload, selection_payload, share_button,
        share_mode_icon_button,
    },
    app_state::{
        EditingStudioCompactCompositionPane, EditingStudioCompositionPanel, EditingStudioUiState,
        EditingStudioView,
    },
    editing_studio_render_ui::format_timestamp,
    editing_studio_timeline_cursor::{
        TimelineClipHitTest, TimelineCursorContext, TimelineHoverZone, paint_clip_trim_feedback,
        paint_drag_delta_badge, paint_ruler_scrub_indicator, resolve_clip_cursor,
    },
    egui, panel_resize,
};
use crate::editing_studio::{
    AnimationProperty, AudioClipKind, ClipMaskShape, ClipVisualVariation, Composition,
    CompositionAssetKind, CompositionBlendMode, CompositionClipEffectKind, CompositionClipMask,
    CompositionEditorState, CompositionTrack, KeyframeInterpolation, TimelineDragMode,
    TimelineEdit, Workspace as StudioWorkspace, evaluate_property, frame_to_us,
    max_keyframe_frame, prune_keyframes_for_clip, timeline_share_target_label, us_to_frame,
};

#[path = "editing_studio_composition_ui/animation.rs"]
mod animation;
#[path = "editing_studio_composition_ui/chronology_tabs.rs"]
pub(super) mod chronology_tabs;
#[path = "editing_studio_composition_ui/clip_context_menu.rs"]
pub(super) mod clip_context_menu;
#[path = "editing_studio_composition_ui/flat_ui.rs"]
mod flat_ui;
#[path = "editing_studio_composition_ui/format_controls.rs"]
pub(super) mod format_controls;
#[path = "editing_studio_composition_ui/graphic_inspector.rs"]
mod graphic_inspector;
#[path = "editing_studio_composition_ui/media_assets.rs"]
mod media_assets;
#[path = "editing_studio_composition_ui/panel_menu.rs"]
mod panel_menu;
#[path = "editing_studio_composition_ui/share_selection.rs"]
mod share_selection;
#[path = "editing_studio_composition_ui/text_inspector.rs"]
mod text_inspector;
#[path = "editing_studio_composition_ui/track_controls.rs"]
pub(super) mod track_controls;
#[path = "editing_studio_composition_ui/work_area.rs"]
mod work_area;

// Le rendu des lignes de menu est partagé avec l’onglet Audio, qui affiche le même contrat.
pub(crate) use clip_context_menu::{begin_clip_menu, menu_row};

use super::editing_studio_theme::*;

pub(super) fn inspector_visual_framing_selector(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
) {
    ui.push_id("inspector-visual-framing-selector", |ui| {
        format_controls::preview_video_fit_selector(ui, workspace, true);
    });
}

#[cfg(windows)]
const MONTAGE_VIDEO_HEADER_FLUID_MIN_WIDTH: f32 = 1440.0;
const MONTAGE_COMPACT_PANE_BREAKPOINT: f32 = 980.0;

const TIMELINE_RESIZE_GRIP_WIDTH: f32 = 12.0;
const SEQUENCE_CLIP_DRAG_CANCELLED_ID: &str = "studio-sequence-clip-drag-cancelled";
const SEQUENCE_TIMELINE_TRIM_DRAG_ID: &str = "studio-sequence-timeline-trim-drag";
const SEQUENCER_BOUNDARY_DRAG_ID: &str = "studio-sequencer-boundary-drag";

#[derive(Clone, Default)]
struct SequencerBoundaryDrag {
    instance_id: String,
    left_slot_id: String,
    right_slot_id: String,
    boundary_us: i64,
}

#[derive(Clone)]
struct ImageSequencerDropTarget {
    instance_id: String,
    slot_id: String,
    slot_index: usize,
    start_us: i64,
    end_us: i64,
}

fn image_sequencer_drop_target(
    composition: &Composition,
    track_id: &str,
    time_us: i64,
) -> Option<ImageSequencerDropTarget> {
    let instance = composition.image_sequencers.iter().find(|instance| {
        instance.track_id == track_id
            && time_us >= instance.start_us
            && time_us < instance.start_us.saturating_add(instance.duration_us)
    })?;
    let mut slot_start_us = instance.start_us;
    for (slot_index, slot) in instance.slots.iter().enumerate() {
        let slot_end_us = slot_start_us.saturating_add(slot.duration_us);
        if time_us >= slot_start_us && time_us < slot_end_us {
            return Some(ImageSequencerDropTarget {
                instance_id: instance.instance_id.clone(),
                slot_id: slot.slot_id.clone(),
                slot_index,
                start_us: slot_start_us,
                end_us: slot_end_us,
            });
        }
        slot_start_us = slot_end_us;
    }
    None
}

fn sequencer_boundary_drag_id(clip_id: &str) -> egui::Id {
    egui::Id::new((SEQUENCER_BOUNDARY_DRAG_ID, clip_id))
}

fn sequencer_boundary_at_pointer(
    instance: &crate::editing_studio::image_sequencer::ImageSequencerInstance,
    pointer_x: f32,
    timeline_left: f32,
    visible_start: f64,
    px_per_second: f64,
) -> Option<SequencerBoundaryDrag> {
    if instance.slots.len() < 2 || px_per_second <= 0.0 {
        return None;
    }

    let mut boundary_us = instance.start_us;
    for pair in instance.slots.windows(2) {
        boundary_us = boundary_us.saturating_add(pair[0].duration_us);
        let boundary_x = timeline_left
            + ((boundary_us as f64 / 1_000_000.0 - visible_start) * px_per_second) as f32;
        if (pointer_x - boundary_x).abs() <= 9.0 {
            return Some(SequencerBoundaryDrag {
                instance_id: instance.instance_id.clone(),
                left_slot_id: pair[0].slot_id.clone(),
                right_slot_id: pair[1].slot_id.clone(),
                boundary_us,
            });
        }
    }
    None
}

fn timeline_narrative_clip_drag_active(
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    share_mode: bool,
    ab_mode: bool,
) -> bool {
    let drag_cancelled = ctx.data(|data| {
        data.get_temp::<bool>(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID))
            .unwrap_or(false)
    });
    !share_mode
        && !ab_mode
        && !drag_cancelled
        && !workspace.composition.read_only()
        && ctx.dragged_id().is_some_and(|dragged_id| {
            let Some(clip_id) = workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| {
                    composition
                        .sequences
                        .iter()
                        .flat_map(|sequence| sequence.clip_ids.iter())
                        .find(|clip_id| {
                            dragged_id
                                == egui::Id::new(("studio-composition-clip", clip_id.as_str()))
                        })
                })
            else {
                return false;
            };
            let mode_id = egui::Id::new(("studio-sequence-drag-mode", clip_id.as_str()));
            ctx.data(|data| {
                matches!(
                    data.get_temp::<TimelineDragMode>(mode_id),
                    Some(TimelineDragMode::Move)
                )
            })
        })
}

fn composition_asset_path_label(path: &str) -> String {
    let stored_path = std::path::Path::new(path);
    let file_name = stored_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(path);
    format!("Chemin : {file_name}")
}

type TimelineTrack = CompositionTrack;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SequenceClipDragPayload {
    sequence_id: String,
    clip_id: String,
    timeline_grab_offset_us: Option<i64>,
}

#[derive(Clone)]
struct SequenceTimelineTrimDrag {
    sequence_id: String,
    clip_id: String,
    mode: TimelineDragMode,
    press_origin_x: f32,
}

fn sequence_drop_index_at(
    composition: &Composition,
    sequence_id: &str,
    clip_id: &str,
    requested_center_us: i64,
) -> Option<usize> {
    let sequence = composition
        .sequences
        .iter()
        .find(|sequence| sequence.sequence_id == sequence_id)?;
    sequence
        .clip_ids
        .iter()
        .any(|member| member.as_str() == clip_id)
        .then(|| {
            sequence
                .clip_ids
                .iter()
                .filter(|member| member.as_str() != clip_id)
                .filter_map(|member| {
                    composition
                        .clip_timing_on_track(member)
                        .map(|(start_us, duration_us, _)| start_us.saturating_add(duration_us / 2))
                })
                .filter(|center_us| requested_center_us > *center_us)
                .count()
        })
}

fn sequence_drop_index_near_member(
    members: &[String],
    clip_id: &str,
    target_clip_id: &str,
    after_target: bool,
) -> Option<usize> {
    let source_index = members
        .iter()
        .position(|member| member.as_str() == clip_id)?;
    let target_index = members
        .iter()
        .position(|member| member.as_str() == target_clip_id)?;
    let insertion_index = target_index + usize::from(after_target);
    let insertion_index = if source_index < insertion_index {
        insertion_index.saturating_sub(1)
    } else {
        insertion_index
    };
    Some(insertion_index.min(members.len().saturating_sub(1)))
}

fn sequence_drop_index_at_member(members: &[String], clip_id: &str) -> Option<usize> {
    members.iter().position(|member| member.as_str() == clip_id)
}

fn timeline_pointer_time_us(
    pointer_x: f32,
    timeline_left: f32,
    timeline_start_seconds: f64,
    px_per_second: f64,
) -> i64 {
    ((timeline_start_seconds + (pointer_x - timeline_left) as f64 / px_per_second.max(0.1))
        * 1_000_000.0)
        .round() as i64
}

fn sequence_drop_plan(
    composition: &Composition,
    sequence_id: &str,
    clip_id: &str,
    requested_start_us: i64,
    requested_center_us: Option<i64>,
) -> Option<(usize, Option<i64>)> {
    let sequence = composition
        .sequences
        .iter()
        .find(|sequence| sequence.sequence_id == sequence_id)?;
    let current_index = sequence_drop_index_at_member(&sequence.clip_ids, clip_id)?;
    let (current_start_us, duration_us, _) = composition.clip_timing_on_track(clip_id)?;
    let (first_start_us, _, _) = composition.clip_timing_on_track(sequence.clip_ids.first()?)?;
    let (last_start_us, last_duration_us, _) =
        composition.clip_timing_on_track(sequence.clip_ids.last()?)?;
    let requested_start_us = requested_start_us.max(0);
    let requested_center_us =
        requested_center_us.unwrap_or_else(|| requested_start_us.saturating_add(duration_us / 2));
    let sequence_end_us = last_start_us.saturating_add(last_duration_us);
    if requested_center_us < first_start_us || requested_center_us > sequence_end_us {
        Some((current_index, Some(requested_start_us)))
    } else {
        sequence_drop_index_at(composition, sequence_id, clip_id, requested_center_us).map(
            |index| {
                // If the drop stays in this member's current ordering slot,
                // translate the contiguous sequence so the clip reaches the
                // requested time. This also makes a one-member sequence draggable.
                let translated_start = (index == current_index
                    && requested_start_us != current_start_us)
                    .then_some(requested_start_us);
                (index, translated_start)
            },
        )
    }
}

fn sequence_drag_source_is_current(
    composition: &Composition,
    drag: &SequenceClipDragPayload,
) -> bool {
    composition
        .sequences
        .iter()
        .find(|sequence| sequence.sequence_id == drag.sequence_id)
        .is_some_and(|sequence| {
            sequence
                .clip_ids
                .iter()
                .any(|clip_id| clip_id == &drag.clip_id)
                && composition.clip_timing_on_track(&drag.clip_id).is_some()
        })
}

fn sequence_move_preview_valid(
    composition: &Composition,
    sequence_id: &str,
    clip_id: &str,
    target_index: usize,
    track_id: &str,
    translated_start_us: Option<i64>,
) -> bool {
    let mut candidate = composition.clone();
    if let Some(target_start_us) = translated_start_us {
        candidate
            .move_sequence_clip_to(
                sequence_id,
                clip_id,
                target_index,
                track_id,
                target_start_us,
            )
            .is_ok()
    } else {
        candidate
            .move_sequence_clip(sequence_id, clip_id, target_index, track_id)
            .is_ok()
    }
}

fn sequence_clip_drag_label(
    ui: &mut egui::Ui,
    selected: bool,
    label: impl Into<egui::WidgetText>,
    minimum_width: f32,
    can_drag: bool,
) -> egui::Response {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.add(
            egui::Button::selectable(selected, label.into())
                .sense(if can_drag {
                    egui::Sense::click_and_drag()
                } else {
                    egui::Sense::click()
                })
                .min_size(egui::vec2(minimum_width.max(0.0), 44.0))
                .wrap()
                .corner_radius(RADIUS_CONTROL)
                .frame_when_inactive(true),
        )
    })
    .inner
}

fn ellipsize_by_grapheme(
    text: &str,
    available_width: f32,
    mut measure: impl FnMut(&str) -> f32,
) -> (String, bool) {
    if measure(text) <= available_width {
        return (text.to_owned(), false);
    }

    let graphemes = text.graphemes(true).collect::<Vec<_>>();
    let mut low = 0;
    let mut high = graphemes.len();
    while low < high {
        let middle = (low + high).div_ceil(2);
        let candidate = format!("{}…", graphemes[..middle].concat());
        if measure(&candidate) <= available_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }

    (format!("{}…", graphemes[..low].concat()), true)
}

fn begin_sequence_clip_drag(
    ctx: &egui::Context,
    response: &egui::Response,
    payload: SequenceClipDragPayload,
) -> bool {
    if !response.drag_started() {
        return false;
    }
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID), false));
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new(SEQUENCE_TIMELINE_TRIM_DRAG_ID),
            None::<SequenceTimelineTrimDrag>,
        )
    });
    egui::DragAndDrop::set_payload(ctx, payload);
    ctx.request_repaint();
    true
}

fn cancel_sequence_clip_drag(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID), true));
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new(SEQUENCE_TIMELINE_TRIM_DRAG_ID),
            None::<SequenceTimelineTrimDrag>,
        )
    });
    egui::DragAndDrop::clear_payload(ctx);
    ctx.request_repaint();
}

fn handle_sequence_clip_drag_escape(
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let escape_pressed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
    let sequence_clip_drag_active = egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
        .is_some()
        || ctx.data(|data| {
            data.get_temp::<Option<SequenceTimelineTrimDrag>>(egui::Id::new(
                SEQUENCE_TIMELINE_TRIM_DRAG_ID,
            ))
            .flatten()
            .is_some()
        })
        || ctx.dragged_id().is_some_and(|dragged_id| {
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| {
                    composition.sequences.iter().any(|sequence| {
                        sequence.clip_ids.iter().any(|clip_id| {
                            dragged_id
                                == egui::Id::new(("studio-composition-clip", clip_id.as_str()))
                        })
                    })
                })
        });
    if escape_pressed && sequence_clip_drag_active {
        cancel_sequence_clip_drag(ctx);
    }
    if escape_pressed && !ctx.wants_keyboard_input() {
        if editor_ui.video_ab_assembly.active {
            editor_ui.video_ab_assembly.reset();
        }
        ctx.request_repaint();
    }
}

fn sequence_clip_start_at_index(
    composition: &Composition,
    sequence_id: &str,
    clip_id: &str,
    target_index: usize,
) -> Option<i64> {
    let sequence = composition
        .sequences
        .iter()
        .find(|sequence| sequence.sequence_id == sequence_id)?;
    if target_index >= sequence.clip_ids.len() {
        return None;
    }
    let source_index = sequence
        .clip_ids
        .iter()
        .position(|member| member.as_str() == clip_id)?;
    let first_start_us = sequence
        .clip_ids
        .first()
        .and_then(|member| composition.clip_timing_on_track(member))
        .map(|(start_us, _, _)| start_us)?;
    let mut next_members = sequence.clip_ids.clone();
    let moved_clip = next_members.remove(source_index);
    next_members.insert(target_index, moved_clip);
    next_members
        .iter()
        .take(target_index)
        .try_fold(first_start_us, |start_us, member| {
            composition
                .clip_timing_on_track(member)
                .map(|(_, duration_us, _)| start_us.saturating_add(duration_us))
        })
}

fn resolve_sequence_drop_start(
    workspace: &StudioWorkspace,
    sequence_id: &str,
    clip_id: &str,
    requested_start_us: i64,
    px_per_second: f64,
    snap_allowed: bool,
) -> Option<i64> {
    let composition = &workspace.composition;
    let snap_tolerance_us = (8_000_000.0 / px_per_second.max(0.1)).round() as i64;
    composition.resolve_sequence_drag_start(
        sequence_id,
        clip_id,
        requested_start_us,
        snap_allowed && composition.snap_enabled(),
        snap_tolerance_us,
        composition.playhead_us,
    )
}

#[allow(clippy::too_many_arguments)]
fn commit_sequence_timeline_drop(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    drag: &SequenceClipDragPayload,
    target_track_id: Option<&str>,
    requested_start_us: i64,
    requested_center_us: Option<i64>,
    px_per_second: f64,
    snap_allowed: bool,
) -> bool {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return false;
    };
    let Some(sequence) = composition
        .sequences
        .iter()
        .find(|sequence| sequence.sequence_id == drag.sequence_id)
    else {
        return false;
    };
    let Some(current_index) = sequence_drop_index_at_member(&sequence.clip_ids, &drag.clip_id)
    else {
        return false;
    };
    let Some((current_start_us, _, source_track_id)) =
        composition.clip_timing_on_track(&drag.clip_id)
    else {
        return false;
    };
    let source_track_changed = target_track_id.is_none_or(|track_id| source_track_id != track_id);
    let Some(requested_start_us) = resolve_sequence_drop_start(
        workspace,
        &drag.sequence_id,
        &drag.clip_id,
        requested_start_us,
        px_per_second,
        snap_allowed,
    ) else {
        return false;
    };
    let Some((target_index, translated_start_us)) = sequence_drop_plan(
        composition,
        &drag.sequence_id,
        &drag.clip_id,
        requested_start_us,
        requested_center_us,
    ) else {
        return false;
    };
    if current_index == target_index
        && !source_track_changed
        && translated_start_us.is_none_or(|start_us| start_us == current_start_us)
    {
        return false;
    }

    let moved = match (target_track_id, translated_start_us) {
        (Some(track_id), Some(target_start_us)) => workspace.composition.move_sequence_clip_to(
            &drag.sequence_id,
            &drag.clip_id,
            target_index,
            track_id,
            target_start_us,
        ),
        (Some(track_id), None) => workspace.composition.move_sequence_clip(
            &drag.sequence_id,
            &drag.clip_id,
            target_index,
            track_id,
        ),
        (None, target_start_us) => workspace.composition.move_sequence_clip_to_new_track(
            &drag.sequence_id,
            &drag.clip_id,
            target_index,
            target_start_us,
        ),
    };
    // The list-originated drop commits after timeline painting; request another
    // frame so the committed clip placement and any validation message appear.
    ctx.request_repaint();
    moved
}

/// Largeur d'un onglet de rangée : la part égale du panneau, jamais moins que son libellé.
/// Sans ce plancher, les textes se chevauchent dès que le panneau rétrécit.
fn tab_button_width(ui: &egui::Ui, label: &str, share: f32, font_id: egui::FontId) -> f32 {
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, TEXT())
        .size()
        .x;
    share.max(text_width + ui.spacing().button_padding.x * 2.0 + 8.0)
}

pub(super) fn timeline_track_layout(composition: &Composition) -> Vec<TimelineTrack> {
    let hidden = composition.folded_template_hidden_track_ids();
    composition
        .tracks
        .iter()
        .filter(|track| !hidden.contains(&track.track_id))
        .cloned()
        .collect()
}

fn paint_dashed_outline(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let dash_length = 7.0;
    let dash_gap = 5.0;
    for (start, end) in [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ] {
        let edge = end - start;
        let edge_length = edge.length();
        if edge_length <= 0.0 {
            continue;
        }
        let direction = edge / edge_length;
        let mut offset = 0.0;
        while offset < edge_length {
            let dash_end = (offset + dash_length).min(edge_length);
            painter.line_segment(
                [start + direction * offset, start + direction * dash_end],
                stroke,
            );
            offset += dash_length + dash_gap;
        }
    }
}

fn track_row(tracks: &[TimelineTrack], track_id: &str) -> usize {
    tracks
        .iter()
        .position(|track| track.track_id == track_id)
        .unwrap_or(0)
}

fn timeline_visible_sidebars(editor_ui: &EditingStudioUiState) -> (bool, bool) {
    (
        editor_ui.timeline_workspace_panel_open,
        editor_ui.timeline_inspector_panel_open,
    )
}

pub(super) fn restrict_rhythm_only_tools(
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if editor_ui.view == EditingStudioView::Rhythm {
        return;
    }

    if editor_ui.video_ab_assembly.active {
        editor_ui.video_ab_assembly.reset();
    }
    editor_ui.broll_assembly.active = false;
    if workspace.composition.timeline_share_selection().enabled() {
        workspace
            .composition
            .timeline_share_selection_mut()
            .set_enabled(false);
    }
}

pub(super) fn embedded_timeline_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
    project_title: &str,
) -> Option<egui::Rect> {
    handle_sequence_clip_drag_escape(ctx, workspace, editor_ui);
    if !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
    {
        handle_shortcuts(ctx, workspace);
    }
    if let Some(notice) = workspace
        .composition
        .timeline_share_selection_mut()
        .take_notice()
    {
        workspace.composition.notice = Some(notice);
    }

    let target_revision_id = workspace
        .composition
        .selected_clip_id
        .as_deref()
        .and_then(|selected_id| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|comp| comp.image_clips.iter().find(|c| c.clip_id == selected_id))
        })
        .and_then(|clip| clip.design_frame_id.as_deref())
        .and_then(|frame_id| {
            workspace.design.board.as_ref().and_then(|board| {
                board
                    .scenes
                    .iter()
                    .flat_map(|scene| &scene.frames)
                    .find(|f| f.frame_id == frame_id)
                    .map(|f| f.current.revision_id.clone())
            })
        });

    if let Some(revision_id) = target_revision_id
        && revision_id != workspace.design.selected_revision_id {
            workspace.select_design_revision_from_timeline(&revision_id);
            ctx.request_repaint();
        }

    let compact = ui.available_width() < 1180.0;
    let timeline_panel_rect = draw_timeline_panel(
        ui,
        ctx,
        workspace,
        editor_ui,
        height,
        false,
        compact,
        true,
        project_title,
    );

    if !editor_ui.broll_assembly.active
        && !ctx.wants_keyboard_input()
        && ctx.input(|input| input.key_pressed(egui::Key::Escape))
    {
        workspace.composition.cancel_timeline_drag();
        workspace
            .composition
            .timeline_share_selection_mut()
            .cancel_range();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.request_repaint();
    }
    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
        egui::DragAndDrop::clear_payload(ctx);
    }

    if timeline_panel_rect.is_none() {
        let (panel_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let panel_painter = ui.painter_at(panel_rect);
        let timeline_corner = egui::CornerRadius {
            nw: RADIUS_PANEL,
            ne: RADIUS_PANEL,
            sw: 0,
            se: 0,
        };
        panel_painter.rect_filled(panel_rect, timeline_corner, PANEL());
        panel_painter.rect_stroke(
            panel_rect,
            timeline_corner,
            egui::Stroke::new(1.0, SEPARATOR()),
            egui::StrokeKind::Inside,
        );
        if workspace.composition.loading {
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("embedded-timeline-loading-panel")
                    .max_rect(panel_rect)
                    .layout(egui::Layout::top_down(egui::Align::Center)),
            );
            child.add_space((height * 0.35).max(8.0));
            child.label(
                egui::RichText::new("Chargement de la timeline…")
                    .color(TEXT_MUTED())
                    .small(),
            );
        } else {
            let timeline_rect = panel_rect.shrink(5.0);
            super::editing_studio_empty_timeline_ui::paint_empty_timeline(
                ui,
                timeline_rect,
                124.0,
                None,
                &[
                    super::editing_studio_empty_timeline_ui::EmptyTimelineTrack {
                        label: "Piste 1",
                        accent: egui::Color32::TRANSPARENT,
                        height_weight: 1.0,
                    },
                ],
                42.0,
            );
        }
        return Some(panel_rect);
    }

    timeline_panel_rect
}

pub(super) fn composition_editor_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
    project_title: &str,
) -> Option<egui::Rect> {
    handle_sequence_clip_drag_escape(ctx, workspace, editor_ui);
    if !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
    {
        handle_shortcuts(ctx, workspace);
    }
    if let Some(notice) = workspace
        .composition
        .timeline_share_selection_mut()
        .take_notice()
    {
        workspace.composition.notice = Some(notice);
    }
    // `available_width` is the editor area after the persistent project/view
    // sidebar. Keep the three panes together at a 1280 px window; switch to the
    // compact pane selector only when the editor area itself becomes narrow.
    let compact = ui.available_width() < MONTAGE_COMPACT_PANE_BREAKPOINT;
    if compact && editor_ui.view == EditingStudioView::MontageVideo {
        let selected_quiz_id = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                workspace
                    .composition
                    .selected_clip_id
                    .as_deref()
                    .filter(|selected| {
                        composition
                            .quiz_clips
                            .iter()
                            .any(|clip| clip.clip_id == **selected)
                    })
                    .map(str::to_owned)
            });
        if selected_quiz_id != editor_ui.compact_quiz_inspector_clip_id {
            if selected_quiz_id.is_some() {
                editor_ui.composition_compact_pane = EditingStudioCompactCompositionPane::Inspector;
            }
            editor_ui.compact_quiz_inspector_clip_id = selected_quiz_id;
        }
    }
    #[cfg(windows)]
    {
        ui.spacing_mut().item_spacing.y = 0.0;
    }
    #[cfg(windows)]
    let inline_navigation =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(not(windows))]
    let inline_navigation = false;
    #[cfg(windows)]
    let navigation_header_in_previous_row = !inline_navigation
        && super::editing_studio_editor_ui::studio_view_uses_merged_toolbar(workspace, editor_ui);
    #[cfg(not(windows))]
    let navigation_header_in_previous_row = false;
    let composition_selector_in_header =
        inline_navigation || navigation_header_in_previous_row || (!compact && !expanded_timeline);
    #[cfg(windows)]
    let is_wide = ui.available_width() >= MONTAGE_VIDEO_HEADER_FLUID_MIN_WIDTH;
    let preview_expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);
    // Sous Windows, la barre de titre native porte le titre du projet, l'état d'enregistrement,
    // le menu de disposition et l'export ; le bandeau de composition ne les répète pas.
    let titlebar_carries_header = cfg!(windows);
    let views_in_sidebar = editor_ui.studio_views_in_sidebar;

    // Bandeau réservé aux commandes que ni la barre de titre ni la sidebar ne portent déjà.
    // Sous Windows, la barre de titre native porte l'ensemble des commandes d'en-tête,
    // donc les panneaux d'édition démarrent directement collés à la barre de titre (0px de vide).
    #[cfg(windows)]
    let band_has_content = false;
    #[cfg(not(windows))]
    let band_has_content = true;

    if band_has_content {
        let band_bounds = ui.available_rect_before_wrap();
        let band_shape = ui.painter().add(egui::Shape::Noop);
        let band = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            #[cfg(windows)]
            if inline_navigation && !is_wide && !editor_ui.design_board_open && !views_in_sidebar {
                // ── TWO-ROW LAYOUT IN UNIFIED BAND (< 1440 points, sidebar fermée) ─
                // Le titre, l'état et l'export restent dans la barre de titre native.
                ui.horizontal_wrapped(|ui| {
                    super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                        ui, workspace, editor_ui,
                    );
                });
                ui.add_space(2.0);
                // Row 2 : sélecteur de composition + ajout de clip.
                ui.horizontal_wrapped(|ui| {
                    if workspace.composition.compositions.len() > 1 {
                        composition_selector(ui, &mut workspace.composition);
                    }
                    if workspace.composition.active.is_none() || preview_expanded {
                        super::editing_studio_rush_ui::new_chronology_button(ui, workspace);
                    }
                });
                return;
            }

            // ── FLUID LAYOUT (>= 1440 points OR other views) ──────────────────
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                {
                    if !editor_ui.design_board_open
                        && !navigation_header_in_previous_row
                        && !titlebar_carries_header
                    {
                        if inline_navigation {
                            super::editing_studio_ui::studio_project_heading_inline(
                                ui,
                                project_title,
                            );
                        } else {
                            super::editing_studio_ui::studio_project_heading(ui, project_title);
                        }
                        ui.separator();
                    }
                }
                #[cfg(windows)]
                if inline_navigation && !views_in_sidebar {
                    super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                        ui, workspace, editor_ui,
                    );
                }
                let title = if expanded_timeline {
                    "Timeline de composition"
                } else if editor_ui.view == EditingStudioView::Rhythm {
                    "Rythme"
                } else {
                    "Montage vidéo"
                };
                if !inline_navigation
                    && !navigation_header_in_previous_row
                    && !titlebar_carries_header
                {
                    ui.heading(egui::RichText::new(title).color(TEXT()));
                }
                if composition_selector_in_header
                    && (!titlebar_carries_header || workspace.composition.compositions.len() > 1)
                {
                    composition_selector(ui, &mut workspace.composition);
                } else if !compact && !titlebar_carries_header
                    && let Some(composition) = &workspace.composition.active {
                        ui.label(
                            egui::RichText::new(&composition.name)
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
                if workspace.composition.active.is_none() || preview_expanded {
                    super::editing_studio_rush_ui::new_chronology_button(ui, workspace);
                }
                if !titlebar_carries_header {
                    ui.add_enabled(
                        workspace.composition.dirty && !workspace.composition.saving,
                        egui::Button::new("Enregistrer"),
                    )
                    .clicked()
                    .then(|| workspace.composition.retry_save());
                }
                let status = if workspace.composition.loading {
                    "Chargement…"
                } else if workspace.composition.saving {
                    "Sauvegarde…"
                } else if workspace.composition.dirty {
                    "Modifications à enregistrer"
                } else if workspace.composition.active.is_some() {
                    "Enregistré"
                } else {
                    "Aucun montage"
                };
                if !titlebar_carries_header {
                    ui.label(egui::RichText::new(status).small().color(
                        if workspace.composition.error.is_some() {
                            ERROR()
                        } else {
                            TEXT_MUTED()
                        },
                    ));
                }
                #[cfg(windows)]
                if !editor_ui.design_board_open && !titlebar_carries_header {
                    ui.separator();
                    super::editing_studio_ui::studio_action_bar(
                        ui, workspace, editor_ui, ctx, true, false,
                    );
                }
            });
        });
        let band_rect = egui::Rect::from_min_max(
            egui::pos2(band_bounds.left() - 10.0, band.response.rect.top() - 2.0),
            egui::pos2(
                band_bounds.right() + 10.0,
                band.response.rect.bottom() + 4.0,
            ),
        );
        ui.painter().set(
            band_shape,
            egui::Shape::rect_filled(band_rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP()),
        );
        ui.painter().line_segment(
            [band_rect.left_bottom(), band_rect.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }

    if !editor_ui.design_board_open {
        super::editing_studio_ui::composition_render_status_ui(ui, workspace);
    }

    if let Some(error) = &workspace.composition.error {
        ui.colored_label(ERROR(), error);
        if workspace.composition.dirty
            && !workspace.composition.saving
            && ui.small_button("Réessayer la sauvegarde").clicked()
        {
            workspace.composition.retry_save();
        }
        if workspace.composition.load_failed && ui.small_button("Réessayer le chargement").clicked()
        {
            workspace.composition.retry_load(ctx);
        }
    } else {
        let selection = workspace.composition.timeline_share_selection();
        let selection_notice = selection.persistent_notice().map(str::to_owned);
        let notice = if selection.enabled() {
            workspace
                .composition
                .notice
                .as_deref()
                .filter(|notice| !share_selection::is_share_selection_notice(notice))
                .map(str::to_owned)
        } else {
            selection_notice.or_else(|| workspace.composition.notice.clone())
        };
        if let Some(notice) = notice {
            ui.small(notice);
        }
    }

    if workspace.project_id.is_empty() {
        empty_state(
            ui,
            "Aucun projet actif",
            "Sélectionne un projet dans l’en-tête du Studio pour créer un montage.",
            None,
        );
        return None;
    }
    if workspace.composition.loading && workspace.composition.active.is_none() {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement des montages de ce projet…");
        });
        ctx.request_repaint_after(Duration::from_millis(150));
        return None;
    }
    workspace.composition.active.as_ref()?;

    if preview_expanded {
        super::editing_studio_rush_ui::expanded_preview_controls(ui, ctx, workspace);
        let height = ui.available_height().max(120.0);
        return preview_panel(
            ui,
            ctx,
            workspace,
            editor_ui,
            project_title,
            compact,
            height,
        );
    }

    let total_height = ui.available_height();
    let track_count = workspace
        .composition
        .active
        .as_ref()
        .map(timeline_track_layout)
        .map_or(3, |tracks| tracks.len());
    let compact_minimum = 118.0 + 20.0 * track_count as f32;
    let (timeline_ratio, timeline_ceiling) = if expanded_timeline {
        (0.52, 540.0_f32)
    } else if editor_ui.view == EditingStudioView::MontageVideo && compact {
        (0.34, 320.0_f32)
    } else if editor_ui.view == EditingStudioView::MontageVideo {
        (0.42, 480.0_f32)
    } else {
        (0.34, 320.0_f32)
    };
    let maximum_height = timeline_ceiling.min((total_height - 210.0).max(160.0));
    let minimum_height = (if expanded_timeline {
        248.0
    } else if compact {
        compact_minimum
    } else {
        233.0
    })
    .min(maximum_height);
    let automatic_timeline_height =
        (total_height * timeline_ratio).clamp(minimum_height, maximum_height);
    let timeline_height = workspace
        .timeline_height_override
        .unwrap_or(automatic_timeline_height)
        .clamp(minimum_height, maximum_height);
    let splitter_height = panel_resize::SPLITTER_WIDTH;
    let content_height = (total_height - timeline_height - splitter_height).max(150.0);
    let inner_height = content_height;
    let (timeline_workspace_open, timeline_inspector_open) = timeline_visible_sidebars(editor_ui);

    let mut preview_rect = None;
    let (content_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), content_height),
        egui::Sense::hover(),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-bounded-preview-inspector")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    content_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    egui::Frame::NONE
        .inner_margin(egui::Margin::ZERO)
        .show(&mut content_ui, |ui| {
            ui.set_min_height(inner_height);
            ui.set_max_height(inner_height);
            let available = ui.available_size();
            let gap = panel_resize::SPLITTER_WIDTH;
            let resizable_montage =
                !expanded_timeline && editor_ui.view == EditingStudioView::MontageVideo;
            let resizable_timeline = expanded_timeline
                && editor_ui.view == EditingStudioView::Timeline
                && (timeline_workspace_open || timeline_inspector_open);
            let resizable_side_panels = resizable_montage || resizable_timeline;
            let horizontal_gap = if resizable_side_panels {
                panel_resize::SPLITTER_WIDTH
            } else {
                gap
            };
            let (left_width, inspector_width, montage_preview_width) = if resizable_montage {
                let widths = panel_resize::resolve_montage_widths(
                    available.x,
                    workspace.composition_media_width_override,
                    workspace.composition_inspector_width_override,
                );
                (widths.media, widths.inspector, widths.preview)
            } else {
                let timeline_splitter_count = timeline_workspace_open as usize
                    + timeline_inspector_open as usize;
                let left_width = if expanded_timeline {
                    if timeline_workspace_open {
                        let automatic = (available.x * panel_resize::STUDIO_MEDIA_WIDTH_RATIO)
                            .clamp(260.0, panel_resize::MEDIA_MAX_WIDTH);
                        if resizable_timeline {
                            let maximum = panel_resize::maximum_panel_width(
                                available.x,
                                if timeline_inspector_open {
                                    260.0
                                } else {
                                    0.0
                                },
                                timeline_splitter_count,
                                320.0,
                                260.0,
                                panel_resize::MEDIA_MAX_WIDTH,
                            );
                            editor_ui
                                .timeline_workspace_width_override
                                .unwrap_or(automatic)
                                .clamp(260.0, maximum)
                        } else {
                            automatic
                        }
                    } else {
                        0.0
                    }
                } else {
                    (available.x * 0.42).clamp(320.0, 420.0)
                };
                let inspector_width = if expanded_timeline {
                    if timeline_inspector_open {
                        let maximum = if resizable_timeline {
                            panel_resize::maximum_panel_width(
                                available.x,
                                left_width,
                                timeline_splitter_count,
                                320.0,
                                260.0,
                                panel_resize::INSPECTOR_MAX_WIDTH,
                            )
                        } else {
                            (available.x - left_width - 320.0)
                                .max(260.0)
                                .min(panel_resize::INSPECTOR_MAX_WIDTH)
                        };
                        let automatic = (available.x
                            * panel_resize::STUDIO_INSPECTOR_WIDTH_RATIO)
                            .clamp(300.0, panel_resize::INSPECTOR_MAX_WIDTH)
                            .min(maximum);
                        if resizable_timeline {
                            editor_ui
                                .timeline_inspector_width_override
                                .unwrap_or(automatic)
                                .clamp(260.0, maximum)
                        } else {
                            automatic
                        }
                    } else {
                        0.0
                    }
                } else {
                    (available.x * panel_resize::STUDIO_INSPECTOR_WIDTH_RATIO)
                        .clamp(300.0, panel_resize::INSPECTOR_MAX_WIDTH)
                        .min((available.x - left_width - 320.0).max(260.0))
                };
                let preview_fallback = (available.x - left_width - inspector_width - horizontal_gap * 2.0).max(220.0);
                (left_width, inspector_width, preview_fallback)
            };
            let visible_gaps =
                (if left_width > 0.0 { horizontal_gap } else { 0.0 })
                    + if inspector_width > 0.0 {
                        horizontal_gap
                    } else {
                        0.0
                    };
            if compact
                && (!expanded_timeline || editor_ui.view == EditingStudioView::Timeline)
            {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let project_available = !workspace.project_id.is_empty();
                        let compact_panes = if editor_ui.view == EditingStudioView::Rhythm {
                            vec![
                                (
                                    EditingStudioCompactCompositionPane::Rhythm,
                                    "Générateurs",
                                    "Habillage B-roll, teaser et séquenceur d’images",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Preview,
                                    "Aperçu",
                                    "Prévisualiser le montage",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Inspector,
                                    "Inspecteur",
                                    "Modifier les propriétés de la sélection",
                                ),
                            ]
                        } else {
                            vec![
                                (
                                    EditingStudioCompactCompositionPane::Media,
                                    "Médias",
                                    "Choisir une source à glisser sur la timeline",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Text,
                                    "Texte",
                                    "Ajouter un texte et choisir un style",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Skills,
                                    "Skills",
                                    "Catalogue des skills motion design",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Effects,
                                    "Effects",
                                    "Ajouter et régler un effet vidéo sur le clip sélectionné",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Template,
                                    "Templates",
                                    "Templates motion, titres, quiz et briques réutilisables",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Preview,
                                    "Aperçu",
                                    "Prévisualiser le montage",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Inspector,
                                    "Inspecteur",
                                    "Modifier les propriétés de la sélection",
                                ),
                            ]
                        };
                        let has_library_pane = compact_panes
                            .iter()
                            .any(|(pane, ..)| *pane == EditingStudioCompactCompositionPane::Media);
                        let tab_count = (compact_panes.len()
                            + usize::from(project_available && has_library_pane))
                            as f32;
                        let tab_share =
                            ((ui.available_width() - 6.0 * (tab_count - 1.0)) / tab_count).max(0.0);
                        for (pane, label, tooltip) in compact_panes {
                            let selected = editor_ui.composition_compact_pane == pane;
                            let response = ui
                                .add_sized(
                                    egui::vec2(
                                        tab_button_width(
                                            ui,
                                            label,
                                            tab_share,
                                            ui_font(ui.ctx(), TEXT_BODY),
                                        ),
                                        30.0,
                                    ),
                                    egui::Button::selectable(selected, label),
                                )
                                .on_hover_text(tooltip);
                            if response.clicked() {
                                editor_ui.composition_compact_pane = pane;
                                let panel = match pane {
                                    EditingStudioCompactCompositionPane::Media => {
                                        Some(EditingStudioCompositionPanel::Media)
                                    }
                                    EditingStudioCompactCompositionPane::Text => {
                                        Some(EditingStudioCompositionPanel::Text)
                                    }
                                    EditingStudioCompactCompositionPane::Skills => {
                                        Some(EditingStudioCompositionPanel::Skills)
                                    }
                                    EditingStudioCompactCompositionPane::Effects => {
                                        Some(EditingStudioCompositionPanel::Effects)
                                    }
                                    EditingStudioCompactCompositionPane::Template => {
                                        Some(EditingStudioCompositionPanel::Template)
                                    }
                                    EditingStudioCompactCompositionPane::Rhythm => None,
                                    EditingStudioCompactCompositionPane::Preview
                                    | EditingStudioCompactCompositionPane::Inspector => None,
                                };
                                if let Some(panel) = panel {
                                    set_visible_composition_panel(
                                        editor_ui,
                                        expanded_timeline,
                                        panel,
                                    );
                                }
                            }
                            if pane == EditingStudioCompactCompositionPane::Media
                                && project_available
                            {
                                let selected = editor_ui.library_drawer_open;
                                let response = ui
                                    .add_sized(
                                        egui::vec2(
                                            tab_button_width(
                                                ui,
                                                "Bibliothèque",
                                                tab_share,
                                                ui_font(ui.ctx(), TEXT_BODY),
                                            ),
                                            30.0,
                                        ),
                                        egui::Button::selectable(selected, "Bibliothèque"),
                                    )
                                    .on_hover_text(if selected {
                                        "Fermer la bibliothèque du projet"
                                    } else {
                                        "Ouvrir la bibliothèque du projet"
                                    });
                                if response.clicked() {
                                    editor_ui.library_drawer_open = !selected;
                                }
                            }
                        }
                    });
                    ui.add_space(gap);
                    let pane = editor_ui.composition_compact_pane;
                    let pane_size = ui.available_size();
                    let pane_response = ui.allocate_ui_with_layout(
                        pane_size,
                        egui::Layout::top_down(egui::Align::Min),
                        |panel_ui| match pane {
                            EditingStudioCompactCompositionPane::Media => {
                                composition_workspace_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    true,
                                    composition_selector_in_header,
                                );
                            }
                            EditingStudioCompactCompositionPane::Skills => {
                                composition_workspace_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    true,
                                    composition_selector_in_header,
                                );
                            }
                            EditingStudioCompactCompositionPane::Effects => {
                                composition_workspace_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    true,
                                    composition_selector_in_header,
                                );
                            }
                            EditingStudioCompactCompositionPane::Template
                            | EditingStudioCompactCompositionPane::Text => {
                                composition_workspace_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    true,
                                    composition_selector_in_header,
                                );
                            }
                            EditingStudioCompactCompositionPane::Rhythm => {
                                super::editing_studio_rhythm_ui::generator_panel(
                                    panel_ui, ctx, workspace, editor_ui,
                                );
                            }
                            EditingStudioCompactCompositionPane::Preview => {
                                preview_rect = preview_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    true,
                                    pane_size.y,
                                );
                            }
                            EditingStudioCompactCompositionPane::Inspector => {
                                inspector_panel(
                                    panel_ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    expanded_timeline,
                                );
                            }
                        },
                    );
                    preview_rect = preview_rect
                        .map(|rect| rect.intersect(pane_response.response.rect))
                        .filter(|rect| rect.is_positive());
                });
            } else if compact {
                let preview_height = (available.x * 9.0 / 16.0 + 120.0).clamp(300.0, 620.0);
                let composition_height = available.y.clamp(260.0, 380.0);
                let inspector_height = available.y.clamp(280.0, 420.0);
                let scroll_output = egui::ScrollArea::vertical()
                    .id_salt(if expanded_timeline {
                        "studio-timeline-stacked-panels"
                    } else {
                        "studio-composition-stacked-panels"
                    })
                    .auto_shrink([false, false])
                    .max_height(available.y)
                    .show(ui, |ui| {
                        ui.set_width(available.x);
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, gap);
                        if !expanded_timeline || timeline_workspace_open {
                            ui.allocate_ui_with_layout(
                                egui::vec2(available.x, composition_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    composition_workspace_panel(
                                        ui,
                                        ctx,
                                        workspace,
                                        editor_ui,
                                        expanded_timeline,
                                        false,
                                        composition_selector_in_header,
                                    )
                                },
                            );
                        }
                        ui.allocate_ui_with_layout(
                            egui::vec2(available.x, preview_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                preview_rect = preview_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    true,
                                    preview_height,
                                );
                            },
                        );
                        if !expanded_timeline || timeline_inspector_open {
                            ui.allocate_ui_with_layout(
                                egui::vec2(available.x, inspector_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    inspector_panel(
                                        ui,
                                        ctx,
                                        workspace,
                                        editor_ui,
                                        project_title,
                                        expanded_timeline,
                                    )
                                },
                            );
                        }
                    });
                preview_rect = preview_rect
                    .map(|rect| rect.intersect(scroll_output.inner_rect))
                    .filter(|rect| rect.is_positive());
            } else {
                let preview_width = if resizable_montage {
                    montage_preview_width
                } else {
                    (available.x - left_width - inspector_width - visible_gaps).max(220.0)
                };
                let mut media_resize_delta = None;
                let mut inspector_resize_delta = None;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if left_width > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                composition_workspace_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    expanded_timeline,
                                    false,
                                    composition_selector_in_header,
                                )
                            },
                        );
                        if preview_width > 0.0 || inspector_width > 0.0 {
                            if resizable_side_panels {
                                let (id, accessible_name, tooltip) = if resizable_timeline {
                                    (
                                        "timeline-workspace-width-resize-handle",
                                        "Redimensionner la largeur du panneau latéral de Timeline",
                                        "Glisser vers la droite élargit le panneau latéral; vers la gauche, le réduit.",
                                    )
                                } else {
                                    (
                                        "studio-montage-media-resize-handle",
                                        "Redimensionner la largeur du panneau latéral gauche",
                                        "Glisser vers la droite élargit le panneau latéral gauche; vers la gauche, le réduit.",
                                    )
                                };
                                media_resize_delta = panel_resize::vertical_panel_resize_handle(
                                    ui,
                                    ctx,
                                    id,
                                    accessible_name,
                                    tooltip,
                                );
                            } else {
                                ui.add_space(gap);
                            }
                        }
                    }
                    if preview_width > 0.0 {
                        let center_response = ui.allocate_ui_with_layout(
                            egui::vec2(preview_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                preview_rect = preview_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    false,
                                    available.y,
                                );
                            },
                        );
                        let center_rect = center_response.response.rect;
                        preview_rect = preview_rect
                            .map(|rect| rect.intersect(center_rect))
                            .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
                        if inspector_width > 0.0 {
                            if resizable_side_panels {
                                let (id, accessible_name, tooltip) = if resizable_timeline {
                                    (
                                        "timeline-inspector-width-resize-handle",
                                        "Redimensionner la largeur de l’Inspecteur de Timeline",
                                        "Glisser vers la droite réduit l’Inspecteur; vers la gauche, l’élargit.",
                                    )
                                } else {
                                    (
                                        "studio-montage-inspector-resize-handle",
                                        "Redimensionner la largeur de l’Inspecteur",
                                        "Glisser vers la droite réduit l’Inspecteur; vers la gauche, l’élargit.",
                                    )
                                };
                                inspector_resize_delta =
                                    panel_resize::vertical_panel_resize_handle(
                                        ui,
                                        ctx,
                                        id,
                                        accessible_name,
                                        tooltip,
                                    );
                            } else {
                                ui.add_space(gap);
                            }
                        }
                    }
                    if inspector_width > 0.0 {
                        ui.allocate_ui_with_layout(
                            egui::vec2(inspector_width, available.y),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                inspector_panel(
                                    ui,
                                    ctx,
                                    workspace,
                                    editor_ui,
                                    project_title,
                                    expanded_timeline,
                                )
                            },
                        );
                    }
                });
                if resizable_side_panels {
                    if let Some(delta) = media_resize_delta {
                        let maximum = if resizable_montage {
                            panel_resize::maximum_media_width(available.x, inspector_width)
                        } else {
                            panel_resize::maximum_panel_width(
                                available.x,
                                inspector_width,
                                usize::from(left_width > 0.0)
                                    + usize::from(inspector_width > 0.0),
                                320.0,
                                260.0,
                                panel_resize::MEDIA_MAX_WIDTH,
                            )
                        };
                        let width = (left_width + delta)
                            .clamp(if resizable_montage { 320.0 } else { 260.0 }, maximum);
                        if (width - left_width).abs() > f32::EPSILON {
                            if resizable_timeline {
                                editor_ui.timeline_workspace_width_override = Some(width);
                            } else {
                                workspace.composition_media_width_override = Some(width);
                            }
                            ctx.request_repaint();
                        }
                    }
                    if let Some(delta) = inspector_resize_delta {
                        let maximum = if resizable_montage {
                            panel_resize::maximum_inspector_width(available.x, left_width)
                        } else {
                            panel_resize::maximum_panel_width(
                                available.x,
                                left_width,
                                usize::from(left_width > 0.0)
                                    + usize::from(inspector_width > 0.0),
                                320.0,
                                260.0,
                                panel_resize::INSPECTOR_MAX_WIDTH,
                            )
                        };
                        let width = (inspector_width - delta)
                            .clamp(260.0, maximum);
                        if (width - inspector_width).abs() > f32::EPSILON {
                            if resizable_timeline {
                                editor_ui.timeline_inspector_width_override = Some(width);
                            } else {
                                workspace.composition_inspector_width_override = Some(width);
                            }
                            ctx.request_repaint();
                        }
                    }
                }
            }
        });

    let timeline_panel_rect = draw_timeline_panel(
        ui,
        ctx,
        workspace,
        editor_ui,
        timeline_height,
        expanded_timeline,
        compact,
        true,
        project_title,
    );
    if !ctx.wants_keyboard_input() && ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        workspace.composition.cancel_timeline_drag();
        workspace
            .composition
            .timeline_share_selection_mut()
            .cancel_range();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.request_repaint();
    }
    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
        egui::DragAndDrop::clear_payload(ctx);
    }
    if let Some(panel_rect) = timeline_panel_rect {
        timeline_resize_handle(
            ui,
            ctx,
            workspace,
            content_rect,
            panel_rect,
            timeline_height,
            minimum_height,
            maximum_height,
        );
    }
    if editor_ui.video_montage_skill_guide_open.is_some() {
        super::editing_studio_skills_ui::video_montage_skill_guide_modal(
            ui, ctx, workspace, editor_ui,
        );
        preview_rect = None;
    }
    preview_rect
        .map(|rect| rect.intersect(content_rect))
        .filter(|rect| rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0)
}

pub(super) fn timeline_share_selection_button(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
) {
    share_selection::timeline_selection_button(ui, editor);
}

fn empty_state(ui: &mut egui::Ui, title: &str, detail: &str, action: Option<&str>) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(22))
        .show(ui, |ui| {
            ui.set_min_height((ui.available_height() - 10.0).max(240.0));
            ui.vertical_centered(|ui| {
                ui.add_space(48.0);
                ui.heading(title);
                ui.add_space(8.0);
                ui.label(detail);
                if let Some(action) = action {
                    ui.add_space(16.0);
                    let _ = ui.button(action);
                }
            });
        });
}

pub(super) fn composition_selector(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    if editor.compositions.len() <= 1 {
        if let Some(composition) = &editor.active {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&composition.name)
                        .small()
                        .color(TEXT_MUTED()),
                )
                .selectable(false),
            );
        }
        return;
    }

    let current = editor
        .active
        .as_ref()
        .map(|composition| composition.composition_id.clone())
        .unwrap_or_default();
    let selected_text = editor
        .active
        .as_ref()
        .map_or("Choisir un montage".to_owned(), |c| format!("{} ▾", c.name));
    egui::ComboBox::from_id_salt("studio-composition-select")
        .selected_text(egui::RichText::new(selected_text).small().color(TEXT()))
        .show_ui(ui, |ui| {
            let items = editor.compositions.clone();
            for composition in items {
                let response =
                    ui.selectable_label(current == composition.composition_id, &composition.name);
                if response.clicked() {
                    editor.select_composition(&composition.composition_id);
                }
            }
        });
}

fn composition_workspace_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
    hide_composition_tabs: bool,
    selector_in_header: bool,
) {
    let panel_width = ui.available_width();
    let panel_height = ui.available_height();
    let show_composition_tabs = !expanded_timeline && !hide_composition_tabs;
    let panel_margin = if show_composition_tabs { 0 } else { 8 };
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(panel_margin))
        .show(ui, |ui| {
            let inner_width = (panel_width - 2.0 * panel_margin as f32).max(0.0);
            ui.set_width(inner_width);
            ui.set_max_width(inner_width);
            ui.set_min_height((panel_height - 2.0 * panel_margin as f32).max(0.0));
            if editor_ui.view == EditingStudioView::Rhythm {
                super::editing_studio_rhythm_ui::generator_panel(ui, ctx, workspace, editor_ui);
                return;
            }
            if show_composition_tabs {
                #[derive(Clone, Copy, PartialEq, Eq)]
                enum CompositionTabSlot {
                    Panel(EditingStudioCompositionPanel),
                    Library,
                }

                const COMPOSITION_TABS: [(
                    EditingStudioCompositionPanel,
                    &str,
                    &str,
                ); 6] = [
                    (
                        EditingStudioCompositionPanel::Sequences,
                        "Séquences",
                        "Ordre narratif des plans et séquences",
                    ),
                    (
                        EditingStudioCompositionPanel::Media,
                        "Médias",
                        "Médias et rushes de la composition",
                    ),
                    (
                        EditingStudioCompositionPanel::Text,
                        "Texte",
                        "Ajouter un texte libre ou stylé sur la timeline",
                    ),
                    (
                        EditingStudioCompositionPanel::Skills,
                        "Skills",
                        "Catalogue des skills de montage vidéo à demander à l’agent",
                    ),
                    (
                        EditingStudioCompositionPanel::Effects,
                        "Effects",
                        "Effets vidéo de la composition",
                    ),
                    (
                        EditingStudioCompositionPanel::Template,
                        "Template",
                        "Templates motion, titres, quiz et briques réutilisables",
                    ),
                ];

                let library_available = !workspace.project_id.is_empty();
                let mut items = COMPOSITION_TABS
                    .into_iter()
                    .map(|(tab, label, tooltip)| {
                        super::editing_studio_tab_bar::StudioTabItem {
                            value: CompositionTabSlot::Panel(tab),
                            label,
                            tooltip: Some(tooltip),
                        }
                    })
                    .collect::<Vec<_>>();
                if library_available {
                    items.push(super::editing_studio_tab_bar::StudioTabItem {
                        value: CompositionTabSlot::Library,
                        label: "Bibliothèque",
                        tooltip: Some(if editor_ui.library_drawer_open {
                            "Fermer la bibliothèque du projet"
                        } else {
                            "Ouvrir la bibliothèque du projet"
                        }),
                    });
                }
                let active = if editor_ui.library_drawer_open {
                    CompositionTabSlot::Library
                } else {
                    CompositionTabSlot::Panel(editor_ui.composition_panel)
                };
                let (clicked, _) = super::editing_studio_tab_bar::studio_panel_tab_bar(
                    ui,
                    "composition-workspace-tabs",
                    &items,
                    Some(active),
                );
                if let Some(slot) = clicked {
                    match slot {
                        CompositionTabSlot::Library => {
                            editor_ui.library_drawer_open = !editor_ui.library_drawer_open;
                        }
                        CompositionTabSlot::Panel(tab) => {
                            editor_ui.library_drawer_open = false;
                            editor_ui.composition_panel = tab;
                        }
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new(if expanded_timeline {
                        match editor_ui.timeline_composition_panel {
                            EditingStudioCompositionPanel::Sequences => "CALQUES",
                            EditingStudioCompositionPanel::Media => "MÉDIAS",
                            EditingStudioCompositionPanel::Text => "TEXTE",
                            EditingStudioCompositionPanel::Skills => "SKILLS",
                            EditingStudioCompositionPanel::Effects => "EFFETS",
                            EditingStudioCompositionPanel::Template => "TEMPLATE",
                        }
                    } else {
                        "MONTAGE"
                    })
                    .small()
                    .strong()
                    .color(ACCENT()),
                );
                if !selector_in_header {
                    composition_selector(ui, &mut workspace.composition);
                }
                ui.add_space(6.0);
                ui.separator();
            }
            let panel = if expanded_timeline {
                editor_ui.timeline_composition_panel
            } else if hide_composition_tabs {
                editor_ui.composition_panel
            } else {
                editor_ui.composition_panel
            };
            let add_panel_contents = |ui: &mut egui::Ui| match panel {
                    EditingStudioCompositionPanel::Sequences => {
                        let sequence_drag_enabled =
                            !workspace.composition.timeline_share_selection().enabled()
                                && !workspace.composition.read_only()
                                && !editor_ui.video_ab_assembly.active
                                && !editor_ui.broll_assembly.active;
                        composition_sequence_list(
                            ui,
                            &mut workspace.composition,
                            expanded_timeline,
                            sequence_drag_enabled,
                        )
                    }
                    EditingStudioCompositionPanel::Media => {
                        media_assets::media_panel_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            if expanded_timeline {
                                "studio-timeline-media-list"
                            } else {
                                "studio-composition-media-list"
                            },
                            show_composition_tabs,
                        );
                    }
                    EditingStudioCompositionPanel::Text => {
                        super::editing_studio_text_panel_ui::panel_contents(
                            ui, workspace, editor_ui, false,
                        );
                    }
                    EditingStudioCompositionPanel::Skills => {
                        super::editing_studio_skills_ui::video_montage_skills_panel_contents(
                            ui, ctx, workspace, editor_ui,
                        );
                    }
                    EditingStudioCompositionPanel::Effects => {
                        composition_effects_contents(ui, workspace)
                    }
                    EditingStudioCompositionPanel::Template => {
                        super::editing_studio_template_ui::motion_templates_panel(
                            ui, ctx, workspace, editor_ui,
                        );
                    }
            };
            if show_composition_tabs {
                super::editing_studio_tab_bar::studio_panel_body(ui, add_panel_contents);
            } else {
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, add_panel_contents);
            }
        });
}

fn set_visible_composition_panel(
    editor_ui: &mut EditingStudioUiState,
    expanded_timeline: bool,
    panel: EditingStudioCompositionPanel,
) {
    if expanded_timeline {
        editor_ui.timeline_composition_panel = panel;
    } else {
        editor_ui.composition_panel = panel;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectCategoryFilter {
    All,
    Color,
    Blur,
    ShadowGlow,
}

impl EffectCategoryFilter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "Tous",
            Self::Color => "Couleur",
            Self::Blur => "Flou",
            Self::ShadowGlow => "Ombre & lueur",
        }
    }

    fn includes(self, kind: CompositionClipEffectKind) -> bool {
        match self {
            Self::All => true,
            Self::Color => kind.category() == "Couleur",
            Self::Blur => kind.category() == "Flou",
            Self::ShadowGlow => kind.category() == "Ombre & lueur",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EffectDragPayload {
    pub kind: CompositionClipEffectKind,
}

fn composition_effects_contents(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        ui.label(egui::RichText::new("Aucun montage actif").color(TEXT_MUTED()));
        return;
    };
    let composition_id = composition.composition_id.clone();
    let selected_clip = workspace
        .composition
        .selected_clip_id
        .as_deref()
        .and_then(|clip_id| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.clip_id.clone(),
                        composition
                            .asset(&clip.asset_id)
                            .map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone()),
                        "VIDÉO",
                        clip.start_us,
                        clip.duration_us,
                        composition.track_is_locked(&clip.track_id),
                    )
                })
                .or_else(|| {
                    composition
                        .image_clips
                        .iter()
                        .find(|clip| clip.clip_id == clip_id)
                        .map(|clip| {
                            (
                                clip.clip_id.clone(),
                                composition
                                    .asset(&clip.asset_id)
                                    .map_or_else(|| "Image".to_owned(), |asset| asset.name.clone()),
                                "IMAGE",
                                clip.start_us,
                                clip.duration_us,
                                composition.track_is_locked(&clip.track_id),
                            )
                        })
                })
                .or_else(|| {
                    composition
                        .text_clips
                        .iter()
                        .find(|clip| clip.clip_id == clip_id)
                        .map(|clip| {
                            (
                                clip.clip_id.clone(),
                                if clip.text.trim().is_empty() {
                                    "Texte".to_owned()
                                } else {
                                    clip.text.chars().take(28).collect()
                                },
                                "TEXTE",
                                clip.start_us,
                                clip.duration_us,
                                composition.track_is_locked(&clip.track_id),
                            )
                        })
                })
                .or_else(|| {
                    composition
                        .graphic_clips
                        .iter()
                        .find(|clip| clip.clip_id == clip_id)
                        .map(|clip| {
                            (
                                clip.clip_id.clone(),
                                if clip.label.trim().is_empty() {
                                    "Graphique".to_owned()
                                } else {
                                    clip.label.clone()
                                },
                                "GRAPHIQUE",
                                clip.start_us,
                                clip.duration_us,
                                composition.track_is_locked(&clip.track_id),
                            )
                        })
                })
        });
    let existing_effects = selected_clip
        .as_ref()
        .and_then(|clip| composition.clip_effects.get(&clip.0))
        .cloned()
        .unwrap_or_default();
    let read_only = workspace.composition.read_only();
    let can_add = selected_clip
        .as_ref()
        .is_some_and(|clip| !clip.5 && !read_only);

    ui.label(
        egui::RichText::new(format!(
            "EFFETS VIDÉO · {}",
            CompositionClipEffectKind::ALL.len()
        ))
        .small()
        .strong()
        .color(ACCENT()),
    );
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new("Glisse ou clique un effet pour tout clip visuel.")
            .size(TEXT_SMALL)
            .color(TEXT_MUTED()),
    );
    ui.add_space(8.0);

    if let Some((_, name, kind, start_us, duration_us, track_locked)) = &selected_clip {
        let start = *start_us as f64 / 1_000_000.0;
        let end = start + (*duration_us as f64 / 1_000_000.0);
        egui::Frame::new()
            .fill(PANEL_HEADER())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("CLIP {kind} · CIBLE ACTIVE()"))
                        .size(TEXT_TINY)
                        .strong()
                        .color(ACCENT()),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!(
                            "{name} · {}–{}",
                            format_timestamp(start),
                            format_timestamp(end)
                        ))
                        .size(TEXT_SMALL)
                        .color(TEXT()),
                    )
                    .truncate(),
                );
                if *track_locked {
                    ui.small("Piste verrouillée : les effets restent en lecture seule.");
                }
            });
    } else {
        ui.label(
            egui::RichText::new("Sélectionne un clip vidéo ou une image dans la timeline.")
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
        ui.add_space(6.0);
    }

    let search_id = egui::Id::new(("composition-effect-search", &composition_id));
    let mut search = ui
        .data_mut(|data| data.get_temp::<String>(search_id))
        .unwrap_or_default();
    if ui
        .add(
            egui::TextEdit::singleline(&mut search)
                .hint_text("⌕  Rechercher un effet")
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
    }

    let category_id = egui::Id::new(("composition-effect-category", &composition_id));
    let mut category = ui
        .data_mut(|data| data.get_temp::<EffectCategoryFilter>(category_id))
        .unwrap_or(EffectCategoryFilter::All);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        for filter in [
            EffectCategoryFilter::All,
            EffectCategoryFilter::Color,
            EffectCategoryFilter::Blur,
            EffectCategoryFilter::ShadowGlow,
        ] {
            if ui
                .selectable_label(category == filter, filter.label())
                .clicked()
            {
                category = filter;
                ui.data_mut(|data| data.insert_temp(category_id, filter));
            }
        }
    });

    let normalized_search = search.trim().to_lowercase();
    let mut pending_add = None;
    let filtered_effects = CompositionClipEffectKind::ALL
        .iter()
        .copied()
        .filter(|&kind| {
            category.includes(kind)
                && (normalized_search.is_empty()
                    || kind.label().to_lowercase().contains(&normalized_search)
                    || kind
                        .description()
                        .to_lowercase()
                        .contains(&normalized_search))
        })
        .collect::<Vec<_>>();

    egui::ScrollArea::vertical()
        .id_salt(("composition-effect-catalog", &composition_id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let available_w = ui.available_width();
            const GAP: f32 = 8.0;
            const TARGET_SIZE: f32 = 74.0;
            let cols = (((available_w + GAP) / (TARGET_SIZE + GAP)).floor() as usize).clamp(2, 5);
            let card_w = ((available_w - (cols - 1) as f32 * GAP) / cols as f32).floor();

            for chunk in filtered_effects.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for &kind in chunk {
                        let already_added =
                            existing_effects.iter().any(|effect| effect.kind == kind);
                        effect_grid_card(
                            ui,
                            kind,
                            card_w,
                            !read_only,
                            can_add,
                            already_added,
                            &mut pending_add,
                        );
                    }
                });
                ui.add_space(GAP);
            }
        });

    if let Some(kind) = pending_add
        && let Some((clip_id, ..)) = &selected_clip
    {
        workspace
            .composition
            .apply_edit(TimelineEdit::AddClipEffect {
                clip_id: clip_id.clone(),
                effect_id: uuid::Uuid::new_v4().to_string(),
                kind,
                intensity: 1.0,
            });
    }
    if read_only {
        ui.small("Le montage est en lecture seule.");
    }
}

fn effect_grid_card(
    ui: &mut egui::Ui,
    kind: CompositionClipEffectKind,
    card_w: f32,
    can_drag: bool,
    can_click_add: bool,
    already_added: bool,
    pending_add: &mut Option<CompositionClipEffectKind>,
) {
    let card_id = egui::Id::new(("composition-effect-card", kind.label()));
    let label_height = 24.0;
    let card_size = egui::vec2(card_w, card_w + label_height);
    let (rect, _) = ui.allocate_exact_size(card_size, egui::Sense::hover());
    let response = ui.interact(rect, card_id, egui::Sense::click_and_drag());

    if response.drag_started() && can_drag {
        egui::DragAndDrop::set_payload(ui.ctx(), EffectDragPayload { kind });
    }
    if response.clicked() && can_click_add && !already_added {
        *pending_add = Some(kind);
    }

    let is_hovered = response.hovered();
    let is_dragged = response.dragged();
    let thumbnail_rect = egui::Rect::from_min_size(rect.min, egui::vec2(card_w, card_w));
    let painter = ui.painter();

    painter.rect_filled(thumbnail_rect, egui::CornerRadius::same(6), PANEL_RAISED());
    paint_video_effect_thumbnail_at(painter, thumbnail_rect, kind);

    painter.rect_stroke(
        thumbnail_rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(
            if is_hovered || is_dragged {
                1.5
            } else if already_added {
                1.2
            } else {
                1.0
            },
            if is_hovered || is_dragged {
                ACCENT()
            } else if already_added {
                ACCENT().gamma_multiply(0.7)
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );

    if already_added {
        let badge_rect = egui::Rect::from_min_size(
            thumbnail_rect.left_top() + egui::vec2(4.0, 4.0),
            egui::vec2(32.0, 14.0),
        );
        painter.rect_filled(
            badge_rect,
            egui::CornerRadius::same(3),
            ACCENT().gamma_multiply(0.2),
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Actif",
            egui::FontId::proportional(8.5),
            ACCENT(),
        );
    }

    let icon_center = egui::pos2(
        thumbnail_rect.right() - 12.0,
        thumbnail_rect.bottom() - 12.0,
    );
    painter.circle_filled(icon_center, 9.0, egui::Color32::from_black_alpha(175));
    painter.circle_stroke(
        icon_center,
        9.0,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(50)),
    );
    let icon_color = if is_hovered || is_dragged {
        ACCENT()
    } else {
        TEXT()
    };
    painter.line_segment(
        [
            icon_center - egui::vec2(4.0, 0.0),
            icon_center + egui::vec2(4.0, 0.0),
        ],
        egui::Stroke::new(1.5, icon_color),
    );
    painter.line_segment(
        [
            icon_center - egui::vec2(0.0, 4.0),
            icon_center + egui::vec2(0.0, 4.0),
        ],
        egui::Stroke::new(1.5, icon_color),
    );

    let label_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left(), thumbnail_rect.bottom() + 4.0),
        rect.max,
    );
    let galley = painter.layout_no_wrap(
        kind.label().to_owned(),
        egui::FontId::proportional(11.0),
        if is_hovered || is_dragged {
            ACCENT()
        } else {
            TEXT()
        },
    );
    let label_pos = egui::pos2(
        (label_rect.center().x - galley.size().x * 0.5).max(label_rect.left()),
        label_rect.top(),
    );
    painter.galley(
        label_pos,
        galley,
        if is_hovered || is_dragged {
            ACCENT()
        } else {
            TEXT()
        },
    );

    response
        .on_hover_cursor(if can_drag {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::NotAllowed
        })
        .on_hover_ui(|ui| {
            ui.label(egui::RichText::new(kind.label()).strong().color(TEXT()));
            ui.label(
                egui::RichText::new(format!("{} · intensité réglable", kind.category()))
                    .size(TEXT_TINY)
                    .color(ACCENT()),
            );
            ui.label(
                egui::RichText::new(kind.description())
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );
            ui.label(
                egui::RichText::new("Glisser sur un clip dans la timeline")
                    .size(TEXT_TINY)
                    .color(ACCENT()),
            );
        });
}

fn paint_video_effect_thumbnail_at(
    painter: &egui::Painter,
    rect: egui::Rect,
    kind: CompositionClipEffectKind,
) {
    let tint = match kind {
        CompositionClipEffectKind::Grayscale => egui::Color32::from_gray(160),
        CompositionClipEffectKind::Sepia => egui::Color32::from_rgb(193, 156, 103),
        CompositionClipEffectKind::GaussianBlur => egui::Color32::from_rgb(109, 155, 161),
        CompositionClipEffectKind::DropShadow => egui::Color32::from_rgb(35, 42, 54),
        CompositionClipEffectKind::Glow => egui::Color32::from_rgb(120, 210, 255),
        CompositionClipEffectKind::ColorAdjust => egui::Color32::from_rgb(245, 158, 11),
        CompositionClipEffectKind::Vignette => egui::Color32::from_rgb(24, 24, 32),
    };

    painter.rect_filled(rect, egui::CornerRadius::same(6), PANEL());

    match kind {
        CompositionClipEffectKind::Grayscale => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(
                inner,
                egui::CornerRadius::same(4),
                egui::Color32::from_gray(50),
            );
            let half = egui::Rect::from_min_max(
                inner.left_top(),
                egui::pos2(inner.center().x, inner.bottom()),
            );
            painter.rect_filled(
                half,
                egui::CornerRadius::same(4),
                egui::Color32::from_gray(170),
            );
            painter.circle_filled(
                inner.center(),
                rect.width() * 0.16,
                egui::Color32::from_gray(110),
            );
            painter.circle_stroke(
                inner.center(),
                rect.width() * 0.16,
                egui::Stroke::new(1.0, egui::Color32::from_gray(220)),
            );
        }
        CompositionClipEffectKind::Sepia => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(
                inner,
                egui::CornerRadius::same(4),
                egui::Color32::from_rgb(60, 42, 28),
            );
            painter.circle_filled(
                egui::pos2(
                    inner.right() - rect.width() * 0.22,
                    inner.top() + rect.width() * 0.22,
                ),
                rect.width() * 0.12,
                egui::Color32::from_rgb(230, 180, 100),
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(inner.left(), inner.center().y + 2.0),
                    inner.right_bottom(),
                ),
                egui::CornerRadius::same(3),
                tint,
            );
        }
        CompositionClipEffectKind::GaussianBlur => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(
                inner,
                egui::CornerRadius::same(4),
                egui::Color32::from_rgb(30, 42, 46),
            );
            let center = inner.center();
            painter.circle_filled(center, rect.width() * 0.24, tint.gamma_multiply(0.25));
            painter.circle_filled(center, rect.width() * 0.16, tint.gamma_multiply(0.55));
            painter.circle_filled(
                center,
                rect.width() * 0.08,
                egui::Color32::from_rgb(220, 240, 245),
            );
        }
        CompositionClipEffectKind::DropShadow => {
            let inner = rect.shrink(rect.width() * 0.18);
            let shadow = inner.translate(egui::vec2(rect.width() * 0.06, rect.width() * 0.07));
            painter.rect_filled(shadow, egui::CornerRadius::same(4), tint.gamma_multiply(0.85));
            painter.rect_filled(
                inner,
                egui::CornerRadius::same(4),
                egui::Color32::from_rgb(203, 213, 225),
            );
        }
        CompositionClipEffectKind::Glow => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(
                inner,
                egui::CornerRadius::same(4),
                egui::Color32::from_rgb(15, 23, 42),
            );
            painter.circle_filled(inner.center(), rect.width() * 0.22, tint.gamma_multiply(0.32));
            painter.circle_filled(inner.center(), rect.width() * 0.12, tint);
        }
        CompositionClipEffectKind::ColorAdjust => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(inner, egui::CornerRadius::same(4), egui::Color32::from_rgb(30, 34, 48));
            painter.circle_filled(
                inner.center() - egui::vec2(rect.width() * 0.08, 0.0),
                rect.width() * 0.13,
                egui::Color32::from_rgb(56, 189, 248),
            );
            painter.circle_filled(
                inner.center() + egui::vec2(rect.width() * 0.08, 0.0),
                rect.width() * 0.13,
                tint,
            );
        }
        CompositionClipEffectKind::Vignette => {
            let inner = rect.shrink(rect.width() * 0.14);
            painter.rect_filled(inner, egui::CornerRadius::same(4), tint);
            painter.circle_filled(
                inner.center(),
                rect.width() * 0.18,
                egui::Color32::from_rgb(148, 163, 184),
            );
        }
    }
}

#[derive(Clone)]
struct ClipEffectIntensityDraft {
    original: f32,
    percent: f32,
    changed: bool,
}

fn composition_clip_effects_inspector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some((track_id, effects)) = composition
        .track_id_for_clip(&clip_id)
        .filter(|_| {
            composition
                .video_clips
                .iter()
                .any(|clip| clip.clip_id == clip_id)
                || composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == clip_id)
                || composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == clip_id)
                || composition
                    .graphic_clips
                    .iter()
                    .any(|clip| clip.clip_id == clip_id)
        })
        .map(|track_id| {
            (
                track_id.to_owned(),
                composition
                    .clip_effects
                    .get(&clip_id)
                    .cloned()
                    .unwrap_or_default(),
            )
        })
    else {
        return;
    };
    let composition_id = composition.composition_id.clone();
    let track_locked = composition.track_is_locked(&track_id);
    let active_blend_mode = composition
        .clip_blend_modes
        .get(&clip_id)
        .copied()
        .unwrap_or_default();
    let active_mask = composition.clip_masks.get(&clip_id).cloned();
    let read_only = workspace.composition.read_only();
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(format!("EFFETS APPLIQUÉS · {}", effects.len()))
            .small()
            .strong()
            .color(ACCENT()),
    );
    ui.add_space(6.0);
    if effects.is_empty() {
        ui.label(
            egui::RichText::new("Aucun effet. Choisis-en un dans l’onglet Effects.")
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        );
        return;
    }
    for effect in effects {
        let mut enabled_value = effect.enabled;
        let mut set_enabled = None;
        let mut remove = false;
        egui::Frame::new()
            .fill(PANEL_RAISED())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(effect.kind.label())
                            .size(TEXT_BODY)
                            .strong()
                            .color(TEXT()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled_ui(!track_locked && !read_only, |ui| {
                                ui.checkbox(&mut enabled_value, "")
                            })
                            .inner
                            .changed()
                        {
                            set_enabled = Some(enabled_value);
                        }
                    });
                });
                let draft_id = egui::Id::new((
                    "composition-clip-effect-intensity",
                    &composition_id,
                    &clip_id,
                    &effect.effect_id,
                ));
                let mut draft = ui
                    .data_mut(|data| data.get_temp::<ClipEffectIntensityDraft>(draft_id))
                    .filter(|draft| draft.original.to_bits() == effect.intensity.to_bits())
                    .unwrap_or(ClipEffectIntensityDraft {
                        original: effect.intensity,
                        percent: effect.intensity * 100.0,
                        changed: false,
                    });
                let response = ui.add_enabled(
                    !track_locked && !read_only,
                    egui::Slider::new(&mut draft.percent, 0.0..=100.0)
                        .text("Intensité")
                        .suffix(" %"),
                );
                if response.changed() {
                    draft.changed = true;
                }
                let commit_intensity =
                    draft.changed && (response.drag_stopped() || response.lost_focus());
                ui.data_mut(|data| data.insert_temp(draft_id, draft.clone()));
                if ui
                    .add_enabled(
                        !track_locked && !read_only,
                        egui::Button::new(egui::RichText::new("Supprimer l’effet").small().color(
                            if track_locked || read_only {
                                TEXT_DISABLED()
                            } else {
                                egui::Color32::from_rgb(239, 150, 147)
                            },
                        ))
                        .frame(false),
                    )
                    .clicked()
                {
                    remove = true;
                }
                if commit_intensity {
                    ui.data_mut(|data| {
                        data.insert_temp(
                            draft_id,
                            ClipEffectIntensityDraft {
                                original: draft.percent / 100.0,
                                percent: draft.percent,
                                changed: false,
                            },
                        )
                    });
                }
                if commit_intensity {
                    workspace
                        .composition
                        .apply_edit(TimelineEdit::SetClipEffectIntensity {
                            clip_id: clip_id.clone(),
                            effect_id: effect.effect_id.clone(),
                            intensity: draft.percent / 100.0,
                        });
                }
            });
        if let Some(enabled) = set_enabled {
            workspace
                .composition
                .apply_edit(TimelineEdit::SetClipEffectEnabled {
                    clip_id: clip_id.clone(),
                    effect_id: effect.effect_id.clone(),
                    enabled,
                });
        }
        if remove {
            workspace
                .composition
                .apply_edit(TimelineEdit::RemoveClipEffect {
                    clip_id: clip_id.clone(),
                    effect_id: effect.effect_id,
                });
        }
    }
    if track_locked {
        ui.small("Piste verrouillée : les effets restent en lecture seule.");
    }

    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("FUSION & MASQUE")
            .small()
            .strong()
            .color(ACCENT()),
    );
    ui.add_space(4.0);
    let mut selected_blend = active_blend_mode;
    ui.add_enabled_ui(!track_locked && !read_only, |ui| {
        egui::ComboBox::from_id_salt(("clip-blend-mode", &composition_id, &clip_id))
            .selected_text(selected_blend.label())
            .show_ui(ui, |ui| {
                for mode in CompositionBlendMode::ALL {
                    ui.selectable_value(&mut selected_blend, mode, mode.label());
                }
            });
    });
    if selected_blend != active_blend_mode {
        workspace
            .composition
            .apply_edit(TimelineEdit::SetClipBlendMode {
                clip_id: clip_id.clone(),
                blend_mode: selected_blend,
            });
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let mut mask_enabled = active_mask.is_some();
        if ui
            .add_enabled_ui(!track_locked && !read_only, |ui| {
                ui.checkbox(&mut mask_enabled, "Masque géométrique")
            })
            .inner
            .changed()
        {
            workspace.composition.apply_edit(TimelineEdit::SetClipMask {
                clip_id: clip_id.clone(),
                mask: mask_enabled.then(CompositionClipMask::default),
            });
        }
    });
    if let Some(mut mask) = active_mask {
        let mut mask_changed = false;
        ui.add_enabled_ui(!track_locked && !read_only, |ui| {
            egui::ComboBox::from_id_salt(("clip-mask-shape", &composition_id, &clip_id))
                .selected_text(match mask.shape {
                    ClipMaskShape::Rectangle => "Rectangle",
                    ClipMaskShape::RoundedRect => "Rectangle arrondi",
                    ClipMaskShape::Ellipse => "Ellipse",
                })
                .show_ui(ui, |ui| {
                    mask_changed |= ui
                        .selectable_value(&mut mask.shape, ClipMaskShape::Rectangle, "Rectangle")
                        .changed();
                    mask_changed |= ui
                        .selectable_value(
                            &mut mask.shape,
                            ClipMaskShape::RoundedRect,
                            "Rectangle arrondi",
                        )
                        .changed();
                    mask_changed |= ui
                        .selectable_value(&mut mask.shape, ClipMaskShape::Ellipse, "Ellipse")
                        .changed();
                });
            let resp_w = ui.add(
                egui::Slider::new(&mut mask.width_percent, 10.0..=100.0)
                    .text("Largeur")
                    .suffix(" %"),
            );
            let resp_h = ui.add(
                egui::Slider::new(&mut mask.height_percent, 10.0..=100.0)
                    .text("Hauteur")
                    .suffix(" %"),
            );
            let resp_inv = ui.checkbox(&mut mask.invert, "Inverser le masque");
            mask_changed |= (resp_w.drag_stopped() || resp_w.lost_focus())
                || (resp_h.drag_stopped() || resp_h.lost_focus())
                || resp_inv.changed();
        });
        if mask_changed {
            workspace.composition.apply_edit(TimelineEdit::SetClipMask {
                clip_id: clip_id.clone(),
                mask: Some(mask),
            });
        }
    }
}

fn composition_clip_variations_inspector(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let mut selected_ids = if workspace.composition.selected_clip_ids.is_empty() {
        workspace
            .composition
            .selected_clip_id
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    } else {
        workspace
            .composition
            .selected_clip_ids
            .iter()
            .cloned()
            .collect()
    };
    selected_ids.sort();
    selected_ids.dedup();
    let video_clips = composition
        .video_clips
        .iter()
        .filter(|clip| selected_ids.iter().any(|id| id == &clip.clip_id))
        .collect::<Vec<_>>();
    if video_clips.is_empty() {
        return;
    }
    let clip_ids = video_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .collect::<Vec<_>>();
    let any_track_locked = video_clips
        .iter()
        .any(|clip| composition.track_is_locked(&clip.track_id));
    let read_only = workspace.composition.read_only();
    let variations = [
        (ClipVisualVariation::FlipHorizontal, "Miroir"),
        (ClipVisualVariation::ReframeCrop, "Recadrage +4 %"),
        (ClipVisualVariation::SlowZoom, "Zoom lent"),
        (ClipVisualVariation::SubtleLook, "Look doux"),
        (
            ClipVisualVariation::MuteSourceAudio,
            "Couper l’audio source",
        ),
    ];
    let mut edits = Vec::new();
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new(format!("VARIATIONS DU RUSH · {}", video_clips.len()))
            .small()
            .strong()
            .color(ACCENT()),
    );
    ui.add_space(5.0);
    ui.label(
        egui::RichText::new("Réglages créatifs indépendants par occurrence vidéo.")
            .size(TEXT_SMALL)
            .color(TEXT_MUTED()),
    );
    ui.add_space(5.0);
    ui.horizontal_wrapped(|ui| {
        for (variation, label) in variations {
            let enabled_count = clip_ids
                .iter()
                .filter(|clip_id| composition.clip_variation_is_enabled(clip_id, variation))
                .count();
            let all_enabled = enabled_count == clip_ids.len();
            let mixed = enabled_count > 0 && !all_enabled;
            let button_label = if mixed {
                format!("{label} · Mixte")
            } else {
                label.to_owned()
            };
            let response = ui
                .add_enabled_ui(!any_track_locked && !read_only, |ui| {
                    ui.selectable_label(all_enabled, button_label)
                })
                .inner
                .on_hover_text(if mixed {
                    format!(
                        "État mixte sur {}/{} clips vidéo. Cliquer active la variation sur tous.",
                        enabled_count,
                        clip_ids.len()
                    )
                } else if all_enabled {
                    "Cliquer pour désactiver sur les clips vidéo sélectionnés.".to_owned()
                } else {
                    "Cliquer pour activer sur les clips vidéo sélectionnés.".to_owned()
                });
            if response.clicked() {
                edits.push(TimelineEdit::SetClipVariation {
                    clip_ids: clip_ids.clone(),
                    variation,
                    enabled: !all_enabled,
                });
            }
        }
    });
    if any_track_locked {
        ui.small("Une piste vidéo sélectionnée est verrouillée.");
    }
    if !edits.is_empty() {
        workspace.composition.apply_edits(&edits);
    }
}

fn composition_sequence_list(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
    timeline_layers: bool,
    sequence_drag_enabled: bool,
) {
    let Some(composition) = &editor.active else {
        ui.label(egui::RichText::new("Aucun montage actif").color(TEXT_MUTED()));
        return;
    };
    let mut clips = Vec::new();
    clips.extend(composition.video_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Vidéo", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("VIDÉO · {name}"),
            clip.track_id.clone(),
            composition
                .track_index(&clip.track_id)
                .unwrap_or(usize::MAX),
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .map_or_else(|| "Calque".to_owned(), |track| track.name.clone()),
            clip.start_us,
            clip.duration_us,
        )
    }));
    clips.extend(composition.image_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Image", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("IMAGE · {name}"),
            clip.track_id.clone(),
            composition
                .track_index(&clip.track_id)
                .unwrap_or(usize::MAX),
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .map_or_else(|| "Calque".to_owned(), |track| track.name.clone()),
            clip.start_us,
            clip.duration_us,
        )
    }));
    clips.extend(composition.text_clips.iter().map(|clip| {
        (
            clip.clip_id.clone(),
            format!("TEXTE · {}", clip.text),
            clip.track_id.clone(),
            composition
                .track_index(&clip.track_id)
                .unwrap_or(usize::MAX),
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .map_or_else(|| "Calque".to_owned(), |track| track.name.clone()),
            clip.start_us,
            clip.duration_us,
        )
    }));
    clips.extend(composition.graphic_clips.iter().map(|clip| {
        (
            clip.clip_id.clone(),
            format!("GRAPHISME · {}", clip.label),
            clip.track_id.clone(),
            composition
                .track_index(&clip.track_id)
                .unwrap_or(usize::MAX),
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .map_or_else(|| "Calque".to_owned(), |track| track.name.clone()),
            clip.start_us,
            clip.duration_us,
        )
    }));
    clips.extend(composition.audio_clips.iter().map(|clip| {
        let name = composition
            .asset(&clip.asset_id)
            .map_or("Audio", |asset| asset.name.as_str());
        (
            clip.clip_id.clone(),
            format!("{} · {name}", clip.kind.label()),
            clip.track_id.clone(),
            composition
                .track_index(&clip.track_id)
                .unwrap_or(usize::MAX),
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == clip.track_id)
                .map_or_else(|| "Calque".to_owned(), |track| track.name.clone()),
            clip.start_us,
            clip.duration_us,
        )
    }));
    let sequences = composition
        .sequences
        .iter()
        .map(|sequence| {
            (
                sequence.sequence_id.clone(),
                sequence.name.clone(),
                sequence.clip_ids.clone(),
            )
        })
        .collect::<Vec<_>>();
    if timeline_layers {
        ui.label(
            egui::RichText::new("CALQUES")
                .font(bold_font(ui.ctx(), TEXT_PANEL_TITLE))
                .color(ACCENT()),
        );
        ui.small("Les clips indépendants se déplacent librement; les plans et overlays liés suivent la séquence.");
        clips.sort_by(|left, right| {
            left.3
                .cmp(&right.3)
                .then(left.5.cmp(&right.5))
                .then(left.0.cmp(&right.0))
        });
        if clips.is_empty() {
            ui.label(
                egui::RichText::new(
                    "Les calques apparaîtront ici quand tu ajouteras des éléments.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("studio-timeline-layer-list")
            .show(ui, |ui| {
                for (clip_id, label, _track_id, _track_order, track_name, start_us, duration_us) in
                    clips
                {
                    let selected = editor.is_clip_selected(&clip_id);
                    let text = format!(
                        "{label}\n{track_name} · {:.2}–{:.2} s",
                        start_us.max(0) as f64 / 1_000_000.0,
                        start_us.saturating_add(duration_us).max(0) as f64 / 1_000_000.0,
                    );
                    if ui.selectable_label(selected, text).clicked() {
                        let ctrl_or_shift = ui.input(|i| {
                            i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift
                        });
                        if ctrl_or_shift {
                            editor.toggle_clip_selection(&clip_id);
                        } else {
                            editor.select_clip(Some(clip_id));
                        }
                    }
                }
            });
        return;
    }

    ui.label(
        egui::RichText::new("ORDRE NARRATIF")
            .font(bold_font(ui.ctx(), TEXT_PANEL_TITLE))
            .color(ACCENT()),
    );
    ui.small("Glisse vers la timeline ou réordonne ici; les liens suivent leur plan.");
    let selected_clip_id = editor.selected_clip_id.clone();
    let selected_is_member = selected_clip_id.as_ref().is_some_and(|clip_id| {
        sequences
            .iter()
            .any(|(_, _, members)| members.contains(clip_id))
    });
    let clip_labels = clips
        .iter()
        .map(|(clip_id, label, _, _, _, start_us, duration_us)| {
            (clip_id.clone(), (label.clone(), *start_us, *duration_us))
        })
        .collect::<std::collections::HashMap<_, _>>();
    let clip_track_info = clips
        .iter()
        .map(|(clip_id, _, track_id, _, _, _, _)| {
            (
                clip_id.clone(),
                (track_id.clone(), composition.track_is_locked(track_id)),
            )
        })
        .collect::<std::collections::HashMap<_, _>>();
    let linked_clip_counts = sequences
        .iter()
        .map(|(sequence_id, _, members)| {
            let counts = members
                .iter()
                .map(|clip_id| {
                    let linked_clip_count = composition
                        .linked_clip_group(clip_id)
                        .map(|group| {
                            group
                                .iter()
                                .filter(|member| !members.contains(*member))
                                .count()
                        })
                        .unwrap_or_default();
                    (clip_id.clone(), linked_clip_count)
                })
                .collect::<std::collections::HashMap<_, _>>();
            (sequence_id.clone(), counts)
        })
        .collect::<std::collections::HashMap<_, _>>();

    if sequences.is_empty() {
        ui.add_space(6.0);
        let first_clip = clips.first();
        if selected_clip_id.is_some() {
            if ui
                .button(
                    egui::RichText::new("＋ Créer la séquence depuis la sélection").color(TEXT()),
                )
                .on_hover_text("Le clip sélectionné devient le premier élément narratif.")
                .clicked()
            {
                editor.create_sequence_from_selected_clip();
            }
        } else if let Some((clip_id, label, _, _, _, _, _)) = first_clip {
            if ui
                .button(
                    egui::RichText::new(format!("＋ Créer l’ordre depuis « {} »", label))
                        .color(TEXT()),
                )
                .on_hover_text("Sélectionne ce clip et initialise le plan narratif.")
                .clicked()
            {
                editor.select_clip(Some(clip_id.clone()));
                editor.create_sequence_from_selected_clip();
            }
        } else {
            ui.add_enabled(
                false,
                egui::Button::new("Créer l’ordre depuis le clip sélectionné"),
            );
        }
        ui.add_space(8.0);
        egui::Frame::new()
            .fill(PANEL_HEADER())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(RADIUS_CONTROL)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("💡 Plan narratif").strong().color(ACCENT()));
                ui.add_space(2.0);
                ui.small("Les séquences regroupent vos plans pour les réordonner rapidement.");
                ui.small("Glissez vos plans ou cliquez sur un clip dans la timeline pour construire l’histoire.");
            });
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("studio-composition-sequence-list")
        .show(ui, |ui| {
            for (sequence_id, name, members) in &sequences {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(name)
                            .font(bold_font(ui.ctx(), TEXT_BODY))
                            .color(TEXT()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::Frame::new()
                            .fill(PANEL_HEADER())
                            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                            .corner_radius(RADIUS_CONTROL)
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} {}",
                                        members.len(),
                                        if members.len() == 1 {
                                            "élément"
                                        } else {
                                            "éléments"
                                        }
                                    ))
                                    .small()
                                    .color(TEXT_MUTED()),
                                );
                            });
                    });
                });
                ui.add_space(4.0);
                ui.separator();
                for (index, clip_id) in members.iter().enumerate() {
                    let (label, start_us, duration_us) = clip_labels
                        .get(clip_id)
                        .cloned()
                        .unwrap_or_else(|| ("Clip absent".into(), 0, 0));
                    let (_, source_track_locked) =
                        clip_track_info.get(clip_id).cloned().unwrap_or_default();
                    let linked_clip_count = linked_clip_counts
                        .get(sequence_id)
                        .and_then(|counts| counts.get(clip_id))
                        .copied()
                        .unwrap_or_default();
                    let linked_suffix = match linked_clip_count {
                        0 => String::new(),
                        1 => " · 1 lien".to_owned(),
                        count => format!(" · {count} liens"),
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let selected = editor.is_clip_selected(clip_id);
                        let can_drag = sequence_drag_enabled && !source_track_locked;
                        let minimum_width = (ui.available_width() - 64.0).max(0.0);
                        let (clip_kind, source_label) =
                            label.split_once(" · ").unwrap_or(("", label.as_str()));
                        let title_available_width =
                            (minimum_width - ui.spacing().button_padding.x * 2.0).max(0.0);
                        let number_font = bold_font(ui.ctx(), TEXT_PANEL_TITLE);
                        let body_font = egui::FontId::proportional(TEXT_BODY);
                        let kind_font = bold_font(ui.ctx(), TEXT_SMALL);
                        let source_font = bold_font(ui.ctx(), TEXT_BODY);
                        let kind_color = match clip_kind {
                            "VIDÉO" => CLIP_VIDEO_HEAD(),
                            "IMAGE" => CLIP_IMAGE_HEAD(),
                            "TEXTE" => CLIP_TEXT_HEAD(),
                            "AUDIO" | "Voix off" | "Musique" | "Effet sonore" => CLIP_AUDIO_HEAD(),
                            _ => TEXT_MUTED(),
                        };
                        let make_title_job = |source: &str| {
                            let mut title = egui::text::LayoutJob::default();
                            title.halign = egui::Align::Min;
                            title.append(
                                &format!("{:02}", index + 1),
                                0.0,
                                egui::text::TextFormat::simple(number_font.clone(), ACCENT()),
                            );
                            title.append(
                                "  ",
                                0.0,
                                egui::text::TextFormat::simple(body_font.clone(), TEXT()),
                            );
                            if !clip_kind.is_empty() {
                                title.append(
                                    clip_kind,
                                    0.0,
                                    egui::text::TextFormat::simple(kind_font.clone(), kind_color),
                                );
                                title.append(
                                    " · ",
                                    0.0,
                                    egui::text::TextFormat::simple(body_font.clone(), TEXT_MUTED()),
                                );
                            }
                            title.append(
                                source,
                                0.0,
                                egui::text::TextFormat::simple(source_font.clone(), TEXT()),
                            );
                            title
                        };
                        let (display_source_label, title_truncated) = ui.fonts_mut(|fonts| {
                            ellipsize_by_grapheme(source_label, title_available_width, |source| {
                                fonts.layout_job(make_title_job(source)).size().x
                            })
                        });
                        let mut row_text = make_title_job(&display_source_label);
                        row_text.halign = egui::Align::Min;
                        row_text.append(
                            "\n",
                            0.0,
                            egui::text::TextFormat::simple(
                                egui::FontId::proportional(TEXT_SMALL),
                                TEXT_MUTED(),
                            ),
                        );
                        row_text.append(
                            "DÉBUT ",
                            0.0,
                            egui::text::TextFormat::simple(
                                bold_font(ui.ctx(), TEXT_SMALL),
                                TEXT_MUTED(),
                            ),
                        );
                        row_text.append(
                            &format!("{:.2} s", start_us.max(0) as f64 / 1_000_000.0),
                            0.0,
                            egui::text::TextFormat::simple(
                                egui::FontId::proportional(TEXT_SMALL),
                                TEXT(),
                            ),
                        );
                        row_text.append(
                            "   DURÉE ",
                            0.0,
                            egui::text::TextFormat::simple(
                                bold_font(ui.ctx(), TEXT_SMALL),
                                TEXT_MUTED(),
                            ),
                        );
                        row_text.append(
                            &format!("{:.2} s", duration_us.max(0) as f64 / 1_000_000.0),
                            0.0,
                            egui::text::TextFormat::simple(
                                egui::FontId::proportional(TEXT_SMALL),
                                TEXT(),
                            ),
                        );
                        if !linked_suffix.is_empty() {
                            row_text.append(
                                &linked_suffix,
                                0.0,
                                egui::text::TextFormat::simple(
                                    egui::FontId::proportional(TEXT_SMALL),
                                    TEXT_MUTED(),
                                ),
                            );
                        }
                        let label_response = sequence_clip_drag_label(
                            ui,
                            selected,
                            egui::WidgetText::from(row_text),
                            minimum_width,
                            can_drag,
                        );
                        #[cfg(test)]
                        ui.ctx().data_mut(|data| {
                            data.insert_temp(
                                egui::Id::new(("sequence-drag-test-row", clip_id.as_str())),
                                label_response.rect,
                            )
                        });
                        if label_response.clicked() {
                            let ctrl_or_shift = ui.input(|i| {
                                i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift
                            });
                            if ctrl_or_shift {
                                editor.toggle_clip_selection(clip_id);
                            } else {
                                editor.select_clip(Some(clip_id.clone()));
                            }
                        }
                        if can_drag {
                            begin_sequence_clip_drag(
                                ui.ctx(),
                                &label_response,
                                SequenceClipDragPayload {
                                    sequence_id: sequence_id.clone(),
                                    clip_id: clip_id.clone(),
                                    timeline_grab_offset_us: None,
                                },
                            );
                        }
                        if can_drag {
                            label_response
                                .clone()
                                .on_hover_cursor(egui::CursorIcon::Grab);
                        } else if source_track_locked {
                            label_response
                                .clone()
                                .on_hover_cursor(egui::CursorIcon::NotAllowed);
                        }
                        let blocked_reason = if source_track_locked {
                            Some("Déverrouille la piste source pour déplacer ce clip.")
                        } else if !sequence_drag_enabled {
                            Some("Les déplacements sont désactivés pendant cette opération.")
                        } else {
                            None
                        };
                        let hover_text = match (title_truncated, blocked_reason) {
                            (true, Some(reason)) => Some(format!("{label}\n\n{reason}")),
                            (true, None) => Some(label.clone()),
                            (false, Some(reason)) => Some(reason.to_owned()),
                            (false, None) => None,
                        };
                        if let Some(hover_text) = hover_text {
                            label_response.clone().on_hover_text(hover_text);
                        }

                        let dropped_sequence_clip =
                            egui::DragAndDrop::payload::<SequenceClipDragPayload>(ui.ctx())
                                .as_deref()
                                .cloned();
                        let released = ui.ctx().input(|input| {
                            input.pointer.button_released(egui::PointerButton::Primary)
                        });
                        let sequence_drag_cancelled = ui.ctx().data(|data| {
                            data.get_temp::<bool>(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID))
                                .unwrap_or(false)
                        });
                        if let Some(drag) = dropped_sequence_clip.filter(|drag| {
                            sequence_drag_enabled
                                && !sequence_drag_cancelled
                                && drag.sequence_id == *sequence_id
                                && drag.clip_id != *clip_id
                        }) && released
                            && label_response.hovered()
                        {
                            let after_target =
                                label_response
                                    .interact_pointer_pos()
                                    .is_some_and(|position| {
                                        position.y > label_response.rect.center().y
                                    });
                            if let Some(target_index) = sequence_drop_index_near_member(
                                members,
                                &drag.clip_id,
                                clip_id,
                                after_target,
                            ) && let Some((target_track_id, _)) =
                                clip_track_info.get(&drag.clip_id)
                                && sequence_drop_index_at_member(members, &drag.clip_id)
                                    != Some(target_index)
                            {
                                editor.move_sequence_clip(
                                    sequence_id,
                                    &drag.clip_id,
                                    target_index,
                                    target_track_id,
                                );
                            }
                        }
                        if ui
                            .add_enabled(
                                index > 0,
                                egui::Button::new("↑")
                                    .small()
                                    .min_size(egui::vec2(26.0, 28.0))
                                    .corner_radius(RADIUS_CONTROL),
                            )
                            .on_hover_text("Monter dans l’ordre narratif")
                            .clicked()
                        {
                            editor.reorder_sequence_clip(sequence_id, clip_id, index - 1);
                        }
                        if ui
                            .add_enabled(
                                index + 1 < members.len(),
                                egui::Button::new("↓")
                                    .small()
                                    .min_size(egui::vec2(26.0, 28.0))
                                    .corner_radius(RADIUS_CONTROL),
                            )
                            .on_hover_text("Descendre dans l’ordre narratif")
                            .clicked()
                        {
                            editor.reorder_sequence_clip(sequence_id, clip_id, index + 1);
                        }
                    });
                    ui.add_space(4.0);
                }
            }
        });
    if !selected_is_member
        && let Some(sequence_id) = sequences.first().map(|(sequence_id, _, _)| sequence_id)
    {
        ui.add_enabled(
            selected_clip_id.is_some(),
            egui::Button::new("Ajouter le clip sélectionné à la séquence"),
        )
        .on_hover_text("Le clip est ajouté en fin de séquence; les débuts sont synchronisés.")
        .clicked()
        .then(|| editor.add_selected_clip_to_sequence(sequence_id));
    }
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(super) fn composition_assets_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    list_id: &'static str,
    reference_layout: bool,
    opentoonz_action_requested: &mut Option<String>,
    vectorize_action_requested: &mut Option<super::app_state::VectorizeStudioAction>,
    vectorize_svg_offer: &mut Option<super::app_state::VectorizeSvgOffer>,
) {
    media_assets::composition_assets_panel_ui(
        ui,
        ctx,
        editor,
        list_id,
        reference_layout,
        opentoonz_action_requested,
        vectorize_action_requested,
        vectorize_svg_offer,
    );
}

pub(super) fn preview_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    compact: bool,
    height_budget: f32,
) -> Option<egui::Rect> {
    let control_width = (ui.available_width() - 16.0).max(0.0);
    let show_panel_menu =
        editor_ui.view == EditingStudioView::Timeline && workspace.composition.active.is_some();
    let compact_controls = control_width < 460.0;
    let panel_menu_size = if compact_controls {
        egui::vec2(28.0, 28.0)
    } else {
        egui::vec2(36.0, 30.0)
    };
    let fullscreen_size = preview_fullscreen_button_size(compact_controls);
    let control_gap = transport_control_gap(compact_controls);
    let mut preview_rect = None;
    let mut transport_rect = egui::Rect::NOTHING;
    panel_with_margin(ui, 0, |ui| {
        const PREVIEW_HEADER_ROW_HEIGHT: f32 = 38.0;
        const PREVIEW_VERTICAL_GAP: f32 = 6.0;
        const TRANSPORT_ROW_HEIGHT: f32 = 30.0;
        ui.spacing_mut().item_spacing.y = 0.0;
        let dimensions = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| format!("{} × {}", composition.width, composition.height));
        let small_font = ui_font(ui.ctx(), TEXT_SMALL);
        let button_font = ui.style().text_styles[&egui::TextStyle::Button].clone();
        let chronology_title = workspace
            .composition
            .active
            .as_ref()
            .filter(|active| {
                workspace.composition.compositions.len() > 1
                    || active.name.starts_with("Chronologie")
            })
            .map(|active| {
                workspace
                    .composition
                    .chronology_display_name(&active.composition_id)
            });
        let preview_title = chronology_title.map_or_else(
            || {
                if compact_controls {
                    "Aperçu".to_owned()
                } else {
                    "Aperçu du montage".to_owned()
                }
            },
            |name| {
                if compact_controls {
                    name
                } else {
                    format!("Lecteur · {name}")
                }
            },
        );
        let title_width = ui
            .painter()
            .layout_no_wrap(
                preview_title.to_owned(),
                ui_font(ui.ctx(), TEXT_PANEL_TITLE),
                TEXT(),
            )
            .size()
            .x
            + 8.0;
        let group_spacing = ui.spacing().item_spacing.x;
        let left_group_width = title_width
            + dimensions.as_ref().map_or(0.0, |dimensions| {
                ui.painter()
                    .layout_no_wrap(dimensions.clone(), small_font.clone(), TEXT_MUTED())
                    .size()
                    .x
            });
        let left_group_width = left_group_width
            + if dimensions.is_some() {
                group_spacing + format_controls::preview_header_width(compact_controls)
            } else {
                0.0
            };
        let selection_label = if editor_ui.context_share.is_busy() {
            "Préparation…".to_owned()
        } else {
            let selection = workspace.composition.timeline_share_selection();
            let target_count = selection
                .snapshot()
                .as_ref()
                .map_or(0, |snapshot| snapshot.targets.len());
            composition_selection_share_label(selection.enabled(), target_count)
        };
        let selection_button_width = ui
            .painter()
            .layout_no_wrap(selection_label, button_font, TEXT())
            .size()
            .x
            + ui.spacing().button_padding.x * 2.0;
        let fixed_action_width = 32.0 * 2.0 + group_spacing;
        let action_group_width = fixed_action_width
            + if compact && editor_ui.view == EditingStudioView::Rhythm {
                selection_button_width + group_spacing
            } else {
                0.0
            };
        let preview_panel_width = ui.available_width();
        let header_rows: usize =
            if preview_panel_width >= left_group_width + action_group_width + group_spacing {
                1
            } else if preview_panel_width >= action_group_width || !compact {
                2
            } else {
                3
            };
        let header_height = header_rows as f32 * PREVIEW_HEADER_ROW_HEIGHT
            + header_rows.saturating_sub(1) as f32 * PREVIEW_VERTICAL_GAP;
        let header_band = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(preview_panel_width, header_height),
        );
        ui.painter()
            .rect_filled(header_band, egui::CornerRadius::ZERO, PANEL_HEADER());
        ui.painter().line_segment(
            [header_band.left_bottom(), header_band.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
        let header_row_size = egui::vec2(preview_panel_width, PREVIEW_HEADER_ROW_HEIGHT);

        if header_rows == 1 {
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::left_to_right(egui::Align::Center),
                |row| {
                    preview_header_identity(
                        row,
                        workspace,
                        dimensions.as_deref(),
                        compact_controls,
                        &preview_title,
                    );
                    row.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |actions| {
                            preview_header_actions(
                                actions,
                                ctx,
                                workspace,
                                editor_ui,
                                project_title,
                                compact,
                                true,
                            );
                        },
                    );
                },
            );
        } else {
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::left_to_right(egui::Align::Center),
                |row| {
                    preview_header_identity(
                        row,
                        workspace,
                        dimensions.as_deref(),
                        compact_controls,
                        &preview_title,
                    )
                },
            );
            ui.add_space(PREVIEW_VERTICAL_GAP);
            ui.allocate_ui_with_layout(
                header_row_size,
                egui::Layout::right_to_left(egui::Align::Center),
                |actions| {
                    preview_header_actions(
                        actions,
                        ctx,
                        workspace,
                        editor_ui,
                        project_title,
                        compact && header_rows == 2,
                        true,
                    );
                },
            );
            if header_rows == 3 && editor_ui.view == EditingStudioView::Rhythm {
                ui.add_space(PREVIEW_VERTICAL_GAP);
                ui.allocate_ui_with_layout(
                    header_row_size,
                    egui::Layout::right_to_left(egui::Align::Center),
                    |actions| {
                        composition_selection_share_controls(
                            actions,
                            workspace,
                            editor_ui,
                            project_title,
                        );
                    },
                );
            }
        }

        let feedback_height_before = ui.available_height();
        editor_ui
            .context_share
            .feedback_ui(ui, ctx, &ShareSurface::CompositionShareMenu);
        if compact {
            editor_ui
                .context_share
                .feedback_ui(ui, ctx, &ShareSurface::CompositionSelection);
        }
        let feedback_height = (feedback_height_before - ui.available_height()).max(0.0);
        let has_share_feedback = feedback_height > 0.5;
        if has_share_feedback {
            ui.add_space(4.0);
        }
        ui.add_space(PREVIEW_VERTICAL_GAP);
        let composition_has_content =
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| {
                    !composition.video_clips.is_empty()
                        || !composition.image_clips.is_empty()
                        || !composition.text_clips.is_empty()
                        || !composition.quiz_clips.is_empty()
                        || !composition.audio_clips.is_empty()
                        || !composition.text_audio.motion_elements.is_empty()
                });
        let media_loading = workspace.player.composition_media_loading();
        let player_error = workspace.reader_error().map(str::to_owned);
        let motion_cache_status = workspace.player.motion_cache_status().map(str::to_owned);
        let panel_edge_height = 0.0_f32;
        let feedback_gap = if has_share_feedback { 4.0 } else { 0.0 };
        let footer_height = PREVIEW_VERTICAL_GAP + TRANSPORT_ROW_HEIGHT;
        let height_limited_preview = (height_budget
            - panel_edge_height
            - header_height
            - feedback_height
            - feedback_gap
            - PREVIEW_VERTICAL_GAP
            - footer_height
            - 2.0)
            .max(0.0);
        let visible_preview_space = ui
            .available_rect_before_wrap()
            .intersect(ui.clip_rect())
            .height();
        let available_preview_height = (visible_preview_space - footer_height).max(0.0);
        let preview_height = height_limited_preview.min(available_preview_height);
        let canvas_width = ui.available_width();
        let (preview_area, _) = ui.allocate_exact_size(
            egui::vec2(canvas_width, preview_height),
            egui::Sense::hover(),
        );
        if composition_has_content {
            let aspect = workspace
                .composition
                .active
                .as_ref()
                .map(|composition| composition.width as f32 / composition.height.max(1) as f32)
                .unwrap_or(16.0 / 9.0);
            let width = canvas_width.min(preview_height * aspect).max(1.0);
            let height = (width / aspect).min(preview_height);
            let video_rect =
                egui::Rect::from_center_size(preview_area.center(), egui::vec2(width, height))
                    .intersect(preview_area);
            if video_rect.is_positive() && video_rect.width() >= 40.0 && video_rect.height() >= 40.0
            {
                ui.painter().rect_filled(
                    video_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    PLAYER_BG(),
                );
                let subrender_preview = workspace.subrender_preview.as_ref().filter(|asset| {
                    workspace.project_id == asset.project_id
                        && workspace
                            .composition
                            .active
                            .as_ref()
                            .is_some_and(|composition| {
                                composition.composition_id == asset.composition_id
                                    && composition.revision == asset.revision
                                    && workspace.composition.edit_revision() == asset.edit_revision
                            })
                });
                if let Some(composition) = workspace.composition.active.as_ref() {
                    if subrender_preview.is_some() {
                        workspace.player.paint_review(ui.painter(), video_rect);
                    } else {
                        workspace.player.paint_composition(
                            ui.painter(),
                            video_rect,
                            composition,
                            workspace.composition.playhead_us,
                            workspace.composition.temporary_solo_track_id(),
                        );
                    }
                }
                ui.painter().rect_stroke(
                    video_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Stroke::new(1.0, SEPARATOR()),
                    egui::StrokeKind::Inside,
                );
                preview_rect = Some(video_rect);
                if subrender_preview.is_some() {
                    preview_status_overlay(
                        ui,
                        video_rect,
                        "Rendu test en boucle",
                        "Lecture du MP4 isolé · raccourcis de timeline actifs",
                        false,
                    );
                } else if let Some((label, message, is_error)) = preview_status_message(
                    media_loading,
                    player_error.as_deref(),
                    motion_cache_status.as_deref(),
                ) {
                    preview_status_overlay(ui, video_rect, label, message, is_error);
                }
                if !workspace.composition.read_only()
                    && ctx
                        .input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                    && let Some(payload) = egui::DragAndDrop::payload::<EffectDragPayload>(ctx)
                        .as_deref()
                        .copied()
                    && let Some(pos) = ctx.input(|input| input.pointer.interact_pos())
                    && video_rect.contains(pos)
                {
                    let target_clip_id = workspace
                        .composition
                        .selected_clip_id
                        .clone()
                        .filter(|id| {
                            workspace.composition.active.as_ref().is_some_and(|comp| {
                                comp.video_clips
                                    .iter()
                                    .any(|c| &c.clip_id == id && !comp.track_is_locked(&c.track_id))
                                    || comp.image_clips.iter().any(|c| {
                                        &c.clip_id == id && !comp.track_is_locked(&c.track_id)
                                    })
                            })
                        })
                        .or_else(|| {
                            let playhead_us = workspace.composition.playhead_us;
                            workspace.composition.active.as_ref().and_then(|comp| {
                                comp.video_clips
                                    .iter()
                                    .find(|c| {
                                        c.start_us <= playhead_us
                                            && playhead_us <= c.start_us + c.duration_us
                                            && !comp.track_is_locked(&c.track_id)
                                    })
                                    .map(|c| c.clip_id.clone())
                                    .or_else(|| {
                                        comp.image_clips
                                            .iter()
                                            .find(|c| {
                                                c.start_us <= playhead_us
                                                    && playhead_us <= c.start_us + c.duration_us
                                                    && !comp.track_is_locked(&c.track_id)
                                            })
                                            .map(|c| c.clip_id.clone())
                                    })
                            })
                        });
                    if let Some(clip_id) = target_clip_id {
                        let already_has =
                            workspace.composition.active.as_ref().is_some_and(|comp| {
                                comp.clip_effects.get(&clip_id).is_some_and(|effects| {
                                    effects.iter().any(|e| e.kind == payload.kind)
                                })
                            });
                        if !already_has {
                            let _ = workspace
                                .composition
                                .apply_edit(TimelineEdit::AddClipEffect {
                                    clip_id: clip_id.clone(),
                                    effect_id: uuid::Uuid::new_v4().to_string(),
                                    kind: payload.kind,
                                    intensity: 1.0,
                                });
                        }
                        workspace.composition.select_timeline_clip(&clip_id);
                    }
                }
            } else {
                preview_rect = None;
            }
        } else {
            ui.painter().rect_filled(
                preview_area,
                egui::CornerRadius::same(RADIUS_CLIP),
                PLAYER_BG(),
            );
            ui.painter().rect_stroke(
                preview_area,
                egui::CornerRadius::same(RADIUS_CLIP),
                egui::Stroke::new(1.0, SEPARATOR()),
                egui::StrokeKind::Inside,
            );
            let audio_only = workspace.composition.active.as_ref().is_some_and(|c| {
                !c.audio_clips.is_empty()
                    && c.video_clips.is_empty()
                    && c.image_clips.is_empty()
                    && c.text_clips.is_empty()
            });
            let (message, icon) = if audio_only {
                ("Lecture audio seule", "🎵")
            } else {
                ("Ajoute une vidéo pour démarrer l’aperçu", "🎬")
            };
            ui.painter().text(
                preview_area.center(),
                egui::Align2::CENTER_CENTER,
                format!("{icon}  {message}"),
                ui_font(ui.ctx(), TEXT_BODY),
                TEXT_MUTED(),
            );
        }
        ui.add_space(PREVIEW_VERTICAL_GAP);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            transport_rect = transport_controls(
                ui,
                ctx,
                workspace,
                control_width,
                show_panel_menu,
                compact_controls,
                panel_menu_size,
            );
        });
    });
    let fullscreen_button_rect = if show_panel_menu {
        egui::Rect::from_min_size(
            egui::pos2(
                transport_rect.right() - panel_menu_size.x - control_gap - fullscreen_size.x,
                transport_rect.center().y - fullscreen_size.y * 0.5,
            ),
            fullscreen_size,
        )
    } else {
        egui::Rect::from_min_size(
            egui::pos2(
                transport_rect.right() - fullscreen_size.x,
                transport_rect.center().y - fullscreen_size.y * 0.5,
            ),
            fullscreen_size,
        )
    };
    let mut fullscreen_button_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("timeline-preview-fullscreen-button")
            .max_rect(fullscreen_button_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    preview_fullscreen_button(&mut fullscreen_button_ui, ctx, compact_controls);

    if show_panel_menu {
        let button_rect = egui::Rect::from_min_size(
            egui::pos2(
                transport_rect.right() - panel_menu_size.x,
                transport_rect.center().y - panel_menu_size.y * 0.5,
            ),
            panel_menu_size,
        );
        let mut button_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("timeline-panel-menu-button")
                .max_rect(button_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        panel_menu::timeline_panel_menu_button(&mut button_ui, ctx, editor_ui, panel_menu_size);
    }
    preview_rect
        .map(|rect| rect.intersect(ui.max_rect()))
        .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0)
}

fn preview_fullscreen_button_size(compact_controls: bool) -> egui::Vec2 {
    if compact_controls {
        egui::vec2(26.0, 28.0)
    } else {
        egui::vec2(28.0, 28.0)
    }
}

fn transport_control_gap(compact_controls: bool) -> f32 {
    if compact_controls { 4.0 } else { 6.0 }
}

fn preview_fullscreen_button(ui: &mut egui::Ui, ctx: &egui::Context, compact_controls: bool) {
    let fullscreen = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
    let (icon, label) = if fullscreen {
        (
            crate::shell_icons::Icon::FullscreenExit,
            "Quitter le plein écran",
        )
    } else {
        (
            crate::shell_icons::Icon::FullscreenEnter,
            "Passer en plein écran",
        )
    };
    if crate::shell_icons::action_icon_button(
        ui,
        icon,
        true,
        label,
        label,
        preview_fullscreen_button_size(compact_controls),
    )
    .clicked()
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
    }
}

fn preview_header_identity(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    dimensions: Option<&str>,
    compact: bool,
    title: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new(title)
                .size(TEXT_PANEL_TITLE)
                .strong()
                .color(TEXT()),
        );
        if let Some(dimensions) = dimensions {
            egui::Frame::new()
                .fill(PANEL_RAISED())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
                .inner_margin(egui::Margin::symmetric(6, 2))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(dimensions)
                            .size(TEXT_MONO)
                            .color(ACCENT()),
                    );
                });
            format_controls::preview_format_selector(ui, workspace, compact);
            format_controls::preview_video_fit_selector(ui, workspace, compact);
        }
    });
}


include!("editing_studio_composition_ui/timeline_and_inspector_part2.rs");
