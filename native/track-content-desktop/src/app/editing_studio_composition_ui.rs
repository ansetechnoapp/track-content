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
mod chronology_tabs;
#[path = "editing_studio_composition_ui/clip_context_menu.rs"]
mod clip_context_menu;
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
mod track_controls;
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

fn timeline_track_layout(composition: &Composition) -> Vec<TimelineTrack> {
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

    if let Some(revision_id) = target_revision_id {
        if revision_id != workspace.design.selected_revision_id {
            workspace.select_design_revision_from_timeline(&revision_id);
            ctx.request_repaint();
        }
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
                } else if !compact && !titlebar_carries_header {
                    if let Some(composition) = &workspace.composition.active {
                        ui.label(
                            egui::RichText::new(&composition.name)
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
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
    if workspace.composition.active.is_none() {
        return None;
    }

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
                                    EditingStudioCompactCompositionPane::Quiz,
                                    "Quiz",
                                    "Templates de quiz vidéo interactifs et paramétriques",
                                ),
                                (
                                    EditingStudioCompactCompositionPane::Template,
                                    "Templates",
                                    "Templates motion design et briques réutilisables",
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
                                    EditingStudioCompactCompositionPane::Quiz => {
                                        Some(EditingStudioCompositionPanel::Quiz)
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
                            EditingStudioCompactCompositionPane::Quiz
                            | EditingStudioCompactCompositionPane::Template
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
                ); 7] = [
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
                        EditingStudioCompositionPanel::Quiz,
                        "Quiz",
                        "Templates de quiz vidéo interactifs et paramétriques",
                    ),
                    (
                        EditingStudioCompositionPanel::Template,
                        "Template",
                        "Templates motion design et briques réutilisables",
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
                            EditingStudioCompositionPanel::Quiz => "QUIZ",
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
                        super::editing_studio_media_sourcing::media_sourcing_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            &workspace.project_id,
                            &mut editor_ui.media_sourcing,
                        );
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            if expanded_timeline {
                                "studio-timeline-media-list"
                            } else {
                                "studio-composition-media-list"
                            },
                            show_composition_tabs,
                            &mut editor_ui.opentoonz_action_requested,
                            &mut editor_ui.vectorize_action_requested,
                            &mut editor_ui.vectorize_svg_offer,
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
                    EditingStudioCompositionPanel::Quiz => {
                        super::editing_studio_quiz_ui::templates_panel(ui, ctx, workspace)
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
                        let selected = editor.is_clip_selected(&clip_id);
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
                                editor.toggle_clip_selection(&clip_id);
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
    let drop_zone_rect = ui.available_rect_before_wrap().intersect(ui.clip_rect());
    let can_import = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let (pointer, hovered_files, dropped_files) = read_os_file_drop_input(ctx);
    let pointer_in_drop_zone = pointer.is_some_and(|pointer| drop_zone_rect.contains(pointer));
    let drop_hovered = media_import_drop_hovered(can_import, hovered_files, pointer_in_drop_zone);

    if reference_layout {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let count = editor.active.as_ref().map_or(0, |c| c.assets.len());
            ui.label(
                egui::RichText::new(format!("SOURCES DU PROJET ({count})"))
                    .small()
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                composition_import_menu(ui, ctx, editor, true, opentoonz_action_requested)
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("MÉDIAS DE LA COMPOSITION")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(8.0);
            composition_import_menu(ui, ctx, editor, false, opentoonz_action_requested);
        });
        ui.separator();
        ui.add_space(6.0);
    }

    let assets = editor
        .active
        .as_ref()
        .map(|composition| composition.assets.clone());
    let mut rendered_empty_reference_card = false;
    if let Some(assets) = assets {
        let active_composition_id = editor
            .active
            .as_ref()
            .map(|composition| composition.composition_id.as_str());
        if let Some(offer) = vectorize_svg_offer.as_ref().filter(|offer| {
            offer.project_id == editor.project_id
                && active_composition_id == Some(offer.composition_id.as_str())
        }) {
            let offer_path = std::path::PathBuf::from(offer.path.clone());
            let offer_sha256 = offer.sha256.clone();
            egui::Frame::new()
                .fill(STATUS_ACCENT_BG())
                .stroke(egui::Stroke::new(1.0, ACCENT()))
                .corner_radius(egui::CornerRadius::same(5))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("SVG Vectorize vérifié")
                                .small()
                                .strong()
                                .color(ACCENT()),
                        );
                        ui.label("Ajoute-le aux médias, puis glisse-le sur la timeline.");
                        let add = ui
                            .add_enabled(
                                !editor.read_only() && !editor.media_import_pending(),
                                egui::Button::new("Ajouter aux médias").small(),
                            )
                            .clicked();
                        if add
                            && editor.request_image_asset_import_from_path(
                                offer_path,
                                Some(offer_sha256),
                                ctx,
                            )
                        {
                            vectorize_svg_offer.take();
                        }
                    });
                });
            ui.add_space(6.0);
        }
        if assets.is_empty() {
            if reference_layout {
                empty_media_import_card(ui, ctx, editor, drop_hovered);
                rendered_empty_reference_card = true;
            } else {
                ui.strong("Aucun média importé dans ce montage");
                ui.add_space(5.0);
                ui.label("Les sources ajoutées seront copiées dans le projet actif (ou glisse-dépose des fichiers ici).");
            }
        } else {
            editor.refresh_asset_path_status(&assets, ctx);
            let asset_filter = if reference_layout {
                let filter = media_assets::kind_filter(ui, &assets);
                ui.add_space(5.0);
                filter
            } else {
                media_assets::MediaAssetFilter::All
            };
            editor
                .selected_media_asset_ids
                .retain(|asset_id| assets.iter().any(|asset| asset.asset_id == *asset_id));
            let selected_image_ids = assets
                .iter()
                .filter(|asset| {
                    asset.kind == CompositionAssetKind::Image
                        && editor.selected_media_asset_ids.contains(&asset.asset_id)
                })
                .map(|asset| asset.asset_id.clone())
                .collect::<Vec<_>>();
            if selected_image_ids.len() >= 2 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} images sélectionnées",
                            selected_image_ids.len()
                        ))
                        .small()
                        .color(TEXT_MUTED()),
                    );
                    if ui
                        .add_enabled(
                            !editor.read_only() && !editor.media_import_pending(),
                            egui::Button::new("🎞️ Créer un séquenceur d’images")
                                .small()
                                .fill(CLIP_SEQUENCER_BODY())
                                .stroke(egui::Stroke::new(1.0, CLIP_SEQUENCER_HEAD())),
                        )
                        .on_hover_text(
                            "Crée un conteneur éditable avec ces images, dans leur ordre d’affichage.",
                        )
                        .clicked()
                    {
                        editor.create_image_sequencer(&selected_image_ids);
                    }
                    ui.small("Ctrl/Cmd-clic pour ajouter ou retirer une image de la sélection.");
                });
                ui.add_space(4.0);
            }

            egui::ScrollArea::vertical()
                .id_salt(list_id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if reference_layout {
                        ui.set_width((ui.available_width() - 7.0).max(0.0));
                    }
                    for asset in assets
                        .into_iter()
                        .filter(|asset| asset_filter.accepts(asset.kind))
                    {
                        let path_checked =
                            editor.asset_path_status_checked(&asset.asset_id, &asset.path);
                        let path_status = editor.asset_path_unavailable(&asset.asset_id, &asset.path);
                        if path_checked && path_status.is_none() {
                            match asset.kind {
                                CompositionAssetKind::Image => {
                                    editor.request_image_preview(&asset.asset_id, &asset.path, ctx)
                                }
                                CompositionAssetKind::Video => {
                                    editor.request_video_preview(&asset.asset_id, &asset.path, 0, ctx)
                                }
                                CompositionAssetKind::Audio => {
                                    if let Some(path) = asset.waveform_path.as_deref() {
                                        editor.request_waveform_preview(&asset.asset_id, path, ctx);
                                    }
                                }
                            }
                        }
                        let texture = if !path_checked || path_status.is_some() {
                            None
                        } else {
                            match asset.kind {
                                CompositionAssetKind::Image | CompositionAssetKind::Video => {
                                    editor.video_preview_texture(&asset.asset_id).cloned()
                                }
                                CompositionAssetKind::Audio => {
                                    editor.waveform_texture(&asset.asset_id).cloned()
                                }
                            }
                        };
                        let is_unavailable = path_status.is_some();
                        let is_media_selected = editor
                            .selected_media_asset_ids
                            .contains(&asset.asset_id);
                        let confirming_removal = editor.pending_missing_asset_removal()
                            == Some(asset.asset_id.as_str());
                        let dependent_clip_count = editor.active.as_ref().map_or(0, |composition| {
                            composition
                                .video_clips
                                .iter()
                                .filter(|clip| clip.asset_id == asset.asset_id)
                                .count()
                                + composition
                                    .image_clips
                                    .iter()
                                    .filter(|clip| clip.asset_id == asset.asset_id)
                                    .count()
                                + composition
                                    .audio_clips
                                    .iter()
                                    .filter(|clip| clip.asset_id == asset.asset_id)
                                    .count()
                        });
                        let drag_id = egui::Id::new((
                            "studio-media-asset-drag",
                            list_id,
                            asset.asset_id.as_str(),
                        ));
                        if !is_unavailable {
                            // Reserve the card's z-order before its child actions. Re-registering
                            // this same ID after the frame lets the add button and Vectorize
                            // control win hit-testing over the full-card drag target.
                            ui.interact(
                                egui::Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
                                drag_id,
                                egui::Sense::hover(),
                            );
                        }
                        let mut thumbnail_rect = egui::Rect::NOTHING;
                        let card = egui::Frame::new()
                            .fill(if is_unavailable {
                                STATUS_ERROR_BG()
                            } else {
                                PANEL_RAISED()
                            })
                            .stroke(egui::Stroke::new(
                                if is_media_selected { 2.0 } else { 1.0 },
                                if is_unavailable {
                                    WARNING()
                                } else if is_media_selected {
                                    CLIP_SEQUENCER_HEAD()
                                } else {
                                    SEPARATOR()
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(RADIUS_CLIP))
                            .inner_margin(if reference_layout {
                                egui::Margin {
                                    left: 12,
                                    right: 6,
                                    top: 6,
                                    bottom: 6,
                                }
                            } else {
                                egui::Margin::same(7)
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (allocated_thumbnail_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(72.0, if reference_layout { 66.0 } else { 56.0 }),
                                        egui::Sense::hover(),
                                    );
                                    thumbnail_rect = allocated_thumbnail_rect;
                                    ui.painter().rect_filled(
                                        allocated_thumbnail_rect,
                                        egui::CornerRadius::same(3),
                                        CANVAS(),
                                    );
                                    if let Some(texture) = &texture {
                                        let size = texture.size_vec2();
                                        let scale = (allocated_thumbnail_rect.width()
                                            / size.x.max(1.0))
                                        .min(
                                            allocated_thumbnail_rect.height() / size.y.max(1.0),
                                        );
                                        let image_rect = egui::Rect::from_center_size(
                                            allocated_thumbnail_rect.center(),
                                            size * scale,
                                        );
                                        ui.painter().image(
                                            texture.id(),
                                            image_rect,
                                            egui::Rect::from_min_max(
                                                egui::Pos2::ZERO,
                                                egui::pos2(1.0, 1.0),
                                            ),
                                            TEXTURE_TINT(),
                                        );
                                    } else {
                                        let placeholder = match asset.kind {
                                            CompositionAssetKind::Image => "IMAGE",
                                            CompositionAssetKind::Video => "VIDÉO",
                                            CompositionAssetKind::Audio => "AUDIO",
                                        };
                                        ui.painter().text(
                                            allocated_thumbnail_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            placeholder,
                                            ui_font(ui.ctx(), TEXT_SMALL),
                                            TEXT_MUTED(),
                                        );
                                    }
                                    if is_unavailable {
                                        let badge_center = allocated_thumbnail_rect.right_top()
                                            + egui::vec2(-9.0, 9.0);
                                        ui.painter().circle_filled(
                                            badge_center,
                                            9.0,
                                            STATUS_ERROR_BG(),
                                        );
                                        ui.painter().circle_stroke(
                                            badge_center,
                                            9.0,
                                            egui::Stroke::new(1.0, ERROR()),
                                        );
                                        ui.painter().text(
                                            badge_center + egui::vec2(0.0, -0.5),
                                            egui::Align2::CENTER_CENTER,
                                            "!",
                                            bold_font(ui.ctx(), TEXT_SMALL),
                                            ERROR(),
                                        );
                                    }
                                    ui.add_space(if reference_layout { 14.0 } else { 3.0 });
                                    ui.vertical(|ui| {
                                        ui.set_width(ui.available_width());
                                        ui.add(egui::Label::new(&asset.name).truncate());
                                        let details = match asset.kind {
                                            CompositionAssetKind::Image => {
                                                format!(
                                                    "IMAGE · {} × {} px",
                                                    asset.width, asset.height
                                                )
                                            }
                                            CompositionAssetKind::Video => format!(
                                                "VIDÉO · {:.3} s",
                                                asset.duration_us.max(0) as f64 / 1_000_000.0
                                            ),
                                            CompositionAssetKind::Audio => format!(
                                                "AUDIO · {:.3} s",
                                                asset.duration_us.max(0) as f64 / 1_000_000.0
                                            ),
                                        };
                                        ui.small(details);
                                        let bitmap_extension = std::path::Path::new(&asset.path)
                                            .extension()
                                            .and_then(|extension| extension.to_str())
                                            .map(str::to_ascii_lowercase);
                                        if asset.kind == CompositionAssetKind::Image
                                            && bitmap_extension.as_deref().is_some_and(|extension| {
                                                matches!(extension, "png" | "jpg" | "jpeg" | "webp")
                                            })
                                        {
                                            let vectorize = ui
                                                .add_enabled(
                                                    path_checked && !is_unavailable,
                                                    egui::Button::new("Vectoriser (SVG)").small(),
                                                )
                                                .on_hover_text(
                                                    "Prépare une vectorisation de cette image liée au brouillon CapCut, avec validation et confirmation dans Scripts agents.",
                                                )
                                                .clicked();
                                            if vectorize {
                                                if let Some(composition) = editor.active.as_ref() {
                                                    *vectorize_action_requested =
                                                        Some(super::app_state::VectorizeStudioAction {
                                                            project_id: composition.project_id.clone(),
                                                            composition_id: composition
                                                                .composition_id
                                                                .clone(),
                                                            asset_id: asset.asset_id.clone(),
                                                            source_path: asset.path.clone(),
                                                            sha256: asset.sha256.clone(),
                                                        });
                                                }
                                            }
                                        }
                                        if let Some((missing, reason)) = &path_status {
                                            egui::Frame::new()
                                                .fill(if *missing {
                                                    STATUS_ERROR_BG()
                                                } else {
                                                    STATUS_WARNING_BG()
                                                })
                                                .corner_radius(egui::CornerRadius::same(3))
                                                .inner_margin(egui::Margin::symmetric(4, 1))
                                                .show(ui, |ui| {
                                                    ui.colored_label(
                                                        if *missing { ERROR() } else { WARNING() },
                                                        egui::RichText::new(if *missing {
                                                            "FICHIER INTROUVABLE"
                                                        } else {
                                                            "MÉDIA INACCESSIBLE"
                                                        })
                                                        .small()
                                                        .strong(),
                                                    );
                                                });
                                            let path_label = composition_asset_path_label(&asset.path);
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(path_label)
                                                        .small()
                                                        .color(TEXT_MUTED()),
                                                )
                                                .truncate(),
                                            )
                                            .on_hover_text(format!("{}\n{}", reason, asset.path));

                                            if confirming_removal {
                                                ui.small(format!(
                                                    "Le retrait supprimera {dependent_clip_count} clip(s) de ce montage. Le fichier reste sur le disque."
                                                ));
                                                if editor.missing_asset_removal_check_pending(&asset.asset_id) {
                                                    ui.small("Vérification du fichier en cours…");
                                                }
                                                ui.horizontal_wrapped(|ui| {
                                                    let remove = ui
                                                        .add_enabled(
                                                            !editor.read_only()
                                                                && !editor.media_import_pending(),
                                                            egui::Button::new("Confirmer le retrait")
                                                                .small()
                                                                .min_size(egui::vec2(0.0, 26.0))
                                                                .fill(STATUS_ERROR_BG())
                                                                .stroke(egui::Stroke::new(1.0, ERROR())),
                                                        )
                                                        .clicked();
                                                    if remove {
                                                        editor.remove_missing_asset(&asset.asset_id, ctx);
                                                    }
                                                    if ui
                                                        .add(
                                                            egui::Button::new("Annuler")
                                                                .small()
                                                                .min_size(egui::vec2(0.0, 26.0)),
                                                        )
                                                        .clicked()
                                                    {
                                                        editor.cancel_missing_asset_removal();
                                                    }
                                                });
                                            } else {
                                                ui.horizontal_wrapped(|ui| {
                                                    let replace = ui
                                                        .add_enabled(
                                                            !editor.read_only()
                                                                && !editor.media_import_pending(),
                                                            egui::Button::new(
                                                                "Choisir un autre fichier…",
                                                            )
                                                            .small()
                                                            .min_size(egui::vec2(0.0, 26.0))
                                                            .fill(STATUS_ACCENT_BG())
                                                            .stroke(egui::Stroke::new(1.0, ACCENT())),
                                                        )
                                                        .on_hover_text(
                                                            "Parcourir et importer un nouveau fichier de même type.",
                                                        )
                                                        .clicked();
                                                    if replace {
                                                        editor.request_missing_asset_replacement(
                                                            &asset.asset_id,
                                                            ctx,
                                                        );
                                                    }
                                                    let remove = ui
                                                        .add_enabled(
                                                            !editor.read_only()
                                                                && !editor.media_import_pending(),
                                                            egui::Button::new("Retirer du montage")
                                                                .small()
                                                                .min_size(egui::vec2(0.0, 26.0))
                                                                .fill(STATUS_ERROR_BG())
                                                                .stroke(egui::Stroke::new(1.0, ERROR())),
                                                        )
                                                        .on_hover_text(
                                                            "La confirmation précisera les clips retirés. Le fichier restera sur le disque.",
                                                        )
                                                        .clicked();
                                                    if remove {
                                                        editor
                                                            .request_missing_asset_removal_confirmation(
                                                                &asset.asset_id,
                                                            );
                                                    }
                                                });
                                            }
                                        }
                                    });
                                });
                            });
                        if is_unavailable {
                            ui.interact(thumbnail_rect, drag_id, egui::Sense::hover())
                                .on_hover_cursor(egui::CursorIcon::NotAllowed)
                                .on_hover_text("Cette source est indisponible; répare-la avant de l’ajouter à la timeline.");
                        } else {
                            if reference_layout {
                                let can_insert = !editor.read_only()
                                    && !editor.loading
                                    && !editor.load_failed
                                    && !editor.media_import_pending()
                                    && editor.active.is_some();
                                if media_assets::add_to_timeline_button(
                                    ui,
                                    thumbnail_rect,
                                    &asset.asset_id,
                                    can_insert,
                                )
                                .clicked()
                                {
                                    editor.insert_asset_at_playhead(&asset.asset_id, None);
                                }
                            }
                            let drag_response = ui.interact(
                                card.response.rect,
                                drag_id,
                                egui::Sense::click_and_drag(),
                            );
                            if drag_response.clicked() && asset.kind == CompositionAssetKind::Image {
                                let additive = ctx.input(|input| {
                                    input.modifiers.command
                                        || input.modifiers.ctrl
                                        || input.modifiers.shift
                                });
                                editor.toggle_media_asset_selection(&asset.asset_id, additive);
                            }
                            if drag_response.drag_started() {
                                egui::DragAndDrop::set_payload(ctx, asset.asset_id.clone());
                            }
                            drag_response
                                .on_hover_cursor(egui::CursorIcon::Grab)
                                .on_hover_text(if asset.kind == CompositionAssetKind::Image {
                                    "Clic pour sélectionner · Ctrl/Cmd-clic pour ajouter · glisser sur la timeline pour créer un clip ou remplacer un slot de séquenceur"
                                } else {
                                    "Glisser ce média sur une piste pour y créer un clip"
                                });
                        }
                        ui.add_space(5.0);
                    }
                });
        }
    } else if reference_layout {
        empty_media_import_card(ui, ctx, editor, drop_hovered);
        rendered_empty_reference_card = true;
    } else {
        ui.strong("Choisis ou crée un montage pour gérer ses médias");
        ui.add_space(5.0);
        ui.label("L’import créera un montage dans le projet courant si nécessaire.");
    }

    if drop_hovered && !rendered_empty_reference_card {
        paint_media_drop_overlay(ui, drop_zone_rect);
    }
    if can_import && !dropped_files.is_empty() && pointer_in_drop_zone {
        editor.request_media_import_from_paths(dropped_files, ctx);
    }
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

fn preview_status_message<'a>(
    media_loading: bool,
    player_error: Option<&'a str>,
    motion_cache_status: Option<&'a str>,
) -> Option<(&'static str, &'a str, bool)> {
    if let Some(error) = player_error {
        let label = if error.to_ascii_lowercase().contains("audio") {
            "⚠ Erreur audio"
        } else {
            "⚠ Erreur"
        };
        return Some((label, error, true));
    }
    if media_loading {
        return Some(("Préparation…", "Préparation des médias en cours.", false));
    }
    motion_cache_status.map(|status| {
        let unavailable = status.contains("indisponible");
        (
            if unavailable {
                "⚠ Cache motion"
            } else {
                "Cache motion"
            },
            status,
            unavailable,
        )
    })
}

fn preview_status_overlay(
    ui: &mut egui::Ui,
    video_rect: egui::Rect,
    label: &str,
    message: &str,
    is_error: bool,
) {
    let font = ui_font(ui.ctx(), TEXT_SMALL);
    let text_color = if is_error { ERROR() } else { TEXT_MUTED() };
    let text_size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_color)
        .size();
    let size = egui::vec2(
        (text_size.x + 14.0).min((video_rect.width() - 8.0).max(0.0)),
        (text_size.y + 8.0).min((video_rect.height() - 8.0).max(0.0)),
    );
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    let rect = egui::Rect::from_min_size(video_rect.min + egui::vec2(4.0, 4.0), size);
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(5),
        egui::Color32::from_black_alpha(210),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );
    ui.interact(
        rect,
        egui::Id::new("studio-preview-status-overlay"),
        egui::Sense::hover(),
    )
    .on_hover_text(message);
}

fn preview_header_actions(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    include_selection: bool,
    include_preview_toggle: bool,
) {
    ui.spacing_mut().item_spacing.x = 8.0;
    if include_selection && editor_ui.view == EditingStudioView::Rhythm {
        composition_selection_share_controls(ui, workspace, editor_ui, project_title);
    }
    composition_share_mode_controls(ui, ctx, workspace, editor_ui, project_title);
    if include_preview_toggle {
        let expanded = super::editing_studio_rush_ui::preview_expanded(ctx, workspace);
        let (icon, label) = if expanded {
            (
                crate::shell_icons::Icon::PreviewCollapse,
                "Réduire l’aperçu du montage",
            )
        } else {
            (
                crate::shell_icons::Icon::PreviewExpand,
                "Agrandir l’aperçu du montage",
            )
        };
        if crate::shell_icons::action_icon_button(
            ui,
            icon,
            true,
            label,
            label,
            egui::vec2(32.0, 28.0),
        )
        .clicked()
        {
            super::editing_studio_rush_ui::set_preview_expanded(ctx, workspace, !expanded);
        }
    }
}

fn composition_share_mode_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition_state = &workspace.composition;
    let player = &mut workspace.player;
    let enabled = !composition_state.project_id.is_empty() && composition_state.active.is_some();
    let availability_composition = composition_state;
    let availability_key_composition = composition_state;
    let standard_composition = composition_state;
    let continuation_composition = composition_state;
    share_mode_icon_button(
        ui,
        ctx,
        &mut editor_ui.context_share,
        enabled,
        move || {
            let mut hasher = DefaultHasher::new();
            availability_key_composition
                .timeline_share_selection()
                .targets()
                .hash(&mut hasher);
            let composition = availability_key_composition.active.as_ref();
            ContinuationAvailabilityKey {
                project_id: availability_key_composition.project_id.clone(),
                composition_id: composition
                    .map(|composition| composition.composition_id.clone())
                    .unwrap_or_default(),
                composition_revision: composition.map_or(0, |composition| composition.revision),
                edit_revision: availability_key_composition.edit_revision(),
                dirty: availability_key_composition.dirty,
                saving: availability_key_composition.saving,
                selection_fingerprint: hasher.finish(),
            }
        },
        move || {
            let snapshot = availability_composition
                .timeline_share_selection()
                .snapshot();
            continue_cuts_availability(
                snapshot.as_ref(),
                availability_composition.active.as_ref(),
                availability_composition.edit_revision(),
                availability_composition.dirty || availability_composition.saving,
            )
        },
        move || {
            let composition = standard_composition.active.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager cet instant.".to_owned()
            })?;
            let frame_capture = player.capture_composition_frame_png(
                composition,
                standard_composition.edit_revision(),
                standard_composition.playhead_us,
            )?;
            composition_instant_payload(
                project_title,
                composition,
                standard_composition.edit_revision(),
                standard_composition.dirty,
                standard_composition.playhead_us,
                frame_capture,
            )
        },
        move || {
            let composition = continuation_composition.active.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de continuer les découpes.".to_owned()
            })?;
            let snapshot = continuation_composition
                .timeline_share_selection()
                .snapshot();
            continue_cuts_payload(
                project_title,
                snapshot.as_ref(),
                composition,
                continuation_composition.edit_revision(),
                continuation_composition.dirty || continuation_composition.saving,
                continuation_composition.playhead_us,
            )
        },
    );
}

fn composition_selection_share_controls(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) {
    let composition = workspace.composition.active.clone();
    let selection = workspace.composition.timeline_share_selection();
    let selection_enabled = selection.enabled();
    let snapshot = selection.snapshot();
    let target_count = snapshot
        .as_ref()
        .map_or(0, |snapshot| snapshot.targets.len());
    let share_label = composition_selection_share_label(selection_enabled, target_count);
    let edit_revision = workspace.composition.edit_revision();
    let dirty = workspace.composition.dirty;
    let playhead_us = workspace.composition.playhead_us;
    let fallback_clip_id = workspace.composition.selected_clip_id.clone();
    let has_selection = snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let enabled =
        !workspace.composition.project_id.is_empty() && composition.is_some() && has_selection;
    share_button(
        ui,
        &mut editor_ui.context_share,
        ShareSurface::CompositionSelection,
        enabled,
        &share_label,
        move || {
            let composition = composition.as_ref().ok_or_else(|| {
                "Aucun montage actif ne permet de partager la sélection.".to_owned()
            })?;
            selection_payload(
                project_title,
                snapshot.as_ref(),
                composition,
                edit_revision,
                dirty,
                playhead_us,
                fallback_clip_id.as_deref(),
            )
        },
    );
}

fn composition_selection_share_label(selection_enabled: bool, target_count: usize) -> String {
    let pending_target_count = if selection_enabled { 0 } else { target_count };
    if pending_target_count > 0 {
        format!("Partager cette sélection · {pending_target_count}")
    } else {
        "Partager cette sélection".to_owned()
    }
}

pub(super) fn transport_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    control_width: f32,
    show_panel_menu: bool,
    compact_controls: bool,
    panel_menu_size: egui::Vec2,
) -> egui::Rect {
    let duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us());
    let duration_seconds = duration_us as f64 / 1_000_000.0;
    let duration_label = format_timestamp(duration_seconds);
    let button_size = if compact_controls {
        egui::vec2(26.0, 28.0)
    } else {
        egui::vec2(36.0, 28.0)
    };
    let fullscreen_size = preview_fullscreen_button_size(compact_controls);
    let item_spacing = transport_control_gap(compact_controls);
    let complete_time_label = format!("{duration_label} / {duration_label}");
    let complete_time_label_width = ui
        .painter()
        .layout_no_wrap(
            complete_time_label.clone(),
            ui.style().text_styles[&egui::TextStyle::Small].clone(),
            TEXT(),
        )
        .size()
        .x;
    let frame_step_width = if compact_controls {
        0.0
    } else {
        button_size.x * 0.7
    };
    let center_controls_width = button_size.x * 2.0
        + frame_step_width * 2.0
        + item_spacing * if compact_controls { 1.0 } else { 3.0 };
    let play_center_offset = if compact_controls {
        button_size.x * 0.5
    } else {
        frame_step_width + item_spacing + button_size.x * 0.5
    };
    let right_buttons_width = fullscreen_size.x
        + if show_panel_menu {
            panel_menu_size.x
        } else {
            0.0
        }
        + item_spacing * if show_panel_menu { 3.0 } else { 2.0 };
    let show_total_duration = !compact_controls
        || control_width
            >= complete_time_label_width
                + 12.0
                + center_controls_width
                + right_buttons_width
                + 48.0
                + item_spacing * 2.0;
    let reserved_time_label = if show_total_duration {
        complete_time_label
    } else {
        duration_label.clone()
    };
    let time_label_width = ui
        .painter()
        .layout_no_wrap(
            reserved_time_label,
            ui.style().text_styles[&egui::TextStyle::Small].clone(),
            TEXT(),
        )
        .size()
        .x
        + 12.0;
    let center_start =
        (control_width * 0.5 - play_center_offset).max(time_label_width + item_spacing);
    let seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let transport_response = ui.allocate_ui_with_layout(
        egui::vec2(control_width, 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(control_width);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.allocate_ui_with_layout(
                egui::vec2(time_label_width, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |label_ui| {
                    label_ui.spacing_mut().item_spacing.x = 0.0;
                    if show_total_duration {
                        label_ui.label(
                            egui::RichText::new(format!("{} / ", format_timestamp(seconds)))
                                .small()
                                .color(ACCENT()),
                        );
                        label_ui.label(egui::RichText::new(&duration_label).small().color(TEXT()));
                    } else {
                        label_ui.label(
                            egui::RichText::new(format_timestamp(seconds))
                                .small()
                                .color(ACCENT()),
                        );
                    }
                },
            );
            ui.add_space((center_start - time_label_width).max(0.0));
            ui.allocate_ui_with_layout(
                egui::vec2(center_controls_width, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |controls| {
                    controls.spacing_mut().item_spacing.x = item_spacing;
                    let frame_dur = workspace
                        .composition
                        .active
                        .as_ref()
                        .map_or(1.0 / 30.0, |c| {
                            if c.fps_den > 0 {
                                c.fps_den as f64 / c.fps_num.max(1) as f64
                            } else {
                                1.0 / 30.0
                            }
                        });
                    if !compact_controls {
                        let prev_resp = controls
                            .add_sized(
                                egui::vec2(button_size.x * 0.7, button_size.y),
                                egui::Button::new("⏮"),
                            )
                            .on_hover_text("Image précédente");
                        if prev_resp.clicked() {
                            let new_time = (workspace.composition.playhead_us as f64 / 1_000_000.0
                                - frame_dur)
                                .max(0.0);
                            workspace
                                .composition
                                .set_playhead_us((new_time * 1_000_000.0).round() as i64);
                            workspace.current_time_seconds = new_time;
                            let _ = workspace.player.command("seek", Some(new_time));
                        }
                    }
                    let play_label = if workspace.is_playing {
                        "Mettre en pause"
                    } else {
                        "Lire"
                    };
                    let play_response = controls
                        .add_sized(
                            button_size,
                            egui::Button::new(if workspace.is_playing { "⏸" } else { "▶" }),
                        )
                        .on_hover_text(play_label);
                    play_response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, play_label)
                    });
                    if play_response.clicked() {
                        workspace.is_playing = !workspace.is_playing;
                    }
                    if !compact_controls {
                        let next_resp = controls
                            .add_sized(
                                egui::vec2(button_size.x * 0.7, button_size.y),
                                egui::Button::new("⏭"),
                            )
                            .on_hover_text("Image suivante");
                        if next_resp.clicked() {
                            let new_time = (workspace.composition.playhead_us as f64 / 1_000_000.0
                                + frame_dur)
                                .min(duration_seconds);
                            workspace
                                .composition
                                .set_playhead_us((new_time * 1_000_000.0).round() as i64);
                            workspace.current_time_seconds = new_time;
                            let _ = workspace.player.command("seek", Some(new_time));
                        }
                    }
                    let stop_response = controls
                        .add_sized(button_size, egui::Button::new("⏹"))
                        .on_hover_text("Arrêter et revenir au début");
                    stop_response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            true,
                            "Arrêter et revenir au début",
                        )
                    });
                    if stop_response.clicked() {
                        let _ = workspace.player.command("stop", None);
                        workspace.is_playing = false;
                        workspace.composition.set_playhead_us(0);
                        workspace.current_time_seconds = 0.0;
                    }
                },
            );
        },
    );
    if workspace.is_playing {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    let transport_rect = transport_response.response.rect;
    transport_rect
}

fn inspector_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    composition_layers: bool,
) {
    let selected = workspace.composition.selected_clip_id.clone();
    let clip_kind = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            selected.as_deref().and_then(|selected| {
                if composition.template_instances.iter().any(|instance| {
                    instance.category == "quiz"
                        && instance
                            .member_clip_ids
                            .iter()
                            .any(|member| member == selected)
                }) {
                    Some(InspectorKind::TemplateQuiz)
                } else if composition.template_instances.iter().any(|instance| {
                    instance.category != "quiz"
                        && instance
                            .member_clip_ids
                            .iter()
                            .any(|member| member == selected)
                        && (instance.is_collapsed
                            || !composition
                                .text_clips
                                .iter()
                                .any(|clip| clip.clip_id == selected))
                }) {
                    Some(InspectorKind::TemplateMotion)
                } else if composition
                    .text_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Text)
                } else if composition
                    .graphic_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Graphic)
                } else if composition
                    .audio_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Audio)
                } else if composition
                    .video_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Video)
                } else if composition
                    .image_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Image)
                } else if composition
                    .quiz_clips
                    .iter()
                    .any(|clip| clip.clip_id == selected)
                {
                    Some(InspectorKind::Quiz)
                } else if composition
                    .image_sequencers
                    .iter()
                    .any(|instance| instance.instance_id == selected)
                {
                    Some(InspectorKind::Sequencer)
                } else {
                    None
                }
            })
        });
    let share_composition = workspace.composition.active.clone();
    let share_snapshot = workspace.composition.timeline_share_selection().snapshot();
    let share_edit_revision = workspace.composition.edit_revision();
    let share_dirty = workspace.composition.dirty;
    let share_playhead_us = workspace.composition.playhead_us;
    let share_label = composition_selection_share_label(
        workspace.composition.timeline_share_selection().enabled(),
        share_snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.targets.len()),
    );
    let fallback_clip_id = selected.clone();
    let has_selection = share_snapshot
        .as_ref()
        .is_some_and(|snapshot| !snapshot.targets.is_empty())
        || share_composition.as_ref().is_some_and(|composition| {
            fallback_clip_id
                .as_deref()
                .is_some_and(|clip_id| composition.clip_exists(clip_id))
        });
    let share_enabled = !workspace.composition.project_id.is_empty()
        && share_composition.is_some()
        && has_selection;
    let is_empty_selection =
        selected.is_none() && workspace.composition.selected_clip_ids.is_empty();
    panel_with_margin(ui, 0, |ui| {
        // ── En-tête : onglet flush "Détails" si aucun clip sélectionné, ou titre/actions ──
        let header_width = ui.available_width();
        // La barre d'onglets doit réserver sa hauteur réelle : peindre via
        // `painter()` sans allouer de widget laisse le curseur vertical en
        // place et le contenu défilant mord sur le soulignement cyan.
        let (header_rect, _) =
            ui.allocate_exact_size(egui::vec2(header_width, 36.0), egui::Sense::hover());
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(header_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |header| {
                let rect = header.max_rect();
                header
                    .painter()
                    .rect_filled(rect, egui::CornerRadius::ZERO, PANEL_HEADER());
                header.painter().line_segment(
                    [rect.left_bottom(), rect.right_bottom()],
                    egui::Stroke::new(1.0, SEPARATOR()),
                );
                if is_empty_selection {
                    let tab_label = "Détails";
                    let galley = header.painter().layout_no_wrap(
                        tab_label.to_owned(),
                        ui_font(header.ctx(), TEXT_SMALL + 1.0),
                        TEXT(),
                    );
                    let tab_x = rect.left() + 14.0;
                    let tab_y = rect.center().y - galley.size().y * 0.5;
                    header
                        .painter()
                        .galley(egui::pos2(tab_x, tab_y), galley.clone(), TEXT());
                    header.painter().line_segment(
                        [
                            egui::pos2(tab_x, rect.bottom() - 1.0),
                            egui::pos2(tab_x + galley.size().x, rect.bottom() - 1.0),
                        ],
                        egui::Stroke::new(2.0, ACCENT()),
                    );
                } else {
                    let domain_tabs: &[&str] = match clip_kind {
                        Some(InspectorKind::Video) => &["Vidéo", "Audio", "Vitesse", "Animation"],
                        Some(InspectorKind::Audio) => &["Audio", "Vitesse"],
                        Some(InspectorKind::Text) => &["Texte", "Animation"],
                        Some(InspectorKind::Graphic) => &["Graphisme"],
                        Some(InspectorKind::Image) => &["Image", "Animation"],
                        Some(InspectorKind::TemplateMotion) => &["Gabarit", "Animation"],
                        Some(InspectorKind::Quiz | InspectorKind::TemplateQuiz) => {
                            &["Quiz", "Animation"]
                        }
                        _ => &["Inspecteur"],
                    };
                    let tab_id = egui::Id::new("studio-inspector-domain-tab");
                    let mut current_tab = header.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
                    if current_tab >= domain_tabs.len() {
                        current_tab = 0;
                    }
                    let mut tab_x = rect.left() + 14.0;
                    for (idx, tab_label) in domain_tabs.iter().enumerate() {
                        let is_active = idx == current_tab;
                        let galley = header.painter().layout_no_wrap(
                            (*tab_label).to_owned(),
                            ui_font(header.ctx(), TEXT_SMALL + 1.0),
                            if is_active { TEXT() } else { TEXT_MUTED() },
                        );
                        let tab_rect = egui::Rect::from_min_size(
                            egui::pos2(tab_x, rect.top()),
                            egui::vec2(galley.size().x, rect.height()),
                        );
                        let interact_resp = header.interact(
                            tab_rect.expand2(egui::vec2(6.0, 0.0)),
                            tab_id.with(idx),
                            egui::Sense::click(),
                        );
                        let label_color = if is_active {
                            TEXT()
                        } else if interact_resp.hovered() {
                            TEXT_ICON()
                        } else {
                            TEXT_MUTED()
                        };
                        header.painter().galley(
                            egui::pos2(tab_x, rect.center().y - galley.size().y * 0.5),
                            galley.clone(),
                            label_color,
                        );
                        if is_active {
                            header.painter().line_segment(
                                [
                                    egui::pos2(tab_x, rect.bottom() - 1.0),
                                    egui::pos2(tab_x + galley.size().x, rect.bottom() - 1.0),
                                ],
                                egui::Stroke::new(2.0, ACCENT()),
                            );
                        }
                        if interact_resp.clicked() {
                            header.data_mut(|d| d.insert_temp(tab_id, idx));
                        }
                        tab_x += galley.size().x + 20.0;
                    }
                }
                if editor_ui.view == EditingStudioView::Rhythm {
                    header.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(8.0);
                        share_button(
                            ui,
                            &mut editor_ui.context_share,
                            ShareSurface::CompositionSelection,
                            share_enabled,
                            &share_label,
                            move || {
                                let composition = share_composition.as_ref().ok_or_else(|| {
                                    "Aucun montage actif ne permet de partager la sélection."
                                        .to_owned()
                                })?;
                                selection_payload(
                                    project_title,
                                    share_snapshot.as_ref(),
                                    composition,
                                    share_edit_revision,
                                    share_dirty,
                                    share_playhead_us,
                                    fallback_clip_id.as_deref(),
                                )
                            },
                        );
                    });
                }
            },
        );
        ui.add_space(6.0);
        // ── Feedback compact sous le header ─────────────────────────────────
        editor_ui
            .context_share
            .card_feedback_ui(ui, ctx, &ShareSurface::CompositionSelection);
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("studio-composition-inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(14, 0))
                    .show(ui, |ui| {
                let mut text_inspector_shown = false;
                let candidate_clip = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        selected.as_deref().and_then(|clip_id| {
                            composition.audio_clips.iter().find(|clip| {
                                clip.clip_id == clip_id
                                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                                        metadata.status
                                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                                    })
                            })
                        })
                    })
                    .cloned();
                if !editor_ui.broll_assembly.active
                    && let Some(candidate_clip) = candidate_clip.as_ref()
                {
                    super::editing_studio_audio_ui::voiceover_candidate_actions(
                        ui,
                        workspace,
                        editor_ui,
                        candidate_clip,
                    );
                }
                if !editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::MontageVideo
                    && matches!(clip_kind, Some(InspectorKind::Video | InspectorKind::Image))
                {
                    composition_clip_effects_inspector(ui, workspace);
                }
                if !editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::MontageVideo
                {
                    composition_clip_variations_inspector(ui, workspace);
                }
                if editor_ui.broll_assembly.active
                    && editor_ui.view == EditingStudioView::Rhythm
                {
                    super::editing_studio_broll_ui::draw_inspector_panel(
                        ui,
                        &workspace.composition,
                        &mut editor_ui.broll_assembly,
                    );
                } else if editor_ui.video_ab_assembly.active
                    && editor_ui.view == EditingStudioView::Rhythm
                {
                    super::editing_studio_ab_ui::draw_inspector_panel(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                    );
                } else {
                    let show_pause_panel = matches!(
                        editor_ui.view,
                        EditingStudioView::Timeline | EditingStudioView::MontageVideo
                    );
                    if show_pause_panel
                        && !matches!(
                            clip_kind,
                            Some(
                                InspectorKind::Video
                                    | InspectorKind::Quiz
                                    | InspectorKind::TemplateQuiz
                                    | InspectorKind::TemplateMotion
                                    | InspectorKind::Sequencer
                            )
                        )
                    {
                        super::editing_studio_pause_ui::pause_review_panel(ui, workspace);
                    }
                    if workspace.composition.selected_clip_ids.len() > 1
                        && !matches!(
                            clip_kind,
                            Some(InspectorKind::TemplateQuiz | InspectorKind::TemplateMotion)
                        )
                    {
                        let selected_ids: Vec<String> = workspace
                            .composition
                            .selected_clip_ids
                            .iter()
                            .cloned()
                            .collect();
                        let all_text =
                            workspace
                                .composition
                                .active
                                .as_ref()
                                .is_some_and(|composition| {
                                    selected_ids.iter().all(|id| {
                                        composition.text_clips.iter().any(|c| &c.clip_id == id)
                                    })
                                });
                        if all_text {
                            let active_domain_tab = ui
                                .data(|d| {
                                    d.get_temp::<usize>(egui::Id::new(
                                        "studio-inspector-domain-tab",
                                    ))
                                })
                                .unwrap_or(0);
                            text_inspector::show_multi(
                                ui,
                                workspace,
                                &selected_ids,
                                active_domain_tab,
                            );
                            text_inspector_shown = true;
                        } else {
                            edit_selected_multi_summary(ui, workspace, &selected_ids);
                        }
                        super::editing_studio_recap_ui::recap_selection_button(
                            ui,
                            &workspace.composition,
                            &mut editor_ui.recap,
                            selected_ids.len(),
                        );
                    } else {
                        match clip_kind {
                            Some(InspectorKind::Text) => {
                                let active_domain_tab = ui
                                    .data(|d| {
                                        d.get_temp::<usize>(egui::Id::new(
                                            "studio-inspector-domain-tab",
                                        ))
                                    })
                                    .unwrap_or(0);
                                text_inspector::show_single(
                                    ui,
                                    ctx,
                                    workspace,
                                    active_domain_tab,
                                );
                                text_inspector_shown = true;
                            }
                            Some(InspectorKind::Audio) => edit_selected_audio(ui, ctx, workspace),
                            Some(InspectorKind::Video) => {
                                if let Some(clip_id) = selected.as_deref() {
                                    super::editing_studio_recap_ui::recap_recipe_inspector(
                                        ui,
                                        &workspace.composition,
                                        &mut editor_ui.recap,
                                        clip_id,
                                    );
                                }
                                let active_domain_tab = ui.data(|d| d.get_temp::<usize>(egui::Id::new("studio-inspector-domain-tab"))).unwrap_or(0);
                                super::editing_studio_rush_ui::video_inspector(
                                    ui,
                                    workspace,
                                    !composition_layers
                                        && editor_ui.view == EditingStudioView::MontageVideo,
                                    show_pause_panel,
                                    active_domain_tab,
                                )
                            }
                            Some(InspectorKind::Image) => edit_selected_image(ui, ctx, workspace),
                            Some(InspectorKind::Graphic) => graphic_inspector::show(ui, workspace),
                            Some(InspectorKind::Quiz) => {
                                super::editing_studio_quiz_ui::quiz_clip_inspector(ui, workspace)
                            }
                            Some(InspectorKind::Sequencer) => {
                                super::editing_studio_sequencer_ui::sequencer_inspector(ui, workspace)
                            }
                            Some(InspectorKind::TemplateQuiz) => {
                                super::editing_studio_quiz_ui::quiz_template_inspector(
                                    ui, workspace,
                                )
                            }
                            Some(InspectorKind::TemplateMotion) => {
                                let show_native_layer = super::editing_studio_template_ui::
                                    motion_template_inspector(ui, ctx, workspace, editor_ui);
                                if show_native_layer {
                                    let native_kind = selected.as_deref().and_then(|selected| {
                                        workspace.composition.active.as_ref().and_then(
                                            |composition| {
                                                if composition
                                                    .text_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Text)
                                                } else if composition.graphic_clips.iter().any(|clip| clip.clip_id == selected) {
                                                    Some(InspectorKind::Graphic)
                                                } else if composition
                                                    .image_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Image)
                                                } else if composition
                                                    .audio_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Audio)
                                                } else if composition
                                                    .video_clips
                                                    .iter()
                                                    .any(|clip| clip.clip_id == selected)
                                                {
                                                    Some(InspectorKind::Video)
                                                } else {
                                                    None
                                                }
                                            },
                                        )
                                    });
                                    ui.add_space(8.0);
                                    ui.separator();
                                    match native_kind {
                                        Some(InspectorKind::Text) => {
                                            let active_domain_tab = ui
                                                .data(|d| {
                                                    d.get_temp::<usize>(egui::Id::new(
                                                        "studio-inspector-domain-tab",
                                                    ))
                                                })
                                                .unwrap_or(0);
                                            text_inspector::show_single(
                                                ui,
                                                ctx,
                                                workspace,
                                                active_domain_tab,
                                            );
                                            text_inspector_shown = true;
                                        }
                                        Some(InspectorKind::Image) => {
                                            edit_selected_image(ui, ctx, workspace)
                                        }
                                        Some(InspectorKind::Graphic) => graphic_inspector::show(ui, workspace),
                                        Some(InspectorKind::Audio) => {
                                            edit_selected_audio(ui, ctx, workspace)
                                        }
                                        Some(InspectorKind::Video) => {
                                            if let Some(clip_id) = selected.as_deref() {
                                                super::editing_studio_recap_ui::recap_recipe_inspector(
                                                    ui,
                                                    &workspace.composition,
                                                    &mut editor_ui.recap,
                                                    clip_id,
                                                );
                                            }
                                            let active_domain_tab = ui.data(|d| d.get_temp::<usize>(egui::Id::new("studio-inspector-domain-tab"))).unwrap_or(0);
                                            super::editing_studio_rush_ui::video_inspector(
                                                ui,
                                                workspace,
                                                false,
                                                false,
                                                active_domain_tab,
                                            )
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            None => {
                                flat_ui::project_details(
                                    ui,
                                    &mut workspace.composition,
                                    project_title,
                                );
                            }
                        }
                    }
                }
                if composition_layers && !text_inspector_shown {
                    if let Some(clip_id) = selected.as_deref() {
                        let pruned =
                            workspace
                                .composition
                                .active
                                .as_mut()
                                .is_some_and(|composition| {
                                    let before = composition.keyframes.clone();
                                    prune_keyframes_for_clip(composition, clip_id);
                                    composition.keyframes != before
                                });
                        if pruned {
                            workspace.composition.mark_changed();
                        }
                    }
                    animation::inspector_controls(ui, ctx, workspace);
                }
                });
            });
    });
}

fn read_os_file_drop_input(
    ctx: &egui::Context,
) -> (Option<egui::Pos2>, bool, Vec<std::path::PathBuf>) {
    ctx.input(|input| {
        (
            input
                .pointer
                .interact_pos()
                .or_else(|| input.pointer.hover_pos()),
            !input.raw.hovered_files.is_empty(),
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect::<Vec<_>>(),
        )
    })
}

fn paint_media_drop_overlay(ui: &mut egui::Ui, drop_zone_rect: egui::Rect) {
    if !drop_zone_rect.is_positive() {
        return;
    }
    let painter = ui.painter_at(drop_zone_rect);
    painter.rect_filled(
        drop_zone_rect,
        egui::CornerRadius::same(8),
        alpha(STATUS_ACCENT_BG(), 130),
    );
    painter.rect_stroke(
        drop_zone_rect.shrink(1.0),
        egui::CornerRadius::same(8),
        egui::Stroke::new(2.0, ACCENT_HOVER()),
        egui::StrokeKind::Inside,
    );
    let label = "Relâcher pour importer dans les sources";
    let galley = painter.layout_no_wrap(label.to_owned(), bold_font(ui.ctx(), TEXT_SMALL), TEXT());
    let pill_size = galley.size() + egui::vec2(20.0, 12.0);
    let pill_rect = egui::Rect::from_center_size(drop_zone_rect.center(), pill_size);
    painter.rect_filled(pill_rect, egui::CornerRadius::same(6), PANEL_RAISED());
    painter.rect_stroke(
        pill_rect,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, ACCENT()),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill_rect.center() - galley.size() * 0.5, galley, TEXT());
}

fn empty_media_import_card(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    drop_hovered: bool,
) {
    let size = egui::vec2(ui.available_width().max(1.0), 224.0);
    let can_import = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let sense = if can_import {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(8), PANEL_RAISED());
    painter.rect_stroke(
        rect.shrink(0.5),
        egui::CornerRadius::same(8),
        egui::Stroke::new(
            if drop_hovered { 2.0 } else { 1.0 },
            if drop_hovered {
                ACCENT_HOVER()
            } else {
                SEPARATOR()
            },
        ),
        egui::StrokeKind::Inside,
    );
    let center_x = rect.center().x;
    let plus_center = egui::pos2(center_x, rect.top() + 49.0);
    painter.circle_filled(plus_center, 18.0, STATUS_ACCENT_BG());
    painter.circle_stroke(plus_center, 18.0, egui::Stroke::new(1.0, ACCENT()));
    painter.line_segment(
        [
            plus_center - egui::vec2(6.0, 0.0),
            plus_center + egui::vec2(6.0, 0.0),
        ],
        egui::Stroke::new(2.0, ACCENT()),
    );
    painter.line_segment(
        [
            plus_center - egui::vec2(0.0, 6.0),
            plus_center + egui::vec2(0.0, 6.0),
        ],
        egui::Stroke::new(2.0, ACCENT()),
    );
    let primary = painter.layout_no_wrap(
        "+ Importer".to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL + 1.0),
        if can_import { TEXT() } else { TEXT_MUTED() },
    );
    painter.galley(
        egui::pos2(center_x - primary.size().x * 0.5, rect.top() + 86.0),
        primary,
        if can_import { TEXT() } else { TEXT_MUTED() },
    );
    let support = painter.layout_no_wrap(
        "Prend en charge : vidéos, audios, photos".to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL),
        TEXT_MUTED(),
    );
    painter.galley(
        egui::pos2(center_x - support.size().x * 0.5, rect.top() + 119.0),
        support.clone(),
        TEXT_MUTED(),
    );
    let drop_label = if drop_hovered {
        "Relâcher pour importer"
    } else {
        "ou glisser-déposer des fichiers ici"
    };
    let drop_galley = painter.layout_no_wrap(
        drop_label.to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL - 0.5),
        if drop_hovered { ACCENT() } else { TEXT_MUTED() },
    );
    painter.galley(
        egui::pos2(center_x - drop_galley.size().x * 0.5, rect.top() + 143.0),
        drop_galley.clone(),
        if drop_hovered { ACCENT() } else { TEXT_MUTED() },
    );
    if can_import && response.clicked() {
        editor.request_media_import(ctx);
    }
    response.on_hover_text(
        "Clique pour choisir des médias ou glisse-dépose des fichiers pris en charge.",
    );
}

fn media_import_drop_hovered(can_import: bool, hovered_files: bool, pointer_in_card: bool) -> bool {
    can_import && hovered_files && pointer_in_card
}

#[cfg(test)]
mod media_import_drop_feedback_tests {
    use super::media_import_drop_hovered;

    #[test]
    fn blocked_import_never_shows_the_release_to_import_feedback() {
        assert!(!media_import_drop_hovered(false, true, true));
        assert!(!media_import_drop_hovered(true, true, false));
        assert!(media_import_drop_hovered(true, true, true));
    }
}

fn composition_import_menu(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    reference_layout: bool,
    opentoonz_action_requested: &mut Option<String>,
) {
    let can_import_media = !editor.read_only()
        && !editor.loading
        && !editor.load_failed
        && editor.active.is_some()
        && !editor.media_import_pending();
    let menu_contents = |ui: &mut egui::Ui| {
        let import_response = ui
            .add_enabled(can_import_media, egui::Button::new("Importer des médias…"))
            .on_hover_text("Sélectionner des vidéos, images ou fichiers audio.")
            .on_disabled_hover_text(
                "Attends qu’un montage modifiable soit prêt pour importer un média.",
            );
        if import_response.clicked() {
            editor.request_media_import(ctx);
            ui.close();
        }
        ui.separator();
        ui.menu_button("Animation OpenToonz ▸", |ui| {
            let can_prepare = !editor.read_only()
                && !editor.loading
                && !editor.load_failed
                && !editor.media_import_pending()
                && !editor.project_id.trim().is_empty();
            if ui
                .add_enabled(can_prepare, egui::Button::new("Précontrôler la scène…"))
                .on_hover_text(
                    "Ouvre Scripts agents sur le précontrôle de la scène OpenToonz active.",
                )
                .on_disabled_hover_text("Attends la fin des imports et vérifications en cours.")
                .clicked()
            {
                *opentoonz_action_requested = Some("opentoonz.preflight".to_owned());
                ui.close();
            }
            if ui
                .add_enabled(
                    can_prepare,
                    egui::Button::new("Rendre la scène (VP9 alpha)…"),
                )
                .on_hover_text(
                    "Lance depuis Scripts agents le rendu contrôlé du WebM avec canal alpha.",
                )
                .on_disabled_hover_text("Attends la fin des imports et vérifications en cours.")
                .clicked()
            {
                *opentoonz_action_requested = Some("opentoonz.render".to_owned());
                ui.close();
            }
            let can_import = can_prepare && editor.active.is_some();
            if ui
                .add_enabled(can_import, egui::Button::new("Importer le rendu WebM…"))
                .on_hover_text("Ajoute le WebM produit sur une nouvelle piste au-dessus du décor.")
                .on_disabled_hover_text(if editor.active.is_none() {
                    "Ouvre ou crée d’abord un montage dans le projet actif."
                } else {
                    "Attends la fin des imports et vérifications en cours."
                })
                .clicked()
            {
                editor.request_opentoonz_animation_import(ctx);
                ui.close();
            }
        });
    };
    if reference_layout {
        let response = egui::containers::menu::MenuButton::from_button(
            egui::Button::new("+ Importer").min_size(egui::vec2(109.0, 30.0)),
        )
        .ui(ui, menu_contents)
        .0;
        let center = egui::pos2(response.rect.right() - 13.0, response.rect.center().y);
        let painter = ui.painter();
        let stroke = egui::Stroke::new(1.2, TEXT_MUTED());
        painter.line_segment([center + egui::vec2(-3.0, -1.0), center], stroke);
        painter.line_segment([center, center + egui::vec2(3.0, -1.0)], stroke);
    } else {
        ui.menu_button("＋ Importer", menu_contents);
    }
}

#[derive(Clone, Copy)]
enum InspectorKind {
    Text,
    Graphic,
    Audio,
    Video,
    Image,
    Quiz,
    TemplateQuiz,
    TemplateMotion,
    Sequencer,
}

fn edit_selected_multi_summary(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    selected_ids: &[String],
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let mut text_count = 0;
    let mut graphic_count = 0;
    let mut video_count = 0;
    let mut image_count = 0;
    let mut audio_count = 0;
    for id in selected_ids {
        if composition.text_clips.iter().any(|c| &c.clip_id == id) {
            text_count += 1;
        } else if composition.graphic_clips.iter().any(|c| &c.clip_id == id) {
            graphic_count += 1;
        } else if composition.video_clips.iter().any(|c| &c.clip_id == id) {
            video_count += 1;
        } else if composition.image_clips.iter().any(|c| &c.clip_id == id) {
            image_count += 1;
        } else if composition.audio_clips.iter().any(|c| &c.clip_id == id) {
            audio_count += 1;
        }
    }
    ui.label(
        egui::RichText::new(format!(
            "SÉLECTION MULTIPLE ({} ÉLÉMENTS)",
            selected_ids.len()
        ))
        .small()
        .strong(),
    );
    ui.add_space(8.0);
    ui.label("Éléments inclus :");
    if text_count > 0 {
        ui.label(format!("• {text_count} clip(s) texte"));
    }
    if graphic_count > 0 {
        ui.label(format!("• {graphic_count} composant(s) graphique(s)"));
    }
    if video_count > 0 {
        ui.label(format!("• {video_count} clip(s) vidéo"));
    }
    if image_count > 0 {
        ui.label(format!("• {image_count} clip(s) image"));
    }
    if audio_count > 0 {
        ui.label(format!("• {audio_count} clip(s) audio"));
    }
    ui.add_space(12.0);
    let delete_btn = egui::Button::new(
        egui::RichText::new(format!(
            "Supprimer les {} éléments sélectionnés",
            selected_ids.len()
        ))
        .color(ERROR()),
    );
    if ui.add(delete_btn).clicked() {
        workspace.composition.remove_selected();
    }
}

fn edit_selected_image(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(egui::RichText::new("IMAGE FIXE").small().strong());
    inspector_visual_framing_selector(ui, workspace);
    ui.add_space(8.0);
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED()));
        ui.small(format!("{} × {} px", asset.width, asset.height));
        workspace
            .composition
            .request_image_preview(&asset.asset_id, &asset.path, ctx);
        if let Some(texture) = workspace.composition.video_preview_texture(&asset.asset_id) {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x.max(1.0)).min(180.0 / size.y.max(1.0));
            ui.add(egui::Image::new((texture.id(), size * scale)));
        }
    }
    ui.add_space(8.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        if changed {
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(1),
            );
            clip.duration_us = clip.duration_us.clamp(
                1,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.start_us),
            );
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("image:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .image_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    } else {
        ui.add_space(8.0);
        let delete_btn = egui::Button::new(
            egui::RichText::new("🗑 Supprimer le clip").color(egui::Color32::from_rgb(235, 87, 87)),
        );
        if ui
            .add(delete_btn)
            .on_hover_text("Supprimer ce clip de la timeline (Suppr)")
            .clicked()
        {
            workspace.composition.remove_selected();
        }
    }
}

fn edit_selected_audio(ui: &mut egui::Ui, ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(mut clip) = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .cloned()
    else {
        return;
    };
    let track_locked = composition.track_is_locked(&clip.track_id);
    let asset = composition.asset(&clip.asset_id).cloned();
    ui.label(
        egui::RichText::new(clip.kind.label().to_uppercase())
            .small()
            .strong(),
    );
    if let Some(asset) = &asset {
        ui.label(egui::RichText::new(&asset.name).color(TEXT_MUTED()));
        if let Some(path) = &asset.waveform_path {
            if let Some(texture) = workspace.composition.waveform_texture(&asset.asset_id) {
                ui.add(egui::Image::new((
                    texture.id(),
                    egui::vec2(ui.available_width(), 64.0),
                )));
            } else {
                workspace
                    .composition
                    .request_waveform_preview(&asset.asset_id, path, ctx);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.small("Calcul de la forme d’onde…");
                });
            }
        }
    }
    ui.add_space(6.0);
    ui.add_enabled_ui(!track_locked, |ui| {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Rôle");
            for (kind, label) in [
                (AudioClipKind::Voiceover, "Voix off"),
                (AudioClipKind::Music, "Musique"),
                (AudioClipKind::Effect, "Effet sonore"),
            ] {
                if ui.selectable_label(clip.kind == kind, label).clicked() && clip.kind != kind {
                    clip.kind = kind;
                    changed = true;
                }
            }
        });
        changed |= time_field(ui, "Position", &mut clip.start_us);
        changed |= time_field(ui, "Début source", &mut clip.source_in_us);
        changed |= time_field(ui, "Durée", &mut clip.duration_us);
        ui.horizontal(|ui| {
            ui.label("Volume");
            changed |= ui
                .add(egui::Slider::new(&mut clip.gain, 0.0..=4.0).show_value(true))
                .changed();
        });
        changed |= time_field(ui, "Fondu d’entrée", &mut clip.fade_in_us);
        changed |= time_field(ui, "Fondu de sortie", &mut clip.fade_out_us);
        ui.add_space(8.0);
        ui.label("Texte de narration associé");
        changed |= ui
            .add(
                egui::TextEdit::multiline(&mut clip.narration_text)
                    .desired_rows(3)
                    .hint_text("Texte prononcé dans ce segment…"),
            )
            .changed();
        if changed {
            if let Some(asset) = &asset {
                clip.source_in_us = clip
                    .source_in_us
                    .clamp(0, asset.duration_us.saturating_sub(1));
                clip.duration_us = clip
                    .duration_us
                    .clamp(1, asset.duration_us.saturating_sub(clip.source_in_us));
            }
            clip.start_us = clip.start_us.clamp(
                0,
                crate::editing_studio::MAX_COMPOSITION_DURATION_US.saturating_sub(clip.duration_us),
            );
            clip.fade_in_us = clip.fade_in_us.min(clip.duration_us);
            clip.fade_out_us = clip.fade_out_us.min(clip.duration_us);
            workspace
                .composition
                .snapshot_undo_coalesced(&format!("audio:{clip_id}"));
            if let Some(active) = &mut workspace.composition.active
                && let Some(stored) = active
                    .audio_clips
                    .iter_mut()
                    .find(|item| item.clip_id == clip_id)
            {
                *stored = clip;
            }
            workspace.composition.mark_changed();
        }
    });
    if track_locked {
        ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
    } else {
        ui.add_space(8.0);
        let delete_btn = egui::Button::new(
            egui::RichText::new("🗑 Supprimer le clip").color(egui::Color32::from_rgb(235, 87, 87)),
        );
        if ui
            .add(delete_btn)
            .on_hover_text("Supprimer ce clip de la timeline (Suppr)")
            .clicked()
        {
            workspace.composition.remove_selected();
        }
    }
}

fn time_field(ui: &mut egui::Ui, label: &str, value_us: &mut i64) -> bool {
    let mut seconds = *value_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        ui.label(label);
        let changed = ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(if label == "Durée" { 0.001 } else { 0.0 }..=21_600.0)
                    .speed(0.05)
                    .suffix(" s"),
            )
            .changed();
        if changed {
            *value_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        }
        changed
    })
    .inner
}

pub(crate) fn timeline_resize_handle(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    _content_rect: egui::Rect,
    panel_rect: egui::Rect,
    timeline_height: f32,
    minimum_height: f32,
    maximum_height: f32,
) {
    let divider_y = panel_rect.top();
    let hit_rect = egui::Rect::from_min_max(
        egui::pos2(panel_rect.left(), divider_y - 4.0),
        egui::pos2(panel_rect.right(), divider_y + 4.0),
    );
    let response = ui
        .interact(
            hit_rect,
            ui.id().with("studio-timeline-resize-handle"),
            egui::Sense::drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            "Redimensionner la hauteur de la timeline",
        )
    });
    let response = response.on_hover_text(
        "Glisser toute la séparation vers le haut agrandit la timeline; vers le bas, la réduit.",
    );

    let drag_height = response.dragged().then(|| {
        let delta_y = ctx.input(|input| input.pointer.delta().y);
        (timeline_height - delta_y).clamp(minimum_height, maximum_height)
    });
    if let Some(height) = drag_height {
        if (height - timeline_height).abs() > f32::EPSILON {
            workspace.timeline_height_override = Some(height);
            ctx.request_repaint();
        }
    }

    let active = response.hovered() || response.dragged();
    let grip_color = if active { ACCENT() } else { GRID() };
    let painter = ui.painter();
    // The timeline panel's top border is the full-width divider; only the
    // subtle center grip is painted over it.
    for offset in [-1.0, 1.0] {
        painter.line_segment(
            [
                egui::pos2(
                    panel_rect.center().x - TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
                egui::pos2(
                    panel_rect.center().x + TIMELINE_RESIZE_GRIP_WIDTH * 0.5,
                    panel_rect.top() + offset,
                ),
            ],
            egui::Stroke::new(1.0, grip_color),
        );
    }
}

const TIMELINE_NAVIGATION_TOP_GAP: f32 = 3.0;

fn timeline_navigation_reserved_height(
    workspace: &StudioWorkspace,
    max_duration_seconds: f64,
    item_spacing_y: f32,
) -> (bool, f32) {
    let show_navigation =
        super::editing_studio_rush_ui::navigation_visible(workspace, max_duration_seconds);
    let reserved = if show_navigation {
        item_spacing_y
            + TIMELINE_NAVIGATION_TOP_GAP
            + super::editing_studio_rush_ui::TIMELINE_NAVIGATION_HEIGHT
    } else {
        0.0
    };
    (show_navigation, reserved)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_timeline_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    height: f32,
    expanded: bool,
    compact: bool,
    show_chronology_tabs: bool,
    project_title: &str,
) -> Option<egui::Rect> {
    let (share_context, duration_us, track_layout) = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            return None;
        };
        (
            crate::editing_studio::TimelineShareContext {
                project_id: workspace.composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision: workspace.composition.edit_revision(),
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
            },
            composition.duration_us(),
            timeline_track_layout(composition),
        )
    };
    let max_duration_seconds = (duration_us as f64 / 1_000_000.0).max(10.0);
    super::editing_studio_rush_ui::normalize_view(workspace, max_duration_seconds);
    let actual_height = ui.available_height().max(height);
    let (panel_rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), actual_height),
        egui::Sense::hover(),
    );
    let panel_painter = ui.painter_at(panel_rect);
    panel_painter.rect_filled(panel_rect, egui::CornerRadius::ZERO, PANEL());
    panel_painter.line_segment(
        [panel_rect.left_top(), panel_rect.right_top()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let margin = if compact { 4.0 } else { 5.0 };
    let mut content_top = panel_rect.top() + margin;
    if show_chronology_tabs {
        let tabs_top = panel_rect.top() + 4.0;
        panel_painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(panel_rect.left(), panel_rect.top() + 1.0),
                egui::pos2(panel_rect.right(), tabs_top),
            ),
            egui::CornerRadius::ZERO,
            STRIP(),
        );
        let tabs_area = egui::Rect::from_min_max(
            egui::pos2(panel_rect.left(), tabs_top),
            egui::pos2(panel_rect.right(), panel_rect.bottom()),
        );
        let mut tabs_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("studio-timeline-chronology-tabs")
                .max_rect(tabs_area)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        tabs_ui.spacing_mut().item_spacing.y = 0.0;
        tabs_ui.set_clip_rect(ui.clip_rect().intersect(tabs_area));
        let bar_rect = chronology_tabs::chronology_tabs_bar(&mut tabs_ui, ctx, workspace);
        chronology_tabs::chronology_rename_dialog(ctx, &mut workspace.composition);
        #[cfg(test)]
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new("studio-timeline-test-chronology-bar-rect"),
                bar_rect,
            );
            data.insert_temp(egui::Id::new("studio-timeline-test-panel-rect"), panel_rect);
        });
        content_top = bar_rect.bottom() + margin;
    }
    let content_rect = egui::Rect::from_min_max(
        egui::pos2(panel_rect.left() + margin, content_top),
        egui::pos2(
            (panel_rect.right() - margin).max(panel_rect.left() + margin),
            (panel_rect.bottom() - margin).max(content_top),
        ),
    );
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-timeline-panel")
            .max_rect(content_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
    let panel_top = panel_ui.cursor().min.y;
    super::editing_studio_rush_ui::toolbar(
        &mut panel_ui,
        ctx,
        workspace,
        editor_ui,
        max_duration_seconds,
        true,
        super::TrackContentApp::ffmpeg_executable(),
        expanded,
    );
    if !expanded && editor_ui.view == EditingStudioView::Rhythm {
        super::editing_studio_ab_ui::draw_timeline_controls(
            &mut panel_ui,
            ctx,
            workspace,
            editor_ui,
        );
    }
    if editor_ui.broll_assembly.active && editor_ui.view == EditingStudioView::Rhythm {
        super::editing_studio_broll_ui::draw_timeline_controls(
            &mut panel_ui,
            ctx,
            &mut workspace.composition,
            &mut editor_ui.broll_assembly,
        );
    }
    let share_targets = workspace
        .composition
        .timeline_share_selection()
        .targets()
        .to_vec();
    let clip_details = workspace
        .composition
        .active
        .as_ref()
        .map_or_else(Default::default, |composition| {
            share_selection::target_clip_details(composition, &share_targets)
        });
    share_selection::selection_bar(
        &mut panel_ui,
        &mut workspace.composition,
        &track_layout,
        share_context,
        &clip_details,
    );
    work_area::draw_hud(&mut panel_ui, ctx, workspace, &track_layout, project_title);
    let _controls_height = panel_ui.cursor().min.y - panel_top;
    let ruler_height = RULER_HEIGHT;
    let (ruler_slot_rect, ruler_response) = panel_ui.allocate_exact_size(
        egui::vec2(panel_ui.available_width(), ruler_height),
        egui::Sense::click_and_drag(),
    );
    let can_create_track = track_layout.len() < crate::editing_studio::MAX_COMPOSITION_TRACKS;
    let create_track_drop_allowed = can_create_track
        && !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
        && !workspace.composition.read_only();
    let sequence_clip_drag_active = egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
        .is_some()
        && !workspace.composition.timeline_share_selection().enabled()
        && !editor_ui.video_ab_assembly.active
        && !editor_ui.broll_assembly.active
        && !workspace.composition.read_only();
    let timeline_sequence_clip_drag_active = timeline_narrative_clip_drag_active(
        ctx,
        workspace,
        workspace.composition.timeline_share_selection().enabled(),
        editor_ui.video_ab_assembly.active || editor_ui.broll_assembly.active,
    );
    let create_track_drop_active = create_track_drop_allowed
        && (egui::DragAndDrop::payload::<String>(ctx).is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| composition.asset(asset_id.as_str()))
                .is_some()
        }) || workspace.composition.timeline_drag_can_create_track()
            || egui::DragAndDrop::payload::<super::editing_studio_quiz_ui::QuizTemplateDragPayload>(
                ctx,
            )
            .is_some()
            || egui::DragAndDrop::payload::<
                super::editing_studio_template_ui::MotionTemplateDragPayload,
            >(ctx)
            .is_some()
            || egui::DragAndDrop::payload::<
                super::editing_studio_text_panel_ui::TextInsertDragPayload,
            >(ctx)
            .is_some()
            || sequence_clip_drag_active || timeline_sequence_clip_drag_active);
    let (show_navigation, reserved_footer_height) = timeline_navigation_reserved_height(
        workspace,
        max_duration_seconds,
        panel_ui.spacing().item_spacing.y,
    );
    let rows_available_height = panel_ui.available_height();
    let rows_viewport_height = (rows_available_height - reserved_footer_height).max(22.0);
    let row_count = track_layout.len() + usize::from(create_track_drop_active);
    // Preserve the measured CapCut row scale in wide timelines; compact views
    // share the available height and scroll when the lanes no longer fit.
    let row_height =
        (rows_viewport_height / row_count.max(1) as f32).clamp(22.0, TIMELINE_ROW_MAX_HEIGHT);
    let rows_content_height = row_height * row_count as f32;
    let tracks_scrollable = rows_content_height > rows_viewport_height + 1.0;
    let scroll_output = egui::ScrollArea::vertical()
        .id_salt("studio-timeline-track-rows")
        .max_height(rows_viewport_height)
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(&mut panel_ui, |rows_ui| {
            let (rect, background_response) = rows_ui.allocate_exact_size(
                egui::vec2(rows_ui.available_width(), rows_content_height),
                egui::Sense::click_and_drag(),
            );
            paint_timeline(
                rows_ui,
                ctx,
                workspace,
                editor_ui,
                rect,
                &background_response,
                max_duration_seconds,
                0.0,
                row_height,
                &track_layout,
                create_track_drop_active,
                tracks_scrollable,
                expanded,
                project_title,
            );
            if create_track_drop_active
                && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
                && rows_ui.clip_rect().contains(position)
                && position.x
                    >= timeline_time_scale(rect, workspace, max_duration_seconds).timeline_left
                && position.y >= rows_ui.clip_rect().bottom() - 30.0
            {
                let row_top = rect.top() + row_height * track_layout.len() as f32;
                let new_track_row = egui::Rect::from_min_max(
                    egui::pos2(rect.left(), row_top),
                    egui::pos2(rect.right(), row_top + row_height),
                );
                rows_ui.scroll_to_rect(new_track_row, Some(egui::Align::BOTTOM));
                ctx.request_repaint();
            }
        });
    #[cfg(test)]
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("studio-timeline-test-rows-viewport-rect"),
            scroll_output.inner_rect,
        );
    });
    let ruler_rect = egui::Rect::from_min_max(
        ruler_slot_rect.left_top(),
        egui::pos2(scroll_output.inner_rect.right(), ruler_slot_rect.bottom()),
    );
    paint_timeline_ruler(
        ui,
        ctx,
        workspace,
        ruler_rect,
        &ruler_response,
        max_duration_seconds,
    );
    timeline_motion_status_indicator(ui, ruler_rect, workspace.player.motion_cache_status());
    if show_navigation {
        panel_ui.add_space(TIMELINE_NAVIGATION_TOP_GAP);
        super::editing_studio_rush_ui::navigation(&mut panel_ui, workspace, max_duration_seconds);
    }
    Some(panel_rect)
}

fn timeline_motion_status_indicator(
    ui: &mut egui::Ui,
    ruler_rect: egui::Rect,
    status: Option<&str>,
) {
    let Some(status) = status else {
        return;
    };
    let unavailable = status.to_ascii_lowercase().contains("indisponible");
    let color = if unavailable { ERROR() } else { ACCENT() };
    let font = ui_font(ui.ctx(), TEXT_SMALL);
    let label = if unavailable { "Motion !" } else { "Motion" };
    let text_size = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), color)
        .size();
    let size = egui::vec2(text_size.x + 12.0, text_size.y + 6.0);
    let rect = egui::Rect::from_min_size(
        egui::pos2(ruler_rect.left() + 5.0, ruler_rect.top() + 2.0),
        size,
    );
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(5),
        egui::Color32::from_black_alpha(180),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        color,
    );
    ui.interact(
        rect,
        egui::Id::new("studio-timeline-motion-cache-status"),
        egui::Sense::hover(),
    )
    .on_hover_text(status);
}

#[derive(Clone, Copy)]
struct TimelineTimeScale {
    timeline_left: f32,
    timeline_right: f32,
    timeline_width: f32,
    start: f64,
    end: f64,
    span: f64,
    px_per_second: f64,
}

fn timeline_time_scale(
    rect: egui::Rect,
    workspace: &StudioWorkspace,
    duration_seconds: f64,
) -> TimelineTimeScale {
    let label_width = (rect.width() * 0.085).clamp(148.0, 170.0);
    let timeline_left = rect.left() + label_width;
    let timeline_right = rect.right() - 2.0;
    let timeline_width = (timeline_right - timeline_left).max(1.0);
    let span = (duration_seconds
        / workspace
            .timeline_zoom
            .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM) as f64)
        .max(0.1);
    let start = workspace
        .timeline_start_seconds
        .clamp(0.0, (duration_seconds - span).max(0.0));
    let end = start + span;
    TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second: timeline_width as f64 / span.max(0.1),
    }
}

fn timeline_major_step(span: f64, timeline_width: f32, fps: f64) -> f64 {
    let desired_step = span * 76.0 / timeline_width.max(1.0) as f64;
    [
        1.0 / fps.max(1.0),
        2.0 / fps.max(1.0),
        5.0 / fps.max(1.0),
        0.1,
        0.25,
        0.5,
        1.0,
        2.0,
        5.0,
        10.0,
        15.0,
        30.0,
        60.0,
        120.0,
        300.0,
        600.0,
        900.0,
        1800.0,
        3600.0,
        7200.0,
        14400.0,
        28800.0,
        57600.0,
    ]
    .into_iter()
    .filter(|step| *step >= desired_step)
    .min_by(f64::total_cmp)
    .unwrap_or_else(|| {
        let magnitude = 10.0_f64.powf(desired_step.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= desired_step)
            .unwrap_or(desired_step)
    })
}

#[cfg(test)]
mod timeline_major_step_tests {
    use super::*;

    #[test]
    fn long_zoomed_out_compositions_keep_ruler_ticks_spaced() {
        let composition_duration_seconds = 6.0 * 60.0 * 60.0;
        let visible_span_seconds = composition_duration_seconds / 0.1;
        let timeline_width = 1_200.0;
        let step = timeline_major_step(visible_span_seconds, timeline_width, 30.0);

        assert_eq!(step, 14_400.0);
        assert!(step * timeline_width as f64 / visible_span_seconds >= 76.0);

        let narrow_view_step = timeline_major_step(visible_span_seconds, 100.0, 30.0);
        assert_eq!(narrow_view_step, 200_000.0);
        assert!(narrow_view_step * 100.0 / visible_span_seconds >= 76.0);
    }
}

fn playhead_hover_cursor(ui: &egui::Ui, rect: egui::Rect, x: f32) {
    let hit_rect = egui::Rect::from_min_max(
        egui::pos2(x - 6.0, rect.top()),
        egui::pos2(x + 6.0, rect.bottom()),
    )
    .intersect(rect);
    if ui.rect_contains_pointer(hit_rect) {
        let cursor = if ui.ctx().dragged_id().is_some() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::ResizeHorizontal
        };
        ui.ctx().set_cursor_icon(cursor);
    }
}

pub(super) fn align_playhead_x(ctx: &egui::Context, x: f32) -> f32 {
    let pixels_per_point = ctx.pixels_per_point().max(0.1);
    ((x * pixels_per_point - 0.5).round() + 0.5) / pixels_per_point
}

fn paint_timeline_ruler(
    ui: &egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    rect: egui::Rect,
    response: &egui::Response,
    duration_seconds: f64,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS());
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    let share_mode = workspace.composition.timeline_share_selection().enabled();
    painter.line_segment(
        [
            egui::pos2(scale.timeline_left, rect.top()),
            egui::pos2(scale.timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(scale.span, scale.timeline_width, fps);
    let first_tick = (scale.start / major_step).floor() as i64;
    let tick_count = ((scale.end - scale.start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < scale.start || time > scale.end {
            continue;
        }
        let x = scale.timeline_left + ((time - scale.start) * scale.px_per_second) as f32;
        painter.line_segment(
            [
                egui::pos2(x, rect.top()),
                egui::pos2(x, (rect.top() + 8.0).min(rect.bottom())),
            ],
            egui::Stroke::new(1.0, TEXT_DISABLED()),
        );
        painter.text(
            egui::pos2(x + 4.0, rect.top() + 4.0),
            egui::Align2::LEFT_TOP,
            format_timestamp(time),
            mono_font(ctx, TEXT_MONO),
            TEXT_MUTED(),
        );
    }

    let work_area_gesture_active = work_area::paint_ruler(ui, ctx, workspace, rect, &scale);

    if let Some(composition) = workspace.composition.active.as_ref() {
        for marker in &composition.timeline_markers {
            let marker_seconds = marker.time_us as f64 / 1_000_000.0;
            if marker_seconds < scale.start || marker_seconds > scale.end {
                continue;
            }
            let x = align_playhead_x(
                ctx,
                scale.timeline_left + ((marker_seconds - scale.start) * scale.px_per_second) as f32,
            );
            let marker_color = if marker.label.starts_with("Révision") {
                WORK_AREA_ACCENT()
            } else {
                ACCENT()
            };
            painter.line_segment(
                [
                    egui::pos2(x, rect.top() + 7.0),
                    egui::pos2(x, rect.bottom()),
                ],
                egui::Stroke::new(1.0, marker_color.gamma_multiply(0.58)),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 5.0, rect.top() + 1.0),
                    egui::pos2(x + 5.0, rect.top() + 1.0),
                    egui::pos2(x, rect.top() + 8.0),
                ],
                marker_color,
                egui::Stroke::NONE,
            ));
            ui.interact(
                egui::Rect::from_center_size(
                    egui::pos2(x, rect.top() + 6.0),
                    egui::vec2(14.0, 14.0),
                ),
                egui::Id::new(("studio-timeline-marker-tooltip", marker.marker_id.as_str())),
                egui::Sense::hover(),
            )
            .on_hover_text(&marker.label);
        }
    }

    let marker_context_id = egui::Id::new((
        "studio-timeline-marker-context",
        workspace
            .composition
            .active
            .as_ref()
            .map(|composition| composition.composition_id.as_str()),
    ));
    if response.secondary_clicked() {
        let target = response
            .interact_pointer_pos()
            .filter(|position| {
                position.x >= scale.timeline_left && position.x <= scale.timeline_right
            })
            .map(|position| {
                let time_us = ((scale.start
                    + (position.x - scale.timeline_left) as f64 / scale.px_per_second)
                    * 1_000_000.0)
                    .round() as i64;
                let time_us = time_us.clamp(0, crate::editing_studio::MAX_COMPOSITION_DURATION_US);
                let marker_id = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        composition
                            .timeline_markers
                            .iter()
                            .filter_map(|marker| {
                                let marker_seconds = marker.time_us as f64 / 1_000_000.0;
                                let marker_x = scale.timeline_left
                                    + ((marker_seconds - scale.start) * scale.px_per_second) as f32;
                                ((marker_x - position.x).abs() <= 8.0)
                                    .then_some((marker_x - position.x).abs())
                                    .map(|distance| (distance, marker.marker_id.clone()))
                            })
                            .min_by(|left, right| left.0.total_cmp(&right.0))
                            .map(|(_, marker_id)| marker_id)
                    });
                (marker_id, time_us)
            });
        ui.ctx().data_mut(|data| {
            if let Some(target) = target {
                data.insert_temp(marker_context_id, target);
            } else {
                data.remove_temp::<(Option<String>, i64)>(marker_context_id);
            }
        });
    }
    response.context_menu(|menu| {
        let target = menu
            .ctx()
            .data(|data| data.get_temp::<(Option<String>, i64)>(marker_context_id));
        match target {
            Some((Some(marker_id), _)) => {
                if menu
                    .add_enabled(
                        workspace.composition.can_add_timeline_marker(),
                        egui::Button::new("Supprimer le marqueur"),
                    )
                    .clicked()
                {
                    workspace
                        .composition
                        .apply_edit(TimelineEdit::DeleteMarker { marker_id });
                    menu.close();
                }
            }
            Some((None, time_us)) => {
                if menu
                    .add_enabled(
                        workspace.composition.can_add_timeline_marker(),
                        egui::Button::new("Ajouter un marqueur ici"),
                    )
                    .clicked()
                {
                    let label_index = workspace
                        .composition
                        .active
                        .as_ref()
                        .map_or(1, |composition| composition.timeline_markers.len() + 1);
                    workspace.composition.apply_edit(TimelineEdit::AddMarker {
                        marker_id: uuid::Uuid::new_v4().to_string(),
                        time_us,
                        label: format!("Marqueur {label_index}"),
                    });
                    menu.close();
                }
            }
            None => {
                menu.label(
                    "Cliquez avec le bouton droit sur la règle pour modifier les marqueurs.",
                );
            }
        }
    });

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= scale.start && playhead_seconds <= scale.end {
        let x = align_playhead_x(
            ctx,
            scale.timeline_left + ((playhead_seconds - scale.start) * scale.px_per_second) as f32,
        );
        if !share_mode {
            playhead_hover_cursor(ui, rect, x);
        }
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, PLAYHEAD()),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(x - 4.0, rect.top()),
                egui::pos2(x + 4.0, (rect.top() + 8.0).min(rect.bottom())),
            ),
            egui::CornerRadius::same(1),
            PLAYHEAD_HANDLE(),
        );
    }
    if !share_mode
        && let Some(pointer_pos) = response.hover_pos()
        && pointer_pos.x >= scale.timeline_left
        && pointer_pos.x <= scale.timeline_right
    {
        let playhead_x =
            scale.timeline_left + ((playhead_seconds - scale.start) * scale.px_per_second) as f32;
        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
        let cursor = if response.dragged() {
            egui::CursorIcon::Grabbing
        } else if over_playhead {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::PointingHand
        };
        ctx.set_cursor_icon(cursor);
        if !over_playhead {
            let time_seconds =
                scale.start + (pointer_pos.x - scale.timeline_left) as f64 / scale.px_per_second;
            let body_rect = egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right(), ui.clip_rect().bottom()),
            );
            paint_ruler_scrub_indicator(
                ui,
                &ui.painter(),
                rect,
                body_rect,
                pointer_pos,
                time_seconds,
            );
        }
    }
    if !share_mode && response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if share_mode {
        if let Some((fps_num, fps_den, duration_us)) =
            workspace.composition.active.as_ref().map(|composition| {
                (
                    composition.fps_num,
                    composition.fps_den,
                    composition.duration_us(),
                )
            })
        {
            share_selection::handle_range_drag(
                response,
                &mut workspace.composition,
                fps_num,
                fps_den,
                duration_us,
                scale.timeline_left,
                scale.timeline_right,
                scale.start,
                scale.px_per_second,
            );
        }
    }
    if !share_mode
        && !work_area_gesture_active
        && (response.clicked() || response.dragged())
        && let Some(position) = response.interact_pointer_pos()
        && position.x >= scale.timeline_left
        && position.x <= scale.timeline_right
    {
        let seconds = scale.start + (position.x - scale.timeline_left) as f64 / scale.px_per_second;
        super::editing_studio_rush_ui::seek(workspace, seconds);
    }
    if ui.rect_contains_pointer(rect) {
        let (scroll, zoom_modifier, position, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl || input.modifiers.shift,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        if scroll != egui::Vec2::ZERO || (zoom_delta - 1.0).abs() > f32::EPSILON {
            if zoom_modifier || (zoom_delta - 1.0).abs() > f32::EPSILON {
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - scale.timeline_left) / scale.timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = scale.start + ratio * scale.span;
                let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                    scroll.y
                } else {
                    scroll.x
                };
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    if (zoom_delta - 1.0).abs() > f32::EPSILON {
                        zoom_delta
                    } else {
                        (scroll_amount * 0.01).exp()
                    },
                    duration_seconds,
                    anchor,
                    ratio,
                );
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (scale.start
                    - delta as f64 / scale.px_per_second)
                    .clamp(0.0, (duration_seconds - scale.span).max(0.0));
            }
            ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
            ctx.request_repaint();
        }
    }
}

fn paint_timeline(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    rect: egui::Rect,
    background_response: &egui::Response,
    duration_seconds: f64,
    ruler_height: f32,
    row_height: f32,
    track_layout: &[TimelineTrack],
    create_track_drop_active: bool,
    tracks_scrollable: bool,
    composition_layers: bool,
    project_title: &str,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, CANVAS());
    let scale = timeline_time_scale(rect, workspace, duration_seconds);
    let share_mode = workspace.composition.timeline_share_selection().enabled();
    let ab_mode = editor_ui.video_ab_assembly.active || editor_ui.broll_assembly.active;
    let link_source_id = workspace
        .composition
        .pending_link_source()
        .map(str::to_owned);
    let sequence_clip_drag_cancelled = ctx.data(|data| {
        data.get_temp::<bool>(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID))
            .unwrap_or(false)
    });
    let (share_targets, share_preview) = {
        let selection = workspace.composition.timeline_share_selection();
        (selection.targets().to_vec(), selection.range_preview())
    };
    let share_grid = workspace.composition.active.as_ref().map(|composition| {
        (
            composition.fps_num,
            composition.fps_den,
            composition.duration_us(),
        )
    });
    let TimelineTimeScale {
        timeline_left,
        timeline_right,
        timeline_width,
        start,
        end,
        span,
        px_per_second,
    } = scale;
    #[cfg(test)]
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("sequence-drag-test-timeline-geometry"),
            (
                rect,
                timeline_left,
                timeline_right,
                start,
                px_per_second,
                ruler_height,
                row_height,
            ),
        )
    });
    let dragged_asset_id = (!ab_mode)
        .then(|| egui::DragAndDrop::payload::<String>(ctx))
        .flatten();
    let dragged_text_preset = (!share_mode && !ab_mode && !workspace.composition.read_only())
        .then(|| {
            egui::DragAndDrop::payload::<
                super::editing_studio_text_panel_ui::TextInsertDragPayload,
            >(ctx)
            .as_deref()
            .map(|payload| payload.preset)
        })
        .flatten();
    let dragged_media_asset = !share_mode
        && !ab_mode
        && dragged_asset_id.as_ref().is_some_and(|asset_id| {
            workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| composition.asset(asset_id.as_str()).is_some())
        });
    let dragged_quiz_template = (!share_mode && !ab_mode && !workspace.composition.read_only())
        .then(|| {
            egui::DragAndDrop::payload::<super::editing_studio_quiz_ui::QuizTemplateDragPayload>(
                ctx,
            )
            .as_deref()
            .cloned()
        })
        .flatten();
    let dragged_motion_template = (!share_mode && !ab_mode && !workspace.composition.read_only())
        .then(|| {
            egui::DragAndDrop::payload::<
                super::editing_studio_template_ui::MotionTemplateDragPayload,
            >(ctx)
            .as_deref()
            .cloned()
        })
        .flatten();
    let dragged_effect = (!share_mode && !ab_mode && !workspace.composition.read_only())
        .then(|| {
            egui::DragAndDrop::payload::<EffectDragPayload>(ctx)
                .as_deref()
                .copied()
        })
        .flatten();
    let dragged_sequence_clip = (!share_mode
        && !ab_mode
        && !sequence_clip_drag_cancelled
        && !workspace.composition.read_only())
    .then(|| {
        egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
            .as_deref()
            .cloned()
    })
    .flatten();
    let dragging_sequence_clip_on_timeline =
        timeline_narrative_clip_drag_active(ctx, workspace, share_mode, ab_mode);
    let dragging_movable_timeline_clip = workspace.composition.timeline_drag_can_create_track();
    let mut drop_row = if !share_mode
        && !ab_mode
        && (workspace.composition.timeline_drag_active()
            || dragged_asset_id.is_some()
            || dragged_quiz_template.is_some()
            || dragged_motion_template.is_some()
            || dragged_text_preset.is_some()
            || dragged_sequence_clip.is_some()
            || dragging_sequence_clip_on_timeline)
    {
        ctx.input(|input| input.pointer.hover_pos())
            .and_then(|position| {
                if !ui.clip_rect().contains(position)
                    || (position.x < timeline_left
                        && dragged_sequence_clip.is_none()
                        && !dragging_sequence_clip_on_timeline)
                    || (position.x < rect.left()
                        && (dragged_sequence_clip.is_some() || dragging_sequence_clip_on_timeline))
                    || position.y < rect.top() + ruler_height
                    || position.y >= rect.bottom()
                {
                    return None;
                }
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
                (row < track_layout.len() && !track_layout[row].locked
                    || (create_track_drop_active
                        && row == track_layout.len()
                        && (dragged_media_asset
                            || dragged_quiz_template.is_some()
                            || dragged_motion_template.is_some()
                            || dragged_text_preset.is_some()
                            || dragging_movable_timeline_clip
                            || dragged_sequence_clip.is_some()
                            || dragging_sequence_clip_on_timeline)))
                    .then_some(row)
            })
    } else {
        None
    };
    let mut sequence_drop_preview = dragged_sequence_clip.as_ref().and_then(|drag| {
        let position = ctx.input(|input| input.pointer.hover_pos())?;
        if !ui.clip_rect().contains(position)
            || (position.x < timeline_left && position.x < rect.left())
            || position.x > timeline_right
            || position.y < rect.top() + ruler_height
            || position.y >= rect.bottom()
        {
            return None;
        }
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let composition = workspace.composition.active.as_ref()?;
        let mut preview_composition = composition.clone();
        let target_track_id = if let Some(target_track) = track_layout.get(row) {
            target_track.track_id.clone()
        } else if create_track_drop_active && row == track_layout.len() {
            preview_composition.add_track()?
        } else {
            return None;
        };
        let (clip_start_us, duration_us, _) = composition.clip_timing_on_track(&drag.clip_id)?;
        let requested_center_us = (position.x >= timeline_left)
            .then(|| timeline_pointer_time_us(position.x, timeline_left, start, px_per_second));
        let requested_start_us = if position.x < timeline_left {
            clip_start_us
        } else {
            let pointer_time_us = requested_center_us?;
            drag.timeline_grab_offset_us.map_or_else(
                || pointer_time_us.saturating_sub(duration_us / 2),
                |grab_offset_us| pointer_time_us.saturating_sub(grab_offset_us),
            )
        };
        let requested_start_us = resolve_sequence_drop_start(
            workspace,
            &drag.sequence_id,
            &drag.clip_id,
            requested_start_us,
            px_per_second,
            position.x >= timeline_left,
        )?;
        let (target_index, translated_start_us) = sequence_drop_plan(
            composition,
            &drag.sequence_id,
            &drag.clip_id,
            requested_start_us,
            requested_center_us,
        )?;
        let target_start_us = translated_start_us.or_else(|| {
            sequence_clip_start_at_index(
                composition,
                &drag.sequence_id,
                &drag.clip_id,
                target_index,
            )
        })?;
        let valid = sequence_move_preview_valid(
            &preview_composition,
            &drag.sequence_id,
            &drag.clip_id,
            target_index,
            &target_track_id,
            translated_start_us,
        );
        Some((row, target_start_us, duration_us, valid))
    });
    let stale_sequence_drag = dragged_sequence_clip.as_ref().is_some_and(|drag| {
        workspace
            .composition
            .active
            .as_ref()
            .is_none_or(|composition| !sequence_drag_source_is_current(composition, drag))
    });
    if sequence_drop_preview.is_none() && stale_sequence_drag {
        sequence_drop_preview = ctx
            .input(|input| input.pointer.hover_pos())
            .filter(|position| {
                ui.clip_rect().contains(*position)
                    && position.x >= rect.left()
                    && position.x <= timeline_right
                    && position.y >= rect.top() + ruler_height
                    && position.y < rect.bottom()
            })
            .and_then(|position| {
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
                track_layout.get(row)?;
                let pointer_time_us = if position.x >= timeline_left {
                    timeline_pointer_time_us(position.x, timeline_left, start, px_per_second)
                } else {
                    (start.max(0.0) * 1_000_000.0).round() as i64
                };
                Some((
                    row,
                    pointer_time_us.saturating_sub(250_000).max(0),
                    500_000,
                    false,
                ))
            });
    }
    #[cfg(test)]
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("sequence-drag-test-invalid-preview"),
            sequence_drop_preview.is_some_and(|(_, _, _, valid)| !valid),
        )
    });
    if sequence_drop_preview.is_some_and(|(row, _, _, valid)| !valid && drop_row == Some(row)) {
        drop_row = None;
    }
    #[cfg(test)]
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::new("timeline-new-track-drop-probe"),
            (
                create_track_drop_active,
                drop_row,
                workspace.composition.timeline_drag_active(),
                workspace.composition.timeline_drag_can_create_track(),
            ),
        )
    });
    let timeline_drop_preview_clip_id = (create_track_drop_active
        && drop_row == Some(track_layout.len()))
    .then(|| {
        workspace
            .composition
            .timeline_drag_clip_id()
            .map(str::to_owned)
    })
    .flatten();

    let mut template_fold_chips: Vec<(f32, crate::editing_studio::TemplateInstanceMetadata)> =
        Vec::new();
    for (index, track) in track_layout.iter().enumerate() {
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        let is_selected =
            workspace.composition.selected_track_id.as_deref() == Some(track.track_id.as_str());
        painter.rect_filled(
            row_rect,
            egui::CornerRadius::ZERO,
            if is_selected {
                ROW_SELECTED()
            } else {
                CANVAS()
            },
        );
        if !track.visible {
            painter.rect_filled(row_rect, egui::CornerRadius::ZERO, track_hidden_row_tint());
        }
        if drop_row == Some(index) {
            painter.rect_filled(row_rect, egui::CornerRadius::ZERO, alpha(ACCENT(), 38));
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, ACCENT()),
                egui::StrokeKind::Inside,
            );
        }
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, GRID()),
        );
        let displayed_name = if composition_layers {
            track
                .name
                .strip_prefix("Piste ")
                .filter(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or_else(|| track.name.clone(), |suffix| format!("Calque {suffix}"))
        } else {
            track.name.clone()
        };
        let is_visual_track = track.name.to_ascii_lowercase().contains("visuel");
        let displayed_name = if is_visual_track && !displayed_name.contains('✦') {
            format!("✦ {displayed_name}")
        } else {
            displayed_name
        };
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                &displayed_name,
                ui_font(ui.ctx(), TEXT_SMALL),
                if track.visible { TEXT() } else { TEXT_MUTED() },
            );
        let track_response = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left, row_top + row_height),
            ),
            egui::Id::new(("studio-track-label", track.track_id.as_str())),
            egui::Sense::click(),
        );
        if track_response.clicked() && !share_mode {
            workspace.composition.select_track(&track.track_id);
        }
        let track_response = track_response.on_hover_text(if share_mode {
            format!("{} · incluse dans les plages cochées", displayed_name)
        } else {
            format!(
                "{} · sélectionne ce {} pour y ajouter les prochains clips",
                displayed_name,
                if composition_layers {
                    "calque"
                } else {
                    "piste"
                }
            )
        });
        track_controls::interact(
            ui,
            ctx,
            workspace,
            track,
            rect.left(),
            row_top,
            row_height,
            share_mode,
            composition_layers,
            &displayed_name,
            Some(&track_response),
        );
        let marker_response = ui.interact(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), row_top),
                egui::pos2(rect.left() + 22.0, row_top + row_height),
            ),
            egui::Id::new(("studio-track-type-marker", track.track_id.as_str())),
            egui::Sense::hover(),
        );
        let role_label = workspace
            .composition
            .active
            .as_ref()
            .map(|composition| {
                match crate::editing_studio::track_content_role(composition, &track.track_id) {
                    crate::editing_studio::TrackContentRole::Visual => "Piste vidéo / image",
                    crate::editing_studio::TrackContentRole::Text => "Piste texte",
                    crate::editing_studio::TrackContentRole::Audio => "Piste audio",
                    crate::editing_studio::TrackContentRole::Empty => "Piste disponible",
                    crate::editing_studio::TrackContentRole::Mixed => "Piste mixte",
                }
            })
            .unwrap_or("Piste disponible");
        marker_response.on_hover_text(role_label);

        // En-tête de gabarit motion : mémorisé ici pour être dessiné après les clips.
        if let Some(composition) = workspace.composition.active.as_ref() {
            for instance in &composition.template_instances {
                if composition
                    .clip_timing_on_track(&instance.master_clip_id)
                    .is_some_and(|(_, _, track_id)| track_id == track.track_id)
                {
                    template_fold_chips.push((row_top, instance.clone()));
                }
            }
        }
    }
    if create_track_drop_active {
        let index = track_layout.len();
        let row_top = rect.top() + ruler_height + row_height * index as f32;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(rect.left(), row_top),
            egui::pos2(timeline_right, row_top + row_height),
        );
        painter.rect_filled(row_rect, egui::CornerRadius::ZERO, CANVAS());
        if drop_row == Some(index) {
            painter.rect_filled(row_rect, egui::CornerRadius::ZERO, alpha(ACCENT(), 38));
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, ACCENT()),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_stroke(
                row_rect.shrink(1.0),
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.0, SEPARATOR()),
                egui::StrokeKind::Inside,
            );
        }
        track_controls::paint_placeholder(&painter, rect.left(), row_top, row_height);
        painter
            .with_clip_rect(egui::Rect::from_min_max(
                egui::pos2(rect.left() + 104.0, row_top),
                egui::pos2(timeline_left - 4.0, row_top + row_height),
            ))
            .text(
                egui::pos2(rect.left() + 104.0, row_top + row_height * 0.5),
                egui::Align2::LEFT_CENTER,
                if composition_layers {
                    format!("Calque {}", index + 1)
                } else {
                    format!("Piste {}", index + 1)
                },
                ui_font(ui.ctx(), TEXT_SMALL),
                if drop_row == Some(index) {
                    TEXT()
                } else {
                    TEXT_MUTED()
                },
            );
        painter.line_segment(
            [row_rect.left_bottom(), row_rect.right_bottom()],
            egui::Stroke::new(1.0, GRID()),
        );
    }
    track_controls::rename_dialog(ctx, &mut workspace.composition, composition_layers);
    painter.line_segment(
        [
            egui::pos2(timeline_left, rect.top()),
            egui::pos2(timeline_left, rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    let major_step = timeline_major_step(span, timeline_width, fps);
    let first_tick = (start / major_step).floor() as i64;
    let tick_count = ((end - start) / major_step).ceil().max(1.0) as i64;
    for index in 0..=tick_count {
        let time = (first_tick + index) as f64 * major_step;
        if time < start || time > end {
            continue;
        }
        let x = timeline_left + ((time - start) * px_per_second) as f32;
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, GRID()),
        );
    }

    let folded_members = workspace.composition.folded_template_member_ids();
    let clips = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            let hidden_tracks = composition.folded_template_hidden_track_ids();
            let mut clips = Vec::new();
            clips.extend(
                composition
                    .video_clips
                    .iter()
                    .filter(|clip| {
                        !hidden_tracks.contains(&clip.track_id)
                            && !folded_members.contains(&clip.clip_id)
                    })
                    .map(|clip| {
                        let asset = composition.asset(&clip.asset_id);
                        let variations = composition.clip_visual_variations(&clip.clip_id);
                        let mut variation_labels = Vec::new();
                        if variations.flip_horizontal {
                            variation_labels.push("Miroir");
                        }
                        if variations.reframe_crop {
                            variation_labels.push("Recadrage +4 %");
                        }
                        if variations.slow_zoom {
                            variation_labels.push("Zoom lent");
                        }
                        if variations.subtle_look {
                            variation_labels.push("Look doux");
                        }
                        if composition.source_audio_is_muted(&clip.clip_id) {
                            variation_labels.push("Audio source coupé");
                        }
                        let fps = asset.map_or(fps, |asset| {
                            asset.fps_num as f64 / asset.fps_den.max(1) as f64
                        });
                        let is_visual_track = track_layout
                            .iter()
                            .find(|t| t.track_id == clip.track_id)
                            .is_some_and(|t| t.name.to_ascii_lowercase().contains("visuel"));
                        TimelineClip {
                            id: clip.clip_id.clone(),
                            label: asset
                                .map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone()),
                            kind_label: if is_visual_track { "✦ VISUELS" } else { "VIDÉO" },
                            start_us: clip.start_us,
                            duration_us: clip.duration_us,
                            row: track_row(track_layout, &clip.track_id),
                            fill: CLIP_VIDEO_BODY(),
                            kind: TimelineClipKind::Video,
                            disabled: composition.clip_is_disabled(&clip.clip_id),
                            effect_count: composition
                                .clip_effects
                                .get(&clip.clip_id)
                                .map_or(0, Vec::len),
                            variation_labels: clip_state_labels(
                                composition,
                                &clip.clip_id,
                                variation_labels,
                            ),
                            media: asset.map(|asset| TimelineClipMedia::Video {
                                asset_id: asset.asset_id.clone(),
                                path: asset.path.clone(),
                                frame_index: ((clip.source_in_us.max(0) as f64 / 1_000_000.0)
                                    * fps.max(1.0))
                                .round() as u64,
                            }),
                        }
                    }),
            );
            clips.extend(
                composition
                    .image_clips
                    .iter()
                    .filter(|clip| {
                        !hidden_tracks.contains(&clip.track_id)
                            && !folded_members.contains(&clip.clip_id)
                    })
                    .map(|clip| {
                        let asset = composition.asset(&clip.asset_id);
                        let is_visual_track = track_layout
                            .iter()
                            .find(|t| t.track_id == clip.track_id)
                            .is_some_and(|t| t.name.to_ascii_lowercase().contains("visuel"));
                        TimelineClip {
                            id: clip.clip_id.clone(),
                            label: asset
                                .map_or_else(|| "Image".to_owned(), |asset| asset.name.clone()),
                            kind_label: if is_visual_track { "✦ VISUELS" } else { "IMAGE" },
                            start_us: clip.start_us,
                            duration_us: clip.duration_us,
                            row: track_row(track_layout, &clip.track_id),
                            fill: CLIP_IMAGE_BODY(),
                            kind: TimelineClipKind::Image,
                            disabled: composition.clip_is_disabled(&clip.clip_id),
                            effect_count: composition
                                .clip_effects
                                .get(&clip.clip_id)
                                .map_or(0, Vec::len),
                            variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                            media: asset.map(|asset| TimelineClipMedia::Image {
                                asset_id: asset.asset_id.clone(),
                                path: asset.path.clone(),
                            }),
                        }
                    }),
            );
            clips.extend(
                composition
                    .text_clips
                    .iter()
                    .filter(|clip| {
                        !hidden_tracks.contains(&clip.track_id)
                            && !folded_members.contains(&clip.clip_id)
                    })
                    .map(|clip| {
                        if let Some(instance) = composition
                            .template_instances
                            .iter()
                            .find(|instance| instance.master_clip_id == clip.clip_id)
                        {
                            let template_name =
                                crate::editing_studio::find_any_manifest(&instance.template_id)
                                    .map(|manifest| manifest.name)
                                    .unwrap_or_else(|_| instance.template_id.clone());
                            let label = if instance.is_collapsed {
                                format!("{template_name} · {} pistes", instance.track_ids.len())
                            } else {
                                format!("{template_name} · Fond")
                            };
                            TimelineClip {
                                id: clip.clip_id.clone(),
                                label,
                                kind_label: "TEMPLATE",
                                start_us: clip.start_us,
                                duration_us: if instance.is_collapsed {
                                    instance.duration_us
                                } else {
                                    clip.duration_us
                                },
                                row: track_row(track_layout, &clip.track_id),
                                fill: CLIP_TEXT_BODY(),
                                kind: TimelineClipKind::Text,
                                disabled: composition.clip_is_disabled(&clip.clip_id),
                                effect_count: 0,
                                variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                                media: None,
                            }
                        } else {
                            TimelineClip {
                                id: clip.clip_id.clone(),
                                label: clip.text.clone(),
                                kind_label: "TEXTE",
                                start_us: clip.start_us,
                                duration_us: clip.duration_us,
                                row: track_row(track_layout, &clip.track_id),
                                fill: CLIP_TEXT_BODY(),
                                kind: TimelineClipKind::Text,
                                disabled: composition.clip_is_disabled(&clip.clip_id),
                                effect_count: 0,
                                variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                                media: None,
                            }
                        }
                    }),
            );
            clips.extend(composition.graphic_clips.iter().filter_map(|clip| {
                if hidden_tracks.contains(&clip.track_id) || folded_members.contains(&clip.clip_id) {
                    return None;
                }
                let collapsed = composition.template_instances.iter().find(|instance| {
                    instance.is_collapsed && instance.master_clip_id == clip.clip_id
                });
                let (label, kind_label, start_us, duration_us) = if let Some(instance) = collapsed {
                    let name = crate::editing_studio::find_any_manifest(&instance.template_id)
                        .map(|manifest| manifest.name)
                        .unwrap_or_else(|_| instance.template_id.clone());
                    (
                        format!("{name} · {} pistes", instance.track_ids.len()),
                        "TEMPLATE",
                        instance.start_us,
                        instance.duration_us,
                    )
                } else {
                    (clip.label.clone(), "GRAPHISME", clip.start_us, clip.duration_us)
                };
                Some(TimelineClip {
                    id: clip.clip_id.clone(),
                    label,
                    kind_label,
                    start_us,
                    duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: CLIP_SEQUENCER_BODY(),
                    kind: TimelineClipKind::Graphic,
                    disabled: composition.clip_is_disabled(&clip.clip_id),
                    effect_count: 0,
                    variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                    media: None,
                })
            }));
            clips.extend(composition.quiz_clips.iter().map(|clip| {
                let template = crate::quiz_video::get_template(&clip.draft.template_id);
                TimelineClip {
                    id: clip.clip_id.clone(),
                    label: format!("{} · {}", template.name, clip.draft.country().name),
                    kind_label: "QUIZ",
                    start_us: clip.start_us,
                    duration_us: clip.duration_us,
                    row: track_row(track_layout, &clip.track_id),
                    fill: CLIP_VIDEO_BODY(),
                    kind: TimelineClipKind::Quiz,
                    disabled: composition.clip_is_disabled(&clip.clip_id),
                    effect_count: 0,
                    variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                    media: None,
                }
            }));
            clips.extend(composition.image_sequencers.iter().map(|instance| {
                let layout_label = match instance.layout {
                    crate::editing_studio::image_sequencer::SequencerLayout::FullBleed => "Plein écran",
                    crate::editing_studio::image_sequencer::SequencerLayout::DetailPair => "Hero + détails",
                    crate::editing_studio::image_sequencer::SequencerLayout::CollageThree => "Mosaïque",
                    crate::editing_studio::image_sequencer::SequencerLayout::SplitCompare => "Split A/B",
                    crate::editing_studio::image_sequencer::SequencerLayout::Filmstrip => "Bande film",
                    crate::editing_studio::image_sequencer::SequencerLayout::AnnotatedCard => "Carte annotée",
                    crate::editing_studio::image_sequencer::SequencerLayout::TimelineAxis => "Chronologie",
                    crate::editing_studio::image_sequencer::SequencerLayout::ProofStats => "Preuve chiffrée",
                    crate::editing_studio::image_sequencer::SequencerLayout::RevealCta => "Révélation",
                };
                TimelineClip {
                    id: instance.instance_id.clone(),
                    label: format!("{} ({} img)", layout_label, instance.slots.len()),
                    kind_label: "SÉQUENCEUR",
                    start_us: instance.start_us,
                    duration_us: instance.duration_us,
                    row: track_row(track_layout, &instance.track_id),
                    fill: CLIP_SEQUENCER_BODY(),
                    kind: TimelineClipKind::Sequencer,
                    disabled: composition.clip_is_disabled(&instance.instance_id),
                    effect_count: 0,
                    variation_labels: clip_state_labels(composition, &instance.instance_id, Vec::new()),
                    media: None,
                }
            }));
            clips.extend(
                composition
                    .audio_clips
                    .iter()
                    .filter(|clip| {
                        !hidden_tracks.contains(&clip.track_id)
                            && !folded_members.contains(&clip.clip_id)
                    })
                    .map(|clip| {
                        let asset = composition.asset(&clip.asset_id);
                        TimelineClip {
                            id: clip.clip_id.clone(),
                            label: asset
                                .map_or_else(|| "Audio".to_owned(), |asset| asset.name.clone()),
                            kind_label: "AUDIO",
                            start_us: clip.start_us,
                            duration_us: clip.duration_us,
                            row: track_row(track_layout, &clip.track_id),
                            fill: if clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                                metadata.status
                                    == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                            }) {
                                STATUS_WARNING_BG()
                            } else {
                                CLIP_AUDIO_BODY()
                            },
                            kind: TimelineClipKind::Audio,
                            disabled: composition.clip_is_disabled(&clip.clip_id),
                            effect_count: 0,
                            variation_labels: clip_state_labels(composition, &clip.clip_id, Vec::new()),
                            media: asset.map(|asset| TimelineClipMedia::Audio {
                                asset_id: asset.asset_id.clone(),
                                waveform_path: asset.waveform_path.clone(),
                                is_candidate: clip.voiceover_generation.as_ref().is_some_and(
                                    |metadata| {
                                        metadata.status
                                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                                    },
                                ),
                            }),
                        }
                    }),
            );
            clips
        })
        .unwrap_or_default();

    let active_timeline_is_empty =
        workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|composition| {
                composition.video_clips.is_empty()
                    && composition.image_clips.is_empty()
                    && composition.text_clips.is_empty()
                    && composition.audio_clips.is_empty()
                    && composition.quiz_clips.is_empty()
                    && composition.image_sequencers.is_empty()
            });
    if clips.is_empty() && active_timeline_is_empty && !track_layout.is_empty() {
        let row_top = rect.top() + ruler_height;
        let row_rect = egui::Rect::from_min_max(
            egui::pos2(timeline_left + 8.0, row_top + 3.0),
            egui::pos2(timeline_right - 8.0, row_top + row_height - 3.0),
        );
        if row_rect.is_positive() {
            painter.rect_filled(row_rect, egui::CornerRadius::same(6), CANVAS());
            paint_dashed_outline(
                &painter,
                row_rect.shrink(0.5),
                egui::Stroke::new(1.0, TEXT_DISABLED()),
            );
            let icon_center = egui::pos2(row_rect.left() + 24.0, row_rect.center().y);
            let icon_rect = egui::Rect::from_center_size(icon_center, egui::vec2(16.0, 13.0));
            painter.rect_stroke(
                icon_rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.2, TEXT_MUTED()),
                egui::StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    icon_rect.left_top() + egui::vec2(3.0, 3.0),
                    icon_rect.left_bottom() - egui::vec2(-3.0, 3.0),
                ],
                egui::Stroke::new(1.0, ACCENT()),
            );
            painter.line_segment(
                [
                    icon_rect.left_bottom() - egui::vec2(-3.0, 3.0),
                    icon_rect.right_bottom() - egui::vec2(3.0, 4.0),
                ],
                egui::Stroke::new(1.0, ACCENT()),
            );
            painter.circle_filled(icon_rect.right_top() + egui::vec2(-4.0, 4.0), 1.2, ACCENT());
            painter.text(
                egui::pos2(icon_rect.right() + 10.0, row_rect.center().y),
                egui::Align2::LEFT_CENTER,
                "Fais glisser les ressources ici et commence à créer",
                ui_font(ctx, TEXT_SMALL + 1.0),
                TEXT_MUTED(),
            );
        }
    }

    let mut rendered_clip_rects: Vec<(String, egui::Rect)> = Vec::new();
    let mut any_clip_interacted = false;

    for clip in clips {
        let boundary_drag_id = sequencer_boundary_drag_id(&clip.id);
        let sequencer_instance = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                composition
                    .image_sequencers
                    .iter()
                    .find(|instance| instance.instance_id == clip.id)
                    .cloned()
            });
        let narrative_sequence = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                composition.sequences.iter().find_map(|sequence| {
                    sequence
                        .clip_ids
                        .iter()
                        .any(|member| member == &clip.id)
                        .then(|| (sequence.sequence_id.clone(), sequence.clip_ids.clone()))
                })
            });
        let clip_start = clip.start_us as f64 / 1_000_000.0;
        let clip_end = (clip.start_us.saturating_add(clip.duration_us)) as f64 / 1_000_000.0;
        if clip_end < start || clip_start > end {
            continue;
        }
        let left = timeline_left + ((clip_start.max(start) - start) * px_per_second) as f32;
        let right = (timeline_left + ((clip_end.min(end) - start) * px_per_second) as f32)
            .min(timeline_right);
        let top = rect.top() + ruler_height + row_height * clip.row as f32 + 3.0;
        let clip_rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
        );
        rendered_clip_rects.push((clip.id.clone(), clip_rect));
        #[cfg(test)]
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new(("sequence-drag-test-timeline-clip", clip.id.as_str())),
                clip_rect,
            )
        });
        let id = egui::Id::new(("studio-composition-clip", clip.id.as_str()));
        let is_voiceover_candidate = matches!(
            &clip.media,
            Some(TimelineClipMedia::Audio {
                is_candidate: true,
                ..
            })
        );
        let sequence_drag_blocked = narrative_sequence.is_some()
            && (workspace.composition.read_only()
                || track_layout.get(clip.row).is_some_and(|track| track.locked));
        let track_locked = track_layout.get(clip.row).is_some_and(|track| track.locked);
        let link_target_eligible = !workspace.composition.read_only()
            && !track_locked
            && link_source_id.as_deref().is_some_and(|source_id| {
                source_id != clip.id
                    && workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            composition.can_link_clips(source_id, &clip.id).is_ok()
                                && composition.clip_timing_on_track(source_id).is_some_and(
                                    |(_, _, source_track_id)| {
                                        !composition.track_is_locked(source_track_id)
                                    },
                                )
                        })
            });
        let response_sense = if link_source_id.is_some() {
            if link_target_eligible {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            }
        } else if ab_mode
            || sequence_drag_blocked
            || track_locked
            || workspace.composition.read_only()
        {
            egui::Sense::click()
        } else {
            egui::Sense::click_and_drag()
        };
        let response = ui.interact(clip_rect, id, response_sense);
        if !share_mode && !ab_mode {
            clip_context_menu::attach(
                project_title,
                ctx,
                &response,
                workspace,
                editor_ui,
                &clip,
                track_layout,
                start,
                timeline_left,
                px_per_second,
                is_voiceover_candidate,
                &mut any_clip_interacted,
            );
        }
        if response.clicked() || response.drag_started() || response.dragged() {
            any_clip_interacted = true;
        }
        let selected = workspace.composition.is_clip_selected(&clip.id);
        let track_visible = track_layout.get(clip.row).is_none_or(|track| track.visible);
        let share_target_index = if share_mode {
            share_selection::selection_clip_target_index(&share_targets, &clip.id)
        } else {
            None
        };
        let is_video_or_image =
            matches!(clip.kind, TimelineClipKind::Video | TimelineClipKind::Image);
        let effect_drop_candidate = dragged_effect.is_some()
            && is_video_or_image
            && !track_locked
            && ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|pos| clip_rect.contains(pos));
        let clip_border_color = if effect_drop_candidate || selected || share_target_index.is_some()
        {
            ACCENT()
        } else if track_visible {
            SEPARATOR()
        } else {
            TRACK_HIDDEN_CLIP_BORDER()
        };
        painter.rect_filled(clip_rect, egui::CornerRadius::same(RADIUS_CLIP), clip.fill);
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(
                if effect_drop_candidate {
                    3.0
                } else if selected {
                    2.5
                } else if share_target_index.is_some() {
                    2.0
                } else {
                    1.0
                },
                clip_border_color,
            ),
            egui::StrokeKind::Inside,
        );
        let head_height = 3.0;
        let head_rect = egui::Rect::from_min_max(
            clip_rect.left_top(),
            egui::pos2(clip_rect.right(), clip_rect.top() + head_height),
        );
        let head_fill = if is_voiceover_candidate {
            egui::Color32::from_rgb(229, 174, 87)
        } else {
            match clip.kind {
                TimelineClipKind::Video => CLIP_VIDEO_HEAD(),
                TimelineClipKind::Image => CLIP_IMAGE_HEAD(),
                TimelineClipKind::Text => CLIP_TEXT_HEAD(),
                TimelineClipKind::Audio => CLIP_AUDIO_HEAD(),
                TimelineClipKind::Quiz => ACCENT(),
                TimelineClipKind::Graphic | TimelineClipKind::Sequencer => CLIP_SEQUENCER_HEAD(),
            }
        };
        if timeline_drop_preview_clip_id.as_deref() == Some(clip.id.as_str()) {
            let preview_top =
                rect.top() + ruler_height + row_height * track_layout.len() as f32 + 3.0;
            let preview_rect = egui::Rect::from_min_max(
                egui::pos2(left, preview_top),
                egui::pos2(right.max(left + 6.0), preview_top + row_height - 6.0),
            );
            painter.rect_filled(
                preview_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                alpha(clip.fill, 150),
            );
            paint_dashed_outline(
                &painter,
                preview_rect.shrink(1.0),
                egui::Stroke::new(1.5, ACCENT()),
            );
            let preview_head_rect = egui::Rect::from_min_max(
                preview_rect.left_top(),
                egui::pos2(preview_rect.right(), preview_rect.top() + head_height),
            );
            painter.rect_filled(
                preview_head_rect,
                egui::CornerRadius {
                    nw: RADIUS_CLIP,
                    ne: RADIUS_CLIP,
                    sw: 0,
                    se: 0,
                },
                alpha(head_fill, 210),
            );
            painter
                .with_clip_rect(preview_rect.shrink2(egui::vec2(4.0, 1.0)))
                .text(
                    egui::pos2(preview_rect.left() + 4.0, preview_rect.top() + 5.0),
                    egui::Align2::LEFT_TOP,
                    format!("{} · {}", clip.kind_label, clip.label),
                    ui_font(ctx, TEXT_SMALL),
                    TEXT(),
                );
        }
        painter.rect_filled(
            head_rect,
            egui::CornerRadius {
                nw: RADIUS_CLIP,
                ne: RADIUS_CLIP,
                sw: 0,
                se: 0,
            },
            head_fill,
        );

        let texture = match &clip.media {
            Some(TimelineClipMedia::Video {
                asset_id,
                path,
                frame_index,
            }) => {
                let preview_id = format!("{asset_id}:{frame_index}");
                workspace
                    .composition
                    .request_video_preview(&preview_id, path, *frame_index, ctx);
                workspace
                    .composition
                    .video_preview_texture(&preview_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Image { asset_id, path }) => {
                workspace
                    .composition
                    .request_image_preview(asset_id, path, ctx);
                workspace
                    .composition
                    .video_preview_texture(asset_id)
                    .cloned()
            }
            Some(TimelineClipMedia::Audio {
                asset_id,
                waveform_path: Some(path),
                ..
            }) => {
                workspace
                    .composition
                    .request_waveform_preview(asset_id, path, ctx);
                workspace.composition.waveform_texture(asset_id).cloned()
            }
            _ => None,
        };
        let inner_rect = egui::Rect::from_min_max(
            egui::pos2(clip_rect.left() + 1.0, head_rect.bottom()),
            egui::pos2(clip_rect.right() - 1.0, clip_rect.bottom() - 1.0),
        );
        painter.rect_filled(inner_rect, egui::CornerRadius::ZERO, clip.fill);
        if let Some(texture) = texture {
            match clip.kind {
                TimelineClipKind::Video | TimelineClipKind::Image => {
                    let tile_width = 72.0;
                    let mut x = inner_rect.left();
                    while x < inner_rect.right() {
                        let tile = egui::Rect::from_min_max(
                            egui::pos2(x, inner_rect.top()),
                            egui::pos2(
                                (x + tile_width).min(inner_rect.right()),
                                inner_rect.bottom(),
                            ),
                        );
                        let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                        painter.image(texture.id(), tile, uv, TEXTURE_TINT());
                        x += tile_width;
                    }
                }
                TimelineClipKind::Audio => {
                    painter.image(
                        texture.id(),
                        inner_rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        if is_voiceover_candidate {
                            egui::Color32::from_rgb(255, 210, 132)
                        } else {
                            CLIP_AUDIO_HEAD()
                        },
                    );
                }
                TimelineClipKind::Text
                | TimelineClipKind::Graphic
                | TimelineClipKind::Quiz
                | TimelineClipKind::Sequencer => {}
            }
        }
        if clip.kind == TimelineClipKind::Sequencer {
            if let Some(instance) = sequencer_instance.as_ref() {
                let mut slot_offset_us = instance.start_us;
                for (idx, slot) in instance.slots.iter().enumerate() {
                    let slot_start = slot_offset_us as f64 / 1_000_000.0;
                    let slot_end = (slot_offset_us + slot.duration_us) as f64 / 1_000_000.0;
                    let s_left = (timeline_left + ((slot_start - start) * px_per_second) as f32)
                        .clamp(inner_rect.left(), inner_rect.right());
                    let s_right = (timeline_left + ((slot_end - start) * px_per_second) as f32)
                        .clamp(inner_rect.left(), inner_rect.right());
                    if s_right > s_left + 1.0 {
                        let slot_rect = egui::Rect::from_min_max(
                            egui::pos2(s_left, inner_rect.top()),
                            egui::pos2(s_right, inner_rect.bottom()),
                        );
                        let slot_texture = slot.asset_id.as_deref().and_then(|asset_id| {
                            let path = workspace
                                .composition
                                .active
                                .as_ref()?
                                .asset(asset_id)?
                                .path
                                .clone();
                            workspace
                                .composition
                                .request_image_preview(asset_id, &path, ctx);
                            workspace
                                .composition
                                .video_preview_texture(asset_id)
                                .cloned()
                        });
                        if let Some(texture) = slot_texture {
                            painter.image(
                                texture.id(),
                                slot_rect,
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                                TEXTURE_TINT(),
                            );
                        }
                        if idx % 2 == 1 {
                            painter.rect_filled(
                                slot_rect,
                                egui::CornerRadius::ZERO,
                                egui::Color32::from_black_alpha(35),
                            );
                        }
                        painter.line_segment(
                            [
                                egui::pos2(s_right, inner_rect.top()),
                                egui::pos2(s_right, inner_rect.bottom()),
                            ],
                            egui::Stroke::new(1.0, egui::Color32::from_white_alpha(35)),
                        );
                        if !instance.is_collapsed && idx + 1 < instance.slots.len() {
                            let handle_rect = egui::Rect::from_center_size(
                                egui::pos2(s_right, inner_rect.top() + 9.0),
                                egui::vec2(7.0, 16.0),
                            );
                            painter.rect_filled(
                                handle_rect,
                                egui::CornerRadius::same(3),
                                egui::Color32::from_rgb(245, 221, 255),
                            );
                            painter.line_segment(
                                [
                                    egui::pos2(s_right, handle_rect.top() + 3.0),
                                    egui::pos2(s_right, handle_rect.bottom() - 3.0),
                                ],
                                egui::Stroke::new(1.0, egui::Color32::from_rgb(92, 52, 122)),
                            );
                        }
                        if s_right - s_left > 18.0 {
                            painter.text(
                                egui::pos2(s_left + 3.0, inner_rect.bottom() - 11.0),
                                egui::Align2::LEFT_BOTTOM,
                                format!("{:02}", idx + 1),
                                ui_font(ctx, TEXT_SMALL),
                                egui::Color32::from_white_alpha(110),
                            );
                        }
                        if !instance.is_collapsed && s_right - s_left > 48.0 {
                            let label = (!slot.custom_label.trim().is_empty())
                                .then_some(slot.custom_label.as_str())
                                .or_else(|| {
                                    slot.asset_id.as_deref().and_then(|asset_id| {
                                        workspace
                                            .composition
                                            .active
                                            .as_ref()
                                            .and_then(|composition| composition.asset(asset_id))
                                            .map(|asset| asset.name.as_str())
                                    })
                                })
                                .map(str::to_owned)
                                .unwrap_or_else(|| format!("Image {:02}", idx + 1));
                            painter.with_clip_rect(slot_rect.shrink(3.0)).text(
                                egui::pos2(s_left + 5.0, inner_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                label,
                                ui_font(ctx, TEXT_SMALL),
                                egui::Color32::from_white_alpha(220),
                            );
                        }
                    }
                    slot_offset_us += slot.duration_us;
                }
                if let Some(boundary_drag) = ctx
                    .data(|data| data.get_temp::<SequencerBoundaryDrag>(boundary_drag_id))
                    .filter(|drag| drag.instance_id == instance.instance_id)
                {
                    if let Some(total_delta) = response.total_drag_delta() {
                        let boundary_us = boundary_drag.boundary_us.saturating_add(
                            (total_delta.x as f64 / px_per_second * 1_000_000.0).round() as i64,
                        );
                        let boundary_x = timeline_left
                            + ((boundary_us as f64 / 1_000_000.0 - start) * px_per_second) as f32;
                        painter.line_segment(
                            [
                                egui::pos2(boundary_x, inner_rect.top()),
                                egui::pos2(boundary_x, inner_rect.bottom()),
                            ],
                            egui::Stroke::new(2.0, egui::Color32::WHITE),
                        );
                    }
                }
            }
        }
        if composition_layers
            && selected
            && workspace.composition_silence.binding_clip_id() == Some(clip.id.as_str())
            && workspace
                .composition_silence
                .result_is_current(&workspace.composition, &workspace.project_id)
            && let Some(review) = workspace.composition_silence.review()
        {
            for (index, (pause_start_us, pause_end_us)) in review.ranges.iter().enumerate() {
                if !workspace.composition_silence.range_is_included(index) {
                    continue;
                }
                let pause_start = *pause_start_us as f64 / 1_000_000.0;
                let pause_end = *pause_end_us as f64 / 1_000_000.0;
                let pause_left = (timeline_left + ((pause_start - start) * px_per_second) as f32)
                    .clamp(inner_rect.left(), inner_rect.right());
                let pause_right = (timeline_left + ((pause_end - start) * px_per_second) as f32)
                    .clamp(inner_rect.left(), inner_rect.right());
                if pause_right <= pause_left {
                    continue;
                }
                let pause_rect = egui::Rect::from_min_max(
                    egui::pos2(pause_left, inner_rect.top()),
                    egui::pos2(pause_right, inner_rect.bottom()),
                );
                painter.rect_filled(
                    pause_rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_rgba_unmultiplied(242, 127, 76, 105),
                );
                painter.rect_stroke(
                    pause_rect,
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 151, 105)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if composition_layers && !share_mode {
            animation::paint_keyframe_markers(
                ui,
                ctx,
                workspace,
                &clip,
                clip_rect,
                timeline_left,
                start,
                px_per_second,
            );
        }
        if !track_visible {
            painter.rect_filled(
                clip_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                track_hidden_clip_tint(),
            );
        }
        if clip.disabled {
            painter.rect_filled(
                clip_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                egui::Color32::from_black_alpha(150),
            );
        }
        let label_band = egui::Rect::from_min_max(
            egui::pos2(clip_rect.left() + 1.0, clip_rect.top() + head_height),
            egui::pos2(
                clip_rect.right() - 1.0,
                (clip_rect.top() + head_height + 20.0).min(clip_rect.bottom()),
            ),
        );
        let clip_painter = painter.with_clip_rect(clip_rect);
        clip_painter.rect_filled(
            label_band,
            egui::CornerRadius::ZERO,
            egui::Color32::from_rgba_unmultiplied(7, 15, 18, 220),
        );
        let candidate_badge = (is_voiceover_candidate && clip_rect.width() >= 78.0).then(|| {
            egui::Rect::from_min_size(
                egui::pos2(clip_rect.right() - 70.0, clip_rect.top() + 5.0),
                egui::vec2(66.0, 14.0),
            )
        });
        let effect_badge = (!is_voiceover_candidate
            && clip.effect_count > 0
            && share_target_index.is_none()
            && clip_rect.width()
                >= if clip.variation_labels.is_empty() {
                    50.0
                } else {
                    100.0
                })
        .then(|| {
            let left = if clip.variation_labels.is_empty() {
                clip_rect.right() - 43.0
            } else {
                clip_rect.right() - 93.0
            };
            egui::Rect::from_min_size(
                egui::pos2(left, clip_rect.top() + 5.0),
                egui::vec2(40.0, 15.0),
            )
        });
        let variation_badge = (!is_voiceover_candidate
            && !clip.variation_labels.is_empty()
            && share_target_index.is_none()
            && clip_rect.width() >= 58.0)
            .then(|| {
                egui::Rect::from_min_size(
                    egui::pos2(clip_rect.right() - 50.0, clip_rect.top() + 5.0),
                    egui::vec2(46.0, 15.0),
                )
            });
        let is_ab_a = ab_mode && editor_ui.video_ab_assembly.clip_a_id.as_deref() == Some(&clip.id);
        let is_ab_b = ab_mode && editor_ui.video_ab_assembly.clip_b_id.as_deref() == Some(&clip.id);

        let label_clip =
            candidate_badge
                .or(effect_badge)
                .or(variation_badge)
                .map_or(label_band, |badge| {
                    egui::Rect::from_min_max(
                        label_band.min,
                        egui::pos2(badge.left() - 2.0, label_band.bottom()),
                    )
                });
        let label_x_offset = if is_ab_a || is_ab_b { 30.0 } else { 5.0 };
        clip_painter.with_clip_rect(label_clip).text(
            label_band.left_top() + egui::vec2(label_x_offset, 2.0),
            egui::Align2::LEFT_TOP,
            format!("{} · {}", clip.kind_label, clip.label),
            ui_font(ui.ctx(), TEXT_SMALL),
            if track_visible && !clip.disabled {
                TEXT()
            } else {
                TEXT_MUTED()
            },
        );
        if let Some(badge_rect) = candidate_badge {
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(2), STATUS_WARNING_BG());
            clip_painter.rect_stroke(
                badge_rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, WARNING()),
                egui::StrokeKind::Inside,
            );
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "À VALIDER",
                egui::FontId::proportional(8.5),
                WARNING(),
            );
        }
        if let Some(badge_rect) = effect_badge {
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(2), STATUS_ACCENT_BG());
            clip_painter.rect_stroke(
                badge_rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, ACCENT()),
                egui::StrokeKind::Inside,
            );
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("FX · {}", clip.effect_count),
                egui::FontId::proportional(8.0),
                ACCENT(),
            );
        }
        if let Some(badge_rect) = variation_badge {
            let _ = ui
                .interact(
                    badge_rect,
                    egui::Id::new(("studio-clip-variation-badge", clip.id.as_str())),
                    egui::Sense::hover(),
                )
                .on_hover_text(clip.variation_labels.join(" · "));
            clip_painter.rect_filled(
                badge_rect,
                egui::CornerRadius::same(2),
                STATUS_VARIATION_BG(),
            );
            clip_painter.rect_stroke(
                badge_rect,
                egui::CornerRadius::same(2),
                egui::Stroke::new(1.0, WORK_AREA_ACCENT()),
                egui::StrokeKind::Inside,
            );
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("VAR · {}", clip.variation_labels.len()),
                egui::FontId::proportional(8.0),
                STATUS_VARIATION(),
            );
        }
        if let Some(target_index) = share_target_index {
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(
                    (clip_rect.right() - 20.0).max(clip_rect.left() + 1.0),
                    clip_rect.top() + 5.0,
                ),
                egui::vec2(18.0_f32.min((clip_rect.width() - 2.0).max(0.0)), 15.0),
            );
            let clip_painter = painter.with_clip_rect(clip_rect);
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(2), ACCENT());
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                timeline_share_target_label(target_index),
                egui::FontId::proportional(10.0),
                ON_ACCENT(),
            );
        }
        painter.rect_stroke(
            clip_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(
                if selected {
                    2.5
                } else if share_target_index.is_some() {
                    2.0
                } else {
                    1.0
                },
                clip_border_color,
            ),
            egui::StrokeKind::Inside,
        );
        if is_ab_a {
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(clip_rect.left() + 4.0, clip_rect.top() + 4.0),
                egui::vec2(22.0, 16.0),
            );
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(3), ACCENT());
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "A",
                egui::FontId::proportional(11.0),
                ON_ACCENT(),
            );
            painter.rect_stroke(
                clip_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                egui::Stroke::new(2.5, ACCENT()),
                egui::StrokeKind::Inside,
            );
        } else if is_ab_b {
            let badge_rect = egui::Rect::from_min_size(
                egui::pos2(clip_rect.left() + 4.0, clip_rect.top() + 4.0),
                egui::vec2(22.0, 16.0),
            );
            clip_painter.rect_filled(badge_rect, egui::CornerRadius::same(3), AB_B_ACCENT());
            clip_painter.text(
                badge_rect.center(),
                egui::Align2::CENTER_CENTER,
                "B",
                egui::FontId::proportional(11.0),
                ON_ACCENT(),
            );
            painter.rect_stroke(
                clip_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                egui::Stroke::new(2.5, AB_B_ACCENT()),
                egui::StrokeKind::Inside,
            );
        } else if ab_mode {
            let is_video = clip.kind_label == "Vidéo";
            if !is_video {
                clip_painter.rect_filled(
                    clip_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Color32::from_black_alpha(110),
                );
            }
        }
        if is_voiceover_candidate {
            paint_dashed_outline(
                &painter,
                clip_rect.shrink(1.0),
                egui::Stroke::new(1.5, egui::Color32::from_rgb(229, 174, 87)),
            );
        }
        if share_mode {
            if response.clicked() {
                share_selection::clear_share_selection_notice(&mut workspace.composition);
                workspace
                    .composition
                    .timeline_share_selection_mut()
                    .toggle_clip(&clip.id);
            }
            if dragged_asset_id.is_none()
                && let Some((fps_num, fps_den, duration_us)) = share_grid
            {
                share_selection::handle_range_drag(
                    &response,
                    &mut workspace.composition,
                    fps_num,
                    fps_den,
                    duration_us,
                    timeline_left,
                    timeline_right,
                    start,
                    px_per_second,
                );
            }
            if response.dragged() || response.drag_stopped() {
                ctx.request_repaint();
            }
        } else if response.clicked() && ab_mode {
            if let Some(track) = track_layout.get(clip.row) {
                workspace.composition.select_track(&track.track_id);
            }
            super::editing_studio_ab_ui::select_timeline_clip(
                &mut editor_ui.video_ab_assembly,
                workspace,
                &clip.id,
            );
        } else if response.clicked() {
            let ctrl_held = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
            let shift_held = ui.input(|i| i.modifiers.shift);
            if let Some(track) = track_layout.get(clip.row) {
                workspace.composition.select_track(&track.track_id);
            }
            if ctrl_held || shift_held {
                workspace.composition.toggle_clip_selection(&clip.id);
            } else {
                workspace.composition.select_timeline_clip(&clip.id);
            }
            if let Some(position) = response.interact_pointer_pos() {
                super::editing_studio_rush_ui::seek(
                    workspace,
                    start + (position.x - timeline_left) as f64 / px_per_second,
                );
            }
        }
        let mut hover_text = if share_mode {
            format!(
                "{} · {} · {:.3}–{:.3} s\nCliquer pour ajouter ou retirer le clip entier · glisser pour créer un passage",
                clip.kind_label, clip.label, clip_start, clip_end
            )
        } else {
            format!(
                "{} · {} · {:.3}–{:.3} s\nGlisser le centre verticalement ou horizontalement : déplacer · les bords : rogner",
                clip.kind_label, clip.label, clip_start, clip_end
            )
        };
        if clip.disabled {
            hover_text.push_str("\nClip désactivé (V pour réactiver)");
        }
        if narrative_sequence.is_some() {
            hover_text.push_str(
                "\nMembre de la séquence : glisser le centre horizontalement le réordonne; glisser verticalement le place sur une autre piste. Les bords rognent.",
            );
        }
        if let Some(group) = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.linked_clip_group(&clip.id))
        {
            hover_text.push_str(&format!(
                "\nClip lié · {} membres dans le groupe",
                group.len()
            ));
        }
        if let Some(TimelineClipMedia::Video {
            asset_id,
            frame_index,
            ..
        }) = &clip.media
        {
            let preview_id = format!("{asset_id}:{frame_index}");
            if let Some(error) = workspace.composition.video_preview_error(&preview_id) {
                hover_text.push_str("\nVignette indisponible : ");
                hover_text.push_str(error);
            }
        }
        if narrative_sequence.is_some() && sequence_drag_blocked {
            hover_text.push_str(if workspace.composition.read_only() {
                "\nDéplacement indisponible en lecture seule."
            } else {
                "\nDéverrouille la piste source pour déplacer ce clip."
            });
        }
        response.clone().on_hover_text(hover_text);
        let clip_hover_context = if share_mode {
            TimelineCursorContext::RangeShare
        } else if ab_mode {
            TimelineCursorContext::AbAssembly {
                is_eligible: !clip.disabled
                    && matches!(&clip.media, Some(TimelineClipMedia::Video { .. })),
            }
        } else if link_source_id.is_some() {
            TimelineCursorContext::LinkPending {
                is_eligible_target: link_target_eligible,
            }
        } else {
            TimelineCursorContext::Normal
        };
        let (mut cursor, mut hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect,
            pointer_pos: response.hover_pos(),
            handle_max_width: 8.0,
            can_trim_start: clip_start >= start,
            can_trim_end: clip_end <= end,
            is_locked: track_locked || sequence_drag_blocked,
            is_read_only: workspace.composition.read_only(),
            context: clip_hover_context,
        });
        let mut invalid_drag_target =
            sequence_drag_blocked || track_locked || workspace.composition.timeline_drag_rejected();
        if response.dragged() && !share_mode && !ab_mode {
            let target_track_locked = response
                .interact_pointer_pos()
                .and_then(|position| {
                    let row = ((position.y - rect.top() - ruler_height) / row_height).floor();
                    (row >= 0.0)
                        .then(|| track_layout.get(row as usize))
                        .flatten()
                })
                .is_some_and(|track| {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| composition.track_is_locked(&track.track_id))
                });
            invalid_drag_target |= target_track_locked || workspace.composition.read_only();
            if invalid_drag_target {
                cursor = egui::CursorIcon::NotAllowed;
            } else if let Some(mode) = ctx.data(|data| {
                data.get_temp::<TimelineDragMode>(egui::Id::new((
                    "studio-sequence-drag-mode",
                    clip.id.as_str(),
                )))
            }) {
                let (drag_cursor, drag_zone) = match mode {
                    TimelineDragMode::Move => (egui::CursorIcon::Grabbing, TimelineHoverZone::Body),
                    TimelineDragMode::TrimStart => {
                        (egui::CursorIcon::ResizeEast, TimelineHoverZone::TrimStart)
                    }
                    TimelineDragMode::TrimEnd => {
                        (egui::CursorIcon::ResizeWest, TimelineHoverZone::TrimEnd)
                    }
                };
                cursor = drag_cursor;
                hover_zone = drag_zone;
            }
        }
        response.clone().on_hover_cursor(cursor);
        if response.dragged() && !share_mode && !ab_mode {
            ctx.set_cursor_icon(cursor);
        }
        if response.hovered() || response.dragged() {
            paint_clip_trim_feedback(&painter, clip_rect, hover_zone, ACCENT());
        }
        if response.dragged()
            && !share_mode
            && !ab_mode
            && let Some(pointer_pos) = response.interact_pointer_pos()
            && let Some(delta) = response.total_drag_delta()
        {
            paint_drag_delta_badge(
                &ui.painter(),
                pointer_pos,
                delta.x as f64 / px_per_second.max(0.1) as f64,
                invalid_drag_target,
            );
        }
        if let (Some(instance), Some(position)) =
            (sequencer_instance.as_ref(), response.interact_pointer_pos())
            && !instance.is_collapsed
            && sequencer_boundary_at_pointer(
                instance,
                position.x,
                timeline_left,
                start,
                px_per_second,
            )
            .is_some()
        {
            response
                .clone()
                .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
            response.clone().on_hover_text(
                "Glisse cette poignée pour répartir autrement la durée entre ces deux images. La durée totale du séquenceur reste inchangée.",
            );
        }
        let sequence_drag_mode_id = egui::Id::new(("studio-sequence-drag-mode", clip.id.as_str()));
        if !share_mode && response.drag_started() {
            let press_origin = ctx
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            let mode =
                timeline_clip_drag_mode(press_origin, clip_rect, clip_start, clip_end, start, end);
            ctx.data_mut(|data| data.insert_temp(sequence_drag_mode_id, mode));
            let boundary_drag_id = sequencer_boundary_drag_id(&clip.id);
            let boundary_drag = press_origin.and_then(|position| {
                sequencer_instance
                    .as_ref()
                    .filter(|instance| !instance.is_collapsed)
                    .filter(|_| !track_locked && !workspace.composition.read_only())
                    .and_then(|instance| {
                        sequencer_boundary_at_pointer(
                            instance,
                            position.x,
                            timeline_left,
                            start,
                            px_per_second,
                        )
                    })
            });
            if let Some(boundary_drag) = boundary_drag.as_ref() {
                workspace.composition.select_timeline_clip(&clip.id);
                if let Some(track) = track_layout.get(clip.row) {
                    workspace.composition.select_track(&track.track_id);
                }
                ctx.data_mut(|data| data.insert_temp(boundary_drag_id, boundary_drag.clone()));
            } else {
                ctx.data_mut(|data| data.remove_temp::<SequencerBoundaryDrag>(boundary_drag_id));
            }
            if narrative_sequence.is_some() {
                ctx.data_mut(|data| {
                    data.insert_temp(egui::Id::new(SEQUENCE_CLIP_DRAG_CANCELLED_ID), false)
                });
                let trim_drag = if matches!(
                    mode,
                    TimelineDragMode::TrimStart | TimelineDragMode::TrimEnd
                ) && !sequence_drag_blocked
                    && let (Some((sequence_id, _)), Some(press_origin)) =
                        (&narrative_sequence, press_origin)
                {
                    Some(SequenceTimelineTrimDrag {
                        sequence_id: sequence_id.clone(),
                        clip_id: clip.id.clone(),
                        mode,
                        press_origin_x: press_origin.x,
                    })
                } else {
                    None
                };
                ctx.data_mut(|data| {
                    data.insert_temp(egui::Id::new(SEQUENCE_TIMELINE_TRIM_DRAG_ID), trim_drag)
                });
                if matches!(mode, TimelineDragMode::Move)
                    && !sequence_drag_blocked
                    && !ab_mode
                    && !workspace.composition.read_only()
                    && let Some((sequence_id, _)) = &narrative_sequence
                {
                    let timeline_grab_offset_us = press_origin.map(|position| {
                        timeline_pointer_time_us(position.x, timeline_left, start, px_per_second)
                            .saturating_sub(clip.start_us)
                    });
                    begin_sequence_clip_drag(
                        ctx,
                        &response,
                        SequenceClipDragPayload {
                            sequence_id: sequence_id.clone(),
                            clip_id: clip.id.clone(),
                            timeline_grab_offset_us,
                        },
                    );
                }
            }
            if narrative_sequence.is_none() && boundary_drag.is_none() {
                workspace.composition.begin_timeline_drag(&clip.id, mode);
            }
        }
        let boundary_drag_id = sequencer_boundary_drag_id(&clip.id);
        let boundary_drag_active =
            ctx.data(|data| data.get_temp::<SequencerBoundaryDrag>(boundary_drag_id));
        if !share_mode
            && (response.dragged() || response.drag_stopped())
            && narrative_sequence.is_none()
            && boundary_drag_active.is_none()
            && let Some(total_drag_delta) = response.total_drag_delta()
        {
            let delta_us = (total_drag_delta.x as f64 / px_per_second * 1_000_000.0).round() as i64;
            let target_track_id = response.interact_pointer_pos().and_then(|position| {
                let row = ((position.y - rect.top() - ruler_height) / row_height).floor();
                if row < 0.0 {
                    None
                } else {
                    track_layout
                        .get(row as usize)
                        .map(|track| track.track_id.as_str())
                }
            });
            let snap_tolerance_us = (8_000_000.0 / px_per_second.max(0.1)).round() as i64;
            let snap_enabled = workspace.composition.snap_enabled();
            let drag_playhead_us = workspace.composition.playhead_us;
            workspace.composition.update_timeline_drag_with_snap(
                delta_us,
                target_track_id,
                snap_enabled,
                snap_tolerance_us,
                drag_playhead_us,
            );
            ctx.request_repaint();
        }
        if !share_mode && response.drag_stopped() {
            if let Some(boundary_drag) = boundary_drag_active {
                let boundary_delta_us = response
                    .total_drag_delta()
                    .map(|delta| (delta.x as f64 / px_per_second * 1_000_000.0).round() as i64)
                    .unwrap_or_default();
                let requested_boundary_us =
                    boundary_drag.boundary_us.saturating_add(boundary_delta_us);
                let boundary_us = workspace.composition.active.as_ref().map_or(
                    requested_boundary_us,
                    |composition| {
                        frame_to_us(composition, us_to_frame(composition, requested_boundary_us))
                    },
                );
                workspace
                    .composition
                    .apply_edit(TimelineEdit::MoveImageSequencerBoundary {
                        instance_id: boundary_drag.instance_id,
                        left_slot_id: boundary_drag.left_slot_id,
                        right_slot_id: boundary_drag.right_slot_id,
                        boundary_us,
                    });
                ctx.data_mut(|data| data.remove_temp::<SequencerBoundaryDrag>(boundary_drag_id));
            } else if narrative_sequence.is_none() {
                let dropped_on_new_track = create_track_drop_active
                    && workspace.composition.timeline_drag_can_create_track()
                    && drop_row == Some(track_layout.len());
                if dropped_on_new_track {
                    let delta_us = response
                        .total_drag_delta()
                        .map(|total_drag_delta| {
                            (total_drag_delta.x as f64 / px_per_second * 1_000_000.0).round() as i64
                        })
                        .or_else(|| workspace.composition.timeline_drag_requested_delta_us());
                    if let Some(delta_us) = delta_us {
                        let snap_tolerance_us =
                            (8_000_000.0 / px_per_second.max(0.1)).round() as i64;
                        let snap_enabled = workspace.composition.snap_enabled();
                        let drag_playhead_us = workspace.composition.playhead_us;
                        workspace.composition.finish_timeline_drag_on_new_track(
                            delta_us,
                            snap_enabled,
                            snap_tolerance_us,
                            drag_playhead_us,
                        );
                    } else {
                        workspace.composition.finish_timeline_drag();
                    }
                } else {
                    workspace.composition.finish_timeline_drag();
                }
            }
        }
    }

    let mut fold_row_right: Vec<(f32, f32)> = Vec::new();
    let motion_drag_in_flight = dragged_motion_template.is_some()
        || dragged_quiz_template.is_some()
        || dragged_asset_id.is_some()
        || dragged_sequence_clip.is_some()
        || workspace.composition.timeline_drag_active();
    for (row_top, instance) in template_fold_chips {
        let template_name = crate::editing_studio::find_any_manifest(&instance.template_id)
            .map(|manifest| manifest.name)
            .unwrap_or_else(|_| instance.template_id.clone());
        let chip_label = if instance.is_collapsed {
            format!("▸ {}p", instance.track_ids.len())
        } else {
            "▾ Plier".to_owned()
        };
        let chip_font = ui_font(ui.ctx(), TEXT_SMALL);
        let galley = painter.layout_no_wrap(chip_label, chip_font, ACCENT());
        let min_left = rect.left() + 104.0;
        let max_right = fold_row_right
            .iter()
            .find(|(y, _)| (*y - row_top).abs() < 0.5)
            .map_or(timeline_left - 4.0, |(_, right)| *right);
        if max_right <= min_left + 14.0 {
            continue;
        }
        let chip_w = (galley.size().x + 10.0).min((max_right - min_left).max(16.0));
        let chip_h = 18.0_f32.min((row_height - 4.0).max(14.0));
        let chip_y = row_top + (row_height - chip_h) * 0.5;
        let chip_rect = egui::Rect::from_min_max(
            egui::pos2(max_right - chip_w, chip_y),
            egui::pos2(max_right, chip_y + chip_h),
        );
        if let Some(entry) = fold_row_right
            .iter_mut()
            .find(|(y, _)| (*y - row_top).abs() < 0.5)
        {
            entry.1 = chip_rect.left() - 4.0;
        } else {
            fold_row_right.push((row_top, chip_rect.left() - 4.0));
        }
        let chip_response = ui.interact(
            chip_rect,
            egui::Id::new(("studio-template-fold-chip", instance.instance_id.as_str())),
            if !motion_drag_in_flight && !share_mode {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let chip_bg = if chip_response.hovered() {
            alpha(ACCENT(), 64)
        } else if instance.is_collapsed {
            alpha(ACCENT(), 40)
        } else {
            alpha(ACCENT(), 24)
        };
        painter.rect_filled(chip_rect, egui::CornerRadius::same(3), CANVAS());
        painter.rect_filled(chip_rect, egui::CornerRadius::same(3), chip_bg);
        painter.rect_stroke(
            chip_rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.0, ACCENT()),
            egui::StrokeKind::Inside,
        );
        let text_pos = egui::pos2(
            chip_rect.left() + 5.0,
            chip_rect.center().y - galley.size().y * 0.5,
        );
        painter
            .with_clip_rect(chip_rect.shrink2(egui::vec2(2.0, 0.0)))
            .galley(text_pos, galley, ACCENT());
        if !motion_drag_in_flight && !share_mode {
            if chip_response.clicked() {
                workspace
                    .composition
                    .set_template_instance_collapsed(&instance.instance_id, !instance.is_collapsed);
            }
            chip_response
                .clone()
                .on_hover_text(if instance.is_collapsed {
                    format!(
                        "{template_name} · Déplier les {} pistes du gabarit",
                        instance.track_ids.len()
                    )
                } else {
                    format!("{template_name} · Replier les pistes du gabarit")
                });
            chip_response.context_menu(|menu| {
                if menu
                    .button(if instance.is_collapsed {
                        "Déplier les pistes"
                    } else {
                        "Replier les pistes"
                    })
                    .clicked()
                {
                    workspace.composition.set_template_instance_collapsed(
                        &instance.instance_id,
                        !instance.is_collapsed,
                    );
                    menu.close();
                }
                if menu.button("Sélectionner le gabarit").clicked() {
                    workspace
                        .composition
                        .select_timeline_clip(&instance.master_clip_id);
                    menu.close();
                }
                if menu.button("Détacher (garder les clips natifs)").clicked() {
                    if workspace
                        .composition
                        .detach_template_instance(&instance.instance_id)
                    {
                        ui.data_mut(|data| {
                            data.insert_temp(
                                egui::Id::new("studio-inspector-domain-tab"),
                                0usize,
                            );
                        });
                        editor_ui.template_inspector_show_native_layer = false;
                    }
                    menu.close();
                }
                menu.separator();
                if menu.button("Supprimer le gabarit").clicked() {
                    workspace
                        .composition
                        .remove_template_instance(&instance.instance_id);
                    menu.close();
                }
            });
        }
    }

    if share_mode {
        share_selection::paint_range_targets(
            &painter,
            rect,
            timeline_left,
            timeline_right,
            start,
            end,
            px_per_second,
            ruler_height,
            row_height,
            track_layout,
            &share_targets,
            share_preview,
        );
    }

    let timeline_trim_drag = ctx
        .data(|data| {
            data.get_temp::<Option<SequenceTimelineTrimDrag>>(egui::Id::new(
                SEQUENCE_TIMELINE_TRIM_DRAG_ID,
            ))
        })
        .flatten();
    if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new(SEQUENCE_TIMELINE_TRIM_DRAG_ID),
                None::<SequenceTimelineTrimDrag>,
            )
        });
        if let Some(trim_drag) = timeline_trim_drag
            && !sequence_clip_drag_cancelled
            && !share_mode
            && !ab_mode
            && let Some(position) = ctx
                .input(|input| input.pointer.interact_pos())
                .filter(|position| ui.clip_rect().contains(*position) && rect.contains(*position))
        {
            let payload = SequenceClipDragPayload {
                sequence_id: trim_drag.sequence_id.clone(),
                clip_id: trim_drag.clip_id.clone(),
                timeline_grab_offset_us: None,
            };
            let source_is_current = workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| sequence_drag_source_is_current(composition, &payload));
            if !source_is_current {
                workspace.composition.error =
                    Some("La séquence ou le clip source n’existe plus; rognage annulé.".into());
            } else {
                let delta_us = ((position.x - trim_drag.press_origin_x) as f64
                    / px_per_second.max(0.1)
                    * 1_000_000.0)
                    .round() as i64;
                if delta_us != 0 {
                    workspace.composition.trim_sequence_clip_by_delta(
                        &trim_drag.clip_id,
                        trim_drag.mode,
                        delta_us,
                    );
                }
            }
            ctx.request_repaint();
        }
    }

    if !share_mode
        && !ab_mode
        && !sequence_clip_drag_cancelled
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(drag) = dragged_sequence_clip.clone()
        && let Some(position) = ctx
            .input(|input| input.pointer.interact_pos())
            .filter(|position| ui.clip_rect().contains(*position))
        && position.x >= rect.left()
        && position.x <= timeline_right
        && position.y >= rect.top() + ruler_height
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let target_track_id = track_layout.get(row).map(|track| track.track_id.as_str());
        let is_new_track_drop = create_track_drop_active && row == track_layout.len();
        if target_track_id.is_some() || is_new_track_drop {
            let source_is_current = workspace
                .composition
                .active
                .as_ref()
                .is_some_and(|composition| sequence_drag_source_is_current(composition, &drag));
            if !source_is_current {
                workspace.composition.error =
                    Some("La séquence ou le clip source n’existe plus; dépôt annulé.".into());
                ctx.request_repaint();
            }
            let current_timing = workspace
                .composition
                .active
                .as_ref()
                .and_then(|composition| composition.clip_timing_on_track(&drag.clip_id));
            if source_is_current && let Some((clip_start_us, duration_us, _)) = current_timing {
                let requested_center_us = (position.x >= timeline_left).then(|| {
                    timeline_pointer_time_us(position.x, timeline_left, start, px_per_second)
                });
                let requested_start_us = if position.x >= timeline_left {
                    let pointer_time_us = requested_center_us.expect("pointeur dans la timeline");
                    drag.timeline_grab_offset_us.map_or_else(
                        || pointer_time_us.saturating_sub(duration_us / 2),
                        |grab_offset_us| pointer_time_us.saturating_sub(grab_offset_us),
                    )
                } else {
                    clip_start_us
                };
                commit_sequence_timeline_drop(
                    ctx,
                    workspace,
                    &drag,
                    target_track_id,
                    requested_start_us,
                    requested_center_us,
                    px_per_second,
                    position.x >= timeline_left,
                );
            }
        }
    }

    if !share_mode
        && !ab_mode
        && !workspace.composition.read_only()
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(preset) = dragged_text_preset
        && let Some(position) = ctx
            .input(|input| input.pointer.interact_pos())
            .filter(|position| {
                ui.clip_rect().contains(*position)
                    && rect.contains(*position)
                    && position.x >= timeline_left
                    && position.x <= timeline_right
                    && position.y >= rect.top() + ruler_height
            })
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height)
            .floor()
            .max(0.0) as usize;
        let seconds = start + (position.x - timeline_left) as f64 / px_per_second.max(0.1);
        let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
        let dropped = if let Some(track) = track_layout.get(row).filter(|track| !track.locked) {
            workspace
                .composition
                .drop_text_preset_on_track(&track.track_id, requested_start_us, preset)
                .is_some()
        } else if create_track_drop_active && row == track_layout.len() {
            workspace
                .composition
                .drop_text_preset_on_new_track(requested_start_us, preset)
                .is_some()
        } else {
            false
        };
        if dropped
            && let Some(new_duration_us) = workspace
                .composition
                .active
                .as_ref()
                .map(Composition::duration_us)
            && new_duration_us as f64 / 1_000_000.0 > duration_seconds
        {
            let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
            let desired_zoom = new_duration_seconds / span.max(0.1);
            let zoom_factor = desired_zoom
                / workspace
                    .timeline_zoom
                    .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM) as f64;
            let ratio = ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
            super::editing_studio_rush_ui::zoom(
                workspace,
                zoom_factor as f32,
                new_duration_seconds,
                seconds,
                ratio,
            );
        }
    }

    if !share_mode
        && !ab_mode
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(payload) = egui::DragAndDrop::payload::<
            super::editing_studio_quiz_ui::QuizTemplateDragPayload,
        >(ctx)
        .as_deref()
        .cloned()
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| {
            ui.clip_rect().contains(*position)
                && position.x >= timeline_left
                && position.x <= timeline_right
                && position.y >= rect.top() + ruler_height
                && position.y < rect.bottom()
        }) {
            let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
            let target_track_id = track_layout
                .get(row)
                .filter(|track| !track.locked)
                .map(|track| track.track_id.clone());
            let new_track_row = create_track_drop_active && row == track_layout.len();
            if target_track_id.is_some() || new_track_row {
                let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
                let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
                let dropped = workspace.composition.drop_quiz_template_on_track(
                    &payload.template_id,
                    target_track_id.as_deref(),
                    requested_start_us,
                    payload.duration_seconds,
                );
                if dropped
                    && let Some(new_duration_us) = workspace
                        .composition
                        .active
                        .as_ref()
                        .map(Composition::duration_us)
                    && new_duration_us as f64 / 1_000_000.0 > duration_seconds
                {
                    let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
                    let desired_zoom = new_duration_seconds / span.max(0.1);
                    let zoom_factor = desired_zoom
                        / workspace
                            .timeline_zoom
                            .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM)
                            as f64;
                    let ratio =
                        ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
                    super::editing_studio_rush_ui::zoom(
                        workspace,
                        zoom_factor as f32,
                        new_duration_seconds,
                        seconds,
                        ratio,
                    );
                }
            }
        }
    }

    if !share_mode
        && !ab_mode
        && !workspace.composition.read_only()
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(payload) = egui::DragAndDrop::payload::<
            super::editing_studio_template_ui::MotionTemplateDragPayload,
        >(ctx)
        .as_deref()
        .cloned()
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| {
            ui.clip_rect().contains(*position)
                && position.x >= timeline_left
                && position.x <= timeline_right
                && position.y >= rect.top() + ruler_height
                && position.y < rect.bottom()
        }) {
            let row = ((position.y - rect.top() - ruler_height) / row_height)
                .floor()
                .max(0.0) as usize;
            let brick_target_track_id = track_layout
                .get(row)
                .filter(|track| {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            composition.track_accepts_motion_brick(&track.track_id)
                        })
                })
                .map(|track| track.track_id.clone());
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            let dropped = match &payload.component_track {
                Some(component_track) => workspace.composition.extract_motion_template_component(
                    &payload.template_id,
                    component_track,
                    brick_target_track_id.as_deref(),
                    requested_start_us,
                    &serde_json::Map::new(),
                ),
                None => workspace.composition.drop_motion_template_on_timeline(
                    &payload.template_id,
                    None,
                    requested_start_us,
                    &serde_json::Map::new(),
                ),
            };
            if dropped && payload.transparent_background {
                super::editing_studio_template_ui::hide_backdrop_of_posed_scene(
                    workspace,
                    &payload.template_id,
                );
            }
            if dropped
                && let Some(new_duration_us) = workspace
                    .composition
                    .active
                    .as_ref()
                    .map(Composition::duration_us)
                && new_duration_us as f64 / 1_000_000.0 > duration_seconds
            {
                let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
                let desired_zoom = new_duration_seconds / span.max(0.1);
                let zoom_factor = desired_zoom
                    / workspace
                        .timeline_zoom
                        .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM)
                        as f64;
                let ratio = ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    zoom_factor as f32,
                    new_duration_seconds,
                    seconds,
                    ratio,
                );
            }
        }
    }

    if !share_mode
        && !ab_mode
        && !workspace.composition.read_only()
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(payload) = egui::DragAndDrop::payload::<EffectDragPayload>(ctx)
            .as_deref()
            .copied()
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| ui.clip_rect().contains(*position))
        {
            let hit_clip = rendered_clip_rects
                .iter()
                .find(|(clip_id, clip_rect)| {
                    clip_rect.contains(position)
                        && workspace.composition.active.as_ref().is_some_and(|comp| {
                            comp.video_clips.iter().any(|c| {
                                &c.clip_id == clip_id && !comp.track_is_locked(&c.track_id)
                            }) || comp.image_clips.iter().any(|c| {
                                &c.clip_id == clip_id && !comp.track_is_locked(&c.track_id)
                            })
                        })
                })
                .map(|(id, _)| id.clone());

            let target_clip_id = hit_clip.or_else(|| {
                if position.x >= timeline_left
                    && position.x <= timeline_right
                    && position.y >= rect.top() + ruler_height
                    && position.y < rect.bottom()
                {
                    let row =
                        ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
                    let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
                    let target_time_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
                    if let Some(track) = track_layout.get(row).filter(|t| !t.locked) {
                        workspace.composition.active.as_ref().and_then(|comp| {
                            comp.video_clips
                                .iter()
                                .find(|c| {
                                    c.track_id == track.track_id
                                        && c.start_us <= target_time_us
                                        && target_time_us <= c.start_us + c.duration_us
                                })
                                .map(|c| c.clip_id.clone())
                                .or_else(|| {
                                    comp.image_clips
                                        .iter()
                                        .find(|c| {
                                            c.track_id == track.track_id
                                                && c.start_us <= target_time_us
                                                && target_time_us <= c.start_us + c.duration_us
                                        })
                                        .map(|c| c.clip_id.clone())
                                })
                        })
                    } else {
                        None
                    }
                } else {
                    None
                }
            });

            if let Some(clip_id) = target_clip_id {
                let already_has = workspace.composition.active.as_ref().is_some_and(|comp| {
                    comp.clip_effects
                        .get(&clip_id)
                        .is_some_and(|effects| effects.iter().any(|e| e.kind == payload.kind))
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
    }

    if !share_mode
        && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(asset_id) =
            egui::DragAndDrop::payload::<String>(ctx).map(|payload| payload.clone())
    {
        let drop_position = ctx.input(|input| input.pointer.interact_pos());
        if let Some(position) = drop_position.filter(|position| ui.clip_rect().contains(*position))
            && position.x >= timeline_left
            && position.y >= rect.top()
        {
            let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            let dropped = if let Some(track) = track_layout.get(row) {
                let slot_target = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        image_sequencer_drop_target(
                            composition,
                            &track.track_id,
                            requested_start_us,
                        )
                    });
                if let Some(target) = slot_target {
                    workspace.composition.assign_image_sequencer_slot_asset(
                        &target.instance_id,
                        &target.slot_id,
                        asset_id.as_str(),
                    )
                } else {
                    workspace.composition.drop_asset_on_track(
                        asset_id.as_str(),
                        &track.track_id,
                        requested_start_us,
                    )
                }
            } else if create_track_drop_active && row == track_layout.len() && dragged_media_asset {
                workspace
                    .composition
                    .drop_asset_on_new_track(asset_id.as_str(), requested_start_us)
            } else {
                false
            };
            if dropped
                && let Some(new_duration_us) = workspace
                    .composition
                    .active
                    .as_ref()
                    .map(Composition::duration_us)
                && new_duration_us as f64 / 1_000_000.0 > duration_seconds
            {
                let new_duration_seconds = new_duration_us as f64 / 1_000_000.0;
                let desired_zoom = new_duration_seconds / span.max(0.1);
                let zoom_factor = desired_zoom
                    / workspace
                        .timeline_zoom
                        .max(super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM)
                        as f64;
                let ratio = ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0) as f64;
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    zoom_factor as f32,
                    new_duration_seconds,
                    seconds,
                    ratio,
                );
            }
        }
    }

    if !share_mode
        && let Some(asset_id) = egui::DragAndDrop::payload::<String>(ctx)
        && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
        && ui.clip_rect().contains(position)
        && position.x >= timeline_left
        && position.y >= rect.top()
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let asset = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| composition.asset(asset_id.as_str()).cloned());
        let target_track_id = track_layout.get(row).map(|track| track.track_id.as_str());
        let is_new_track_row =
            create_track_drop_active && dragged_media_asset && row == track_layout.len();
        if let Some(asset) = asset
            && (target_track_id.is_some() || is_new_track_row)
        {
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            let requested_start_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
            let sequencer_target = target_track_id.and_then(|track_id| {
                workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        image_sequencer_drop_target(composition, track_id, requested_start_us)
                    })
            });
            if let Some(target) = sequencer_target {
                let left = timeline_left
                    + ((target.start_us as f64 / 1_000_000.0 - start) * px_per_second) as f32;
                let right = timeline_left
                    + ((target.end_us as f64 / 1_000_000.0 - start) * px_per_second) as f32;
                let slot_rect = egui::Rect::from_min_max(
                    egui::pos2(
                        left.max(timeline_left),
                        rect.top() + ruler_height + row_height * row as f32 + 3.0,
                    ),
                    egui::pos2(
                        right.min(timeline_right),
                        rect.top() + ruler_height + row_height * (row + 1) as f32 - 3.0,
                    ),
                );
                painter.rect_filled(
                    slot_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Color32::from_rgba_unmultiplied(196, 130, 255, 100),
                );
                painter.rect_stroke(
                    slot_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(245, 221, 255)),
                    egui::StrokeKind::Inside,
                );
                painter.with_clip_rect(slot_rect).text(
                    slot_rect.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!(
                        "Remplacer le slot {:02} · {}",
                        target.slot_index + 1,
                        asset.name
                    ),
                    ui_font(ui.ctx(), TEXT_SMALL),
                    TEXTURE_TINT(),
                );
            } else if let Some((ghost_start_us, ghost_duration_us)) = workspace
                .composition
                .preview_asset_drop(asset_id.as_str(), target_track_id, requested_start_us)
            {
                let ghost_start = ghost_start_us as f64 / 1_000_000.0;
                let ghost_end =
                    (ghost_start_us.saturating_add(ghost_duration_us)) as f64 / 1_000_000.0;
                let left =
                    timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
                let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
                    .min(timeline_right);
                let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
                let ghost_rect = egui::Rect::from_min_max(
                    egui::pos2(left, top),
                    egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
                );
                let (fill, label) = match asset.kind {
                    CompositionAssetKind::Image => (
                        alpha(CLIP_IMAGE_HEAD(), 125),
                        format!("IMAGE · {}", asset.name),
                    ),
                    CompositionAssetKind::Video => {
                        (alpha(ACCENT(), 125), format!("VIDÉO · {}", asset.name))
                    }
                    CompositionAssetKind::Audio => (
                        alpha(CLIP_AUDIO_HEAD(), 125),
                        format!("AUDIO · {}", asset.name),
                    ),
                };
                painter.rect_filled(ghost_rect, egui::CornerRadius::same(RADIUS_CLIP), fill);
                painter.rect_stroke(
                    ghost_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Stroke::new(1.2, ACCENT()),
                    egui::StrokeKind::Inside,
                );
                painter.with_clip_rect(ghost_rect).text(
                    ghost_rect.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    ui_font(ui.ctx(), TEXT_SMALL),
                    TEXTURE_TINT(),
                );
            }
        }
    }

    if let Some(payload) = dragged_quiz_template.as_ref()
        && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
        && ui.clip_rect().contains(position)
        && position.x >= timeline_left
        && position.x <= timeline_right
        && position.y >= rect.top() + ruler_height
        && position.y < rect.bottom()
    {
        let row = ((position.y - rect.top() - ruler_height) / row_height).floor() as usize;
        let target_track_id = track_layout.get(row).map(|track| track.track_id.as_str());
        let is_new_track_row = create_track_drop_active && row == track_layout.len();
        let duration_seconds = payload.duration_seconds;
        if target_track_id.is_some() || is_new_track_row {
            let position_time_us = ((start + (position.x - timeline_left) as f64 / px_per_second)
                .max(0.0)
                * 1_000_000.0)
                .round() as i64;
            if let Some((ghost_start_us, ghost_duration_us)) =
                workspace.composition.preview_quiz_template_drop(
                    &payload.template_id,
                    target_track_id,
                    position_time_us,
                    duration_seconds,
                )
            {
                let ghost_start = ghost_start_us as f64 / 1_000_000.0;
                let ghost_end =
                    ghost_start_us.saturating_add(ghost_duration_us) as f64 / 1_000_000.0;
                let left =
                    timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
                let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
                    .min(timeline_right);
                let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
                let ghost_rect = egui::Rect::from_min_max(
                    egui::pos2(left, top),
                    egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
                );
                let manifest = crate::editing_studio::find_manifest(&payload.template_id).ok();
                let manifest_color = |key: &str, fallback: [u8; 3]| {
                    manifest
                        .as_ref()
                        .and_then(|manifest| {
                            manifest
                                .parameters
                                .iter()
                                .find(|parameter| parameter.key == key)
                        })
                        .and_then(|parameter| parameter.default.as_str())
                        .and_then(crate::editing_studio::parse_color)
                        .unwrap_or(fallback)
                };
                let rgb = manifest_color("backgroundColor", [19, 32, 43]);
                let fill = alpha(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]), 190);
                let accent_rgb = manifest_color("accentColor", [0, 193, 205]);
                let accent = egui::Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
                let secondary_rgb = manifest_color("secondaryColor", accent_rgb);
                let secondary =
                    egui::Color32::from_rgb(secondary_rgb[0], secondary_rgb[1], secondary_rgb[2]);
                painter.rect_filled(ghost_rect, egui::CornerRadius::same(RADIUS_CLIP), fill);
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        ghost_rect.left_top(),
                        egui::pos2(
                            (ghost_rect.left() + 4.0).min(ghost_rect.right()),
                            ghost_rect.bottom(),
                        ),
                    ),
                    egui::CornerRadius::same(RADIUS_CLIP),
                    secondary,
                );
                painter.rect_stroke(
                    ghost_rect,
                    egui::CornerRadius::same(RADIUS_CLIP),
                    egui::Stroke::new(1.5, accent),
                    egui::StrokeKind::Inside,
                );
                painter.with_clip_rect(ghost_rect).text(
                    ghost_rect.left_center() + egui::vec2(5.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    format!("QUIZ · {} · {} s", payload.template_id, duration_seconds),
                    ui_font(ui.ctx(), TEXT_SMALL),
                    accent,
                );
            }
        }
    }

    if let Some(payload) = dragged_motion_template.as_ref()
        && let Some(position) = ctx.input(|input| input.pointer.hover_pos())
        && ui.clip_rect().contains(position)
        && position.x >= timeline_left
        && position.x <= timeline_right
        && position.y >= rect.top() + ruler_height
        && position.y < rect.bottom()
    {
        let raw_row = ((position.y - rect.top() - ruler_height) / row_height)
            .floor()
            .max(0.0) as usize;
        let row = raw_row.min(
            track_layout
                .len()
                .saturating_sub(usize::from(!create_track_drop_active)),
        );
        let target_track_id = payload.component_track.as_ref().and_then(|_| {
            track_layout
                .get(raw_row)
                .filter(|track| {
                    workspace
                        .composition
                        .active
                        .as_ref()
                        .is_some_and(|composition| {
                            composition.track_accepts_motion_brick(&track.track_id)
                        })
                })
                .map(|track| track.track_id.as_str())
        });
        let position_time_us =
            ((start + (position.x - timeline_left) as f64 / px_per_second).max(0.0) * 1_000_000.0)
                .round() as i64;
        if let Some((ghost_start_us, ghost_duration_us)) = workspace
            .composition
            .preview_motion_template_drop(&payload.template_id, target_track_id, position_time_us)
        {
            let ghost_start = ghost_start_us as f64 / 1_000_000.0;
            let ghost_end = ghost_start_us.saturating_add(ghost_duration_us) as f64 / 1_000_000.0;
            let left = timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
            let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
                .min(timeline_right);
            let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
            let ghost_rect = egui::Rect::from_min_max(
                egui::pos2(left, top),
                egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
            );
            let manifest = crate::editing_studio::find_any_manifest(&payload.template_id).ok();
            let manifest_color = |key: &str, fallback: [u8; 3]| {
                manifest
                    .as_ref()
                    .and_then(|manifest| {
                        manifest
                            .parameters
                            .iter()
                            .find(|parameter| parameter.key == key)
                    })
                    .and_then(|parameter| parameter.default.as_str())
                    .and_then(crate::editing_studio::parse_color)
                    .unwrap_or(fallback)
            };
            let rgb = manifest_color("backgroundColor", [16, 18, 22]);
            let fill = alpha(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]), 190);
            let accent_rgb = manifest_color("accentColor", [0, 193, 205]);
            let accent = egui::Color32::from_rgb(accent_rgb[0], accent_rgb[1], accent_rgb[2]);
            let secondary_rgb = manifest_color("secondaryColor", accent_rgb);
            let secondary =
                egui::Color32::from_rgb(secondary_rgb[0], secondary_rgb[1], secondary_rgb[2]);
            painter.rect_filled(ghost_rect, egui::CornerRadius::same(RADIUS_CLIP), fill);
            painter.rect_filled(
                egui::Rect::from_min_max(
                    ghost_rect.left_top(),
                    egui::pos2(
                        (ghost_rect.left() + 4.0).min(ghost_rect.right()),
                        ghost_rect.bottom(),
                    ),
                ),
                egui::CornerRadius::same(RADIUS_CLIP),
                secondary,
            );
            painter.rect_stroke(
                ghost_rect,
                egui::CornerRadius::same(RADIUS_CLIP),
                egui::Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
            let label = match &payload.component_track {
                Some(track_name) => format!(
                    "BRIQUE · {}",
                    super::editing_studio_template_ui::brick_label(
                        &payload.template_id,
                        track_name
                    )
                ),
                None => format!(
                    "TEMPLATE · {} · {} s",
                    manifest
                        .as_ref()
                        .map(|manifest| manifest.name.clone())
                        .unwrap_or_else(|| payload.template_id.clone()),
                    manifest
                        .as_ref()
                        .map(super::editing_studio_template_ui::template_duration_label)
                        .unwrap_or_else(|| payload.duration_seconds.to_string())
                ),
            };
            painter.with_clip_rect(ghost_rect).text(
                ghost_rect.left_center() + egui::vec2(5.0, 0.0),
                egui::Align2::LEFT_CENTER,
                label,
                ui_font(ui.ctx(), TEXT_SMALL),
                accent,
            );
        }
    }

    if let Some((row, ghost_start_us, ghost_duration_us, valid)) = sequence_drop_preview {
        let ghost_start = ghost_start_us as f64 / 1_000_000.0;
        let ghost_end = ghost_start_us.saturating_add(ghost_duration_us) as f64 / 1_000_000.0;
        let left = timeline_left + ((ghost_start.max(start) - start) * px_per_second) as f32;
        let right = (timeline_left + ((ghost_end.min(end) - start) * px_per_second) as f32)
            .min(timeline_right);
        let top = rect.top() + ruler_height + row_height * row as f32 + 3.0;
        let ghost_rect = egui::Rect::from_min_max(
            egui::pos2(left, top),
            egui::pos2(right.max(left + 6.0), top + row_height - 6.0),
        );
        let drop_color = if valid { ACCENT() } else { ERROR() };
        painter.rect_filled(
            ghost_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            alpha(drop_color, 100),
        );
        painter.rect_stroke(
            ghost_rect,
            egui::CornerRadius::same(RADIUS_CLIP),
            egui::Stroke::new(1.5, drop_color),
            egui::StrokeKind::Inside,
        );
        if !valid {
            let row_rect = egui::Rect::from_min_max(
                egui::pos2(
                    timeline_left,
                    rect.top() + ruler_height + row_height * row as f32,
                ),
                egui::pos2(
                    timeline_right,
                    rect.top() + ruler_height + row_height * (row + 1) as f32,
                ),
            );
            painter.rect_stroke(
                row_rect,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(1.5, ERROR()),
                egui::StrokeKind::Inside,
            );
        }
    }

    if let Some(composition) = workspace.composition.active.as_ref() {
        for marker in &composition.timeline_markers {
            let marker_seconds = marker.time_us as f64 / 1_000_000.0;
            if marker_seconds < start || marker_seconds > end {
                continue;
            }
            let x = align_playhead_x(
                ctx,
                timeline_left + ((marker_seconds - start) * px_per_second) as f32,
            );
            painter.line_segment(
                [
                    egui::pos2(x, rect.top() + 1.0),
                    egui::pos2(x, rect.bottom()),
                ],
                egui::Stroke::new(1.0, ACCENT().gamma_multiply(0.42)),
            );
        }
    }

    let playhead_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    if playhead_seconds >= start && playhead_seconds <= end {
        let x = align_playhead_x(
            ctx,
            timeline_left + ((playhead_seconds - start) * px_per_second) as f32,
        );
        if !share_mode {
            playhead_hover_cursor(ui, rect, x);
        }
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 1.0),
                egui::pos2(x, rect.bottom()),
            ],
            egui::Stroke::new(1.0, PLAYHEAD()),
        );
    }
    if share_mode
        && dragged_asset_id.is_none()
        && let Some((fps_num, fps_den, duration_us)) = share_grid
    {
        share_selection::handle_range_drag(
            background_response,
            &mut workspace.composition,
            fps_num,
            fps_den,
            duration_us,
            timeline_left,
            timeline_right,
            start,
            px_per_second,
        );
        if background_response.dragged() || background_response.drag_stopped() {
            ctx.request_repaint();
        }
    }
    if !share_mode
        && !ab_mode
        && !any_clip_interacted
        && (background_response.clicked() || background_response.dragged())
        && let Some(position) = background_response.interact_pointer_pos()
        && position.x >= timeline_left
    {
        let press_origin = ctx
            .input(|i| i.pointer.press_origin())
            .or_else(|| background_response.interact_pointer_pos());
        let is_drag = background_response.dragged()
            && press_origin.is_some_and(|origin| (position - origin).length() > 4.0);

        if is_drag {
            if let Some(origin) = press_origin {
                let marquee_rect = egui::Rect::from_two_pos(origin, position);
                painter.rect_filled(
                    marquee_rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_rgba_unmultiplied(13, 166, 143, 40),
                );
                painter.rect_stroke(
                    marquee_rect,
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(1.5, ACCENT()),
                    egui::StrokeKind::Inside,
                );
                let ctrl_or_shift =
                    ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift);
                let mut hit_ids: std::collections::HashSet<String> = rendered_clip_rects
                    .iter()
                    .filter(|(_, clip_r)| marquee_rect.intersects(*clip_r))
                    .map(|(id, _)| id.clone())
                    .collect();
                if ctrl_or_shift {
                    hit_ids.extend(workspace.composition.selected_clip_ids.iter().cloned());
                }
                workspace.composition.set_selected_clips(hit_ids);
                ctx.request_repaint();
            }
        } else if background_response.clicked() {
            if !ctx.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift) {
                workspace.composition.clear_clip_selection();
            }
            let seconds = start + (position.x - timeline_left) as f64 / px_per_second;
            super::editing_studio_rush_ui::seek(workspace, seconds);
        }
    }
    if ui.rect_contains_pointer(rect) {
        let (scroll, zoom_modifier, position, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl || input.modifiers.shift,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        if scroll != egui::Vec2::ZERO || (zoom_delta - 1.0).abs() > f32::EPSILON {
            if zoom_modifier || (zoom_delta - 1.0).abs() > f32::EPSILON {
                let ratio = position.map_or(0.5, |position| {
                    ((position.x - timeline_left) / timeline_width).clamp(0.0, 1.0)
                }) as f64;
                let anchor = start + ratio * span;
                let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                    scroll.y
                } else {
                    scroll.x
                };
                super::editing_studio_rush_ui::zoom(
                    workspace,
                    if (zoom_delta - 1.0).abs() > f32::EPSILON {
                        zoom_delta
                    } else {
                        (scroll_amount * 0.01).exp()
                    },
                    duration_seconds,
                    anchor,
                    ratio,
                );
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            } else if tracks_scrollable {
                if scroll.x.abs() > f32::EPSILON {
                    workspace.timeline_start_seconds = (start - scroll.x as f64 / px_per_second)
                        .clamp(0.0, (duration_seconds - span).max(0.0));
                    ctx.input_mut(|input| input.smooth_scroll_delta.x = 0.0);
                    ctx.request_repaint();
                }
            } else {
                let delta = if scroll.x.abs() > scroll.y.abs() {
                    scroll.x
                } else {
                    scroll.y
                };
                workspace.timeline_start_seconds = (start - delta as f64 / px_per_second)
                    .clamp(0.0, (duration_seconds - span).max(0.0));
                ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                ctx.request_repaint();
            }
        }
    }
    work_area::paint_track_guides(ctx, workspace, rect, timeline_left, start, px_per_second);
    if editor_ui.broll_assembly.active
        && let Some(target_row) = track_layout
            .iter()
            .position(|track| track.track_id == editor_ui.broll_assembly.target_track_id)
    {
        let voice_row_center = track_layout
            .iter()
            .position(|track| {
                let name = track.name.to_ascii_lowercase();
                ["narrat", "voice", "voix"]
                    .iter()
                    .any(|needle| name.contains(needle))
            })
            .or_else(|| {
                workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        track_layout.iter().position(|track| {
                            composition
                                .audio_clips
                                .iter()
                                .any(|clip| clip.track_id == track.track_id)
                        })
                    })
            })
            .map(|row| rect.top() + ruler_height + row as f32 * row_height + row_height * 0.5);
        let target_top = rect.top() + ruler_height + target_row as f32 * row_height;
        super::editing_studio_broll_ui::paint_ghost_preview(
            &painter,
            rect,
            target_top,
            row_height,
            timeline_left,
            timeline_right,
            start,
            px_per_second,
            voice_row_center,
            &editor_ui.broll_assembly,
        );
    }
}

fn timeline_clip_drag_mode(
    pointer_position: Option<egui::Pos2>,
    clip_rect: egui::Rect,
    clip_start: f64,
    clip_end: f64,
    visible_start: f64,
    visible_end: f64,
) -> TimelineDragMode {
    let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
        clip_rect,
        pointer_pos: pointer_position,
        handle_max_width: 8.0,
        can_trim_start: clip_start >= visible_start,
        can_trim_end: clip_end <= visible_end,
        is_locked: false,
        is_read_only: false,
        context: TimelineCursorContext::Normal,
    });
    match zone {
        TimelineHoverZone::TrimStart => TimelineDragMode::TrimStart,
        TimelineHoverZone::TrimEnd => TimelineDragMode::TrimEnd,
        _ => TimelineDragMode::Move,
    }
}

/// Les états du clip reprennent la liste des variations, qui pilote déjà son badge et son
/// infobulle : la désactivation s'y pose devant les variations.
fn clip_state_labels(
    composition: &Composition,
    clip_id: &str,
    mut labels: Vec<&'static str>,
) -> Vec<&'static str> {
    if composition.clip_is_disabled(clip_id) {
        labels.insert(0, "Désactivé");
    }
    labels
}

struct TimelineClip {
    id: String,
    label: String,
    kind_label: &'static str,
    start_us: i64,
    duration_us: i64,
    row: usize,
    fill: egui::Color32,
    kind: TimelineClipKind,
    disabled: bool,
    effect_count: usize,
    variation_labels: Vec<&'static str>,
    media: Option<TimelineClipMedia>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimelineClipKind {
    Video,
    Image,
    Text,
    Graphic,
    Audio,
    Quiz,
    Sequencer,
}

#[derive(Clone)]
enum TimelineClipMedia {
    Video {
        asset_id: String,
        path: String,
        frame_index: u64,
    },
    Image {
        asset_id: String,
        path: String,
    },
    Audio {
        asset_id: String,
        waveform_path: Option<String>,
        is_candidate: bool,
    },
}

fn handle_shortcuts(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let (
        space,
        delete,
        undo,
        redo,
        validate_candidate,
        mark_in,
        mark_out,
        select_clip,
        clear_area,
        go_in,
        go_out,
    ) = ctx.input(|input| {
        let command = input.modifiers.command || input.modifiers.ctrl;
        (
            input.key_pressed(egui::Key::Space),
            input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
            command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            command
                && (input.key_pressed(egui::Key::Y)
                    || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
            input.key_pressed(egui::Key::Enter),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::I),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::O),
            !command
                && !input.modifiers.alt
                && !input.modifiers.shift
                && input.key_pressed(egui::Key::X),
            !command
                && ((input.modifiers.alt && input.key_pressed(egui::Key::X))
                    || (!input.modifiers.alt
                        && !input.modifiers.shift
                        && input.key_pressed(egui::Key::D))),
            !command
                && !input.modifiers.alt
                && input.modifiers.shift
                && input.key_pressed(egui::Key::I),
            !command
                && !input.modifiers.alt
                && input.modifiers.shift
                && input.key_pressed(egui::Key::O),
        )
    });
    if clear_area {
        workspace.stop_subrender_preview();
        workspace.composition.clear_work_area();
        ctx.request_repaint();
    } else if go_in || go_out {
        let target_us = workspace
            .composition
            .work_area
            .as_ref()
            .and_then(|area| if go_in { area.in_us } else { area.out_us });
        if let Some(target_us) = target_us {
            workspace.stop_subrender_preview();
            super::editing_studio_rush_ui::seek(workspace, target_us as f64 / 1_000_000.0);
        }
    } else if mark_in || mark_out || select_clip {
        let playhead_us = workspace.composition.playhead_us;
        let changed = if select_clip {
            workspace.composition.mark_work_area_clip()
        } else if mark_in {
            workspace.composition.set_work_area_in(playhead_us)
        } else {
            workspace.composition.set_work_area_out(playhead_us)
        };
        if changed {
            workspace.stop_subrender_preview();
            ctx.request_repaint();
        }
    }
    if validate_candidate {
        let candidate_id = workspace
            .composition
            .active
            .as_ref()
            .and_then(|composition| {
                let clip_id = workspace.composition.selected_clip_id.as_deref()?;
                composition.audio_clips.iter().find(|clip| {
                    clip.clip_id == clip_id
                        && clip.kind == AudioClipKind::Voiceover
                        && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                            metadata.status
                                == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                        })
                })
            })
            .map(|clip| clip.clip_id.clone());
        if let Some(candidate_id) = candidate_id {
            workspace
                .composition
                .validate_voiceover_candidate(&candidate_id);
            ctx.request_repaint();
        }
    }
    if space {
        workspace.is_playing = !workspace.is_playing;
    }
    if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::B)) {
        workspace.composition.split_selected();
    }
    if delete {
        workspace.composition.remove_selected();
    }
    if undo {
        workspace.composition.undo();
    }
    if redo {
        workspace.composition.redo();
    }
    if let Some(shortcut) = clip_context_menu::pressed_clip_shortcut(ctx) {
        shortcut.apply(&mut workspace.composition);
        ctx.request_repaint();
    }
}

fn panel_with_margin(ui: &mut egui::Ui, margin: i8, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::same(margin))
        .show(ui, add_contents);
}

#[cfg(test)]
mod sequence_drag_tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, CompositionAssetKind, CompositionTrack, TextAlignment, TextClip,
        VideoClip,
    };

    #[test]
    fn sequence_label_ellipsis_preserves_grapheme_clusters() {
        let label = "e\u{301}👩‍💻Projet";
        let (truncated, was_truncated) = ellipsize_by_grapheme(label, 2.5, |value| {
            value
                .graphemes(true)
                .map(|grapheme| if grapheme == "…" { 0.5 } else { 1.0 })
                .sum()
        });

        assert!(was_truncated);
        assert_eq!(truncated, "e\u{301}👩‍💻…");
        assert_eq!(truncated.graphemes(true).count(), 3);
    }

    fn drag_test_composition(target_locked: bool) -> Composition {
        let mut composition = Composition::blank("project", "Séquence");
        composition.tracks.extend([
            CompositionTrack {
                track_id: "track-2".into(),
                name: "Piste 2".into(),
                locked: target_locked,
                visible: true,
                muted: false,
            },
            CompositionTrack {
                track_id: "track-overlay".into(),
                name: "Habillage".into(),
                locked: false,
                visible: true,
                muted: false,
            },
        ]);
        composition.assets.push(CompositionAsset {
            asset_id: "video-asset".into(),
            kind: CompositionAssetKind::Video,
            name: "source synthetique.mp4".into(),
            path: "source synthetique.mp4".into(),
            sha256: "0".repeat(64),
            duration_us: 20_000_000,
            width: 1920,
            height: 1080,
            fps_num: 30,
            fps_den: 1,
            waveform_path: None,
        });
        composition.video_clips.extend([
            VideoClip {
                clip_id: "clip-a".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 1_000_000,
                source_in_us: 0,
                duration_us: 1_000_000,
            },
            VideoClip {
                clip_id: "clip-b".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 2_000_000,
                source_in_us: 1_000_000,
                duration_us: 1_000_000,
            },
            VideoClip {
                clip_id: "clip-free".into(),
                asset_id: "video-asset".into(),
                track_id: "track-1".into(),
                start_us: 8_000_000,
                source_in_us: 2_000_000,
                duration_us: 1_000_000,
            },
        ]);
        composition.text_clips.push(TextClip {
            clip_id: "overlay-a".into(),
            track_id: "track-overlay".into(),
            start_us: 1_200_000,
            duration_us: 500_000,
            text: "lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition
            .create_sequence("sequence", "Séquence narrative")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-b")
            .unwrap();
        composition.link_clips("clip-a", "overlay-a").unwrap();
        composition.validate().unwrap();
        composition
    }

    fn drag_test_workspace(target_locked: bool) -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project".into();
        workspace.composition.project_id = "project".into();
        workspace
            .composition
            .set_active(drag_test_composition(target_locked), false);
        workspace
    }

    #[test]
    fn zoomed_out_time_scale_extends_the_ruler_past_composition_end() {
        let mut workspace = drag_test_workspace(false);
        workspace.timeline_zoom = super::super::editing_studio_rush_ui::MIN_TIMELINE_ZOOM;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 90.0));

        let scale = timeline_time_scale(rect, &workspace, 60.0);

        assert_eq!(scale.start, 0.0);
        assert!((scale.span - 600.0).abs() < 0.001);
        assert!((scale.end - 600.0).abs() < 0.001);
        assert!(scale.end > 60.0);
    }

    fn drag_test_frame(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        events: Vec<egui::Event>,
    ) -> (egui::Rect, egui::Rect) {
        let mut timeline_rect = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                events,
                ..Default::default()
            },
            |ctx| {
                handle_sequence_clip_drag_escape(ctx, workspace, editor_ui);
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.columns(2, |columns| {
                        composition_sequence_list(
                            &mut columns[0],
                            &mut workspace.composition,
                            false,
                            !editor_ui.video_ab_assembly.active,
                        );

                        let timeline_size = columns[1].available_size();
                        let (rect, background_response) = columns[1]
                            .allocate_exact_size(timeline_size, egui::Sense::click_and_drag());
                        timeline_rect = Some(rect);
                        let track_layout = workspace
                            .composition
                            .active
                            .as_ref()
                            .map(timeline_track_layout)
                            .unwrap_or_default();
                        let create_track_drop_active = track_layout.len()
                            < crate::editing_studio::MAX_COMPOSITION_TRACKS
                            && !workspace.composition.read_only()
                            && (egui::DragAndDrop::payload::<String>(ctx).is_some_and(
                                |asset_id| {
                                    workspace
                                        .composition
                                        .active
                                        .as_ref()
                                        .and_then(|composition| {
                                            composition.asset(asset_id.as_str())
                                        })
                                        .is_some()
                                },
                            ) || workspace.composition.timeline_drag_can_create_track()
                                || egui::DragAndDrop::payload::<SequenceClipDragPayload>(ctx)
                                    .is_some()
                                || timeline_narrative_clip_drag_active(
                                    ctx,
                                    workspace,
                                    workspace.composition.timeline_share_selection().enabled(),
                                    editor_ui.video_ab_assembly.active,
                                ));
                        let duration_seconds =
                            workspace
                                .composition
                                .active
                                .as_ref()
                                .map_or(12.0, |composition| {
                                    (composition.duration_us().max(12_000_000) as f64) / 1_000_000.0
                                });
                        paint_timeline(
                            &mut columns[1],
                            ctx,
                            workspace,
                            editor_ui,
                            rect,
                            &background_response,
                            duration_seconds,
                            0.0,
                            90.0,
                            &track_layout,
                            create_track_drop_active,
                            false,
                            false,
                            "test-projet",
                        );
                    });
                });
            },
        );
        let source_rect = ctx
            .data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(("sequence-drag-test-row", "clip-a")))
            })
            .expect("la ligne de clip réelle dans Séquences est dessinée");
        (
            source_rect,
            timeline_rect.expect("la timeline de test est dessinée"),
        )
    }

    fn move_pointer_to(position: egui::Pos2) -> Vec<egui::Event> {
        vec![egui::Event::PointerMoved(position)]
    }

    fn pointer_button(position: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn escape_key() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn drag_test_duration_seconds(workspace: &StudioWorkspace) -> f64 {
        workspace
            .composition
            .active
            .as_ref()
            .map_or(12.0, |composition| {
                (composition.duration_us().max(12_000_000) as f64) / 1_000_000.0
            })
    }

    fn drag_test_position(
        workspace: &StudioWorkspace,
        timeline_rect: egui::Rect,
        time_seconds: f64,
        row: usize,
    ) -> egui::Pos2 {
        let scale = timeline_time_scale(
            timeline_rect,
            workspace,
            drag_test_duration_seconds(workspace),
        );
        egui::pos2(
            scale.timeline_left + ((time_seconds - scale.start) * scale.px_per_second) as f32,
            timeline_rect.top() + (row as f32 + 0.5) * 90.0,
        )
    }

    fn drag_test_timeline_clip_rect(ctx: &egui::Context, clip_id: &str) -> egui::Rect {
        ctx.data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::new((
                "sequence-drag-test-timeline-clip",
                clip_id,
            )))
        })
        .expect("le clip réel est dessiné dans la timeline")
    }

    fn drag_test_sequence_row_rect(ctx: &egui::Context, clip_id: &str) -> egui::Rect {
        ctx.data(|data| {
            data.get_temp::<egui::Rect>(egui::Id::new(("sequence-drag-test-row", clip_id)))
        })
        .expect("la ligne réelle du clip est dessinée dans Séquences")
    }

    fn drag_start_and_move(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        source_position: egui::Pos2,
        target_position: egui::Pos2,
    ) -> bool {
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(source_position),
        );
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(source_position),
                pointer_button(source_position, true),
            ],
        );
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        // A timeline clip creates its typed payload while the clip widget is
        // being painted, after the timeline's preview pass. Let the requested
        // repaint render that preview before observing or releasing the drag.
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        ctx.data(|data| {
            data.get_temp::<bool>(egui::Id::new("sequence-drag-test-invalid-preview"))
                .unwrap_or(false)
        })
    }

    fn drag_release(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        target_position: egui::Pos2,
        escape: bool,
    ) {
        if escape {
            let _ = drag_test_frame(
                ctx,
                workspace,
                editor_ui,
                screen_rect,
                vec![egui::Event::PointerMoved(target_position), escape_key()],
            );
        }
        let _ = drag_test_frame(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );
    }

    fn drag_to_target(
        ctx: &egui::Context,
        workspace: &mut StudioWorkspace,
        editor_ui: &mut EditingStudioUiState,
        screen_rect: egui::Rect,
        source_position: egui::Pos2,
        target_position: egui::Pos2,
        escape: bool,
    ) -> bool {
        let invalid_preview = drag_start_and_move(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            source_position,
            target_position,
        );
        drag_release(
            ctx,
            workspace,
            editor_ui,
            screen_rect,
            target_position,
            escape,
        );
        invalid_preview
    }

    #[test]
    fn timeline_drag_mode_preserves_center_move_and_edge_trim() {
        let clip_rect = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(110.0, 34.0));

        assert!(matches!(
            timeline_clip_drag_mode(Some(egui::pos2(12.0, 20.0)), clip_rect, 1.0, 3.0, 0.0, 10.0,),
            TimelineDragMode::TrimStart
        ));
        assert!(matches!(
            timeline_clip_drag_mode(Some(egui::pos2(60.0, 20.0)), clip_rect, 1.0, 3.0, 0.0, 10.0,),
            TimelineDragMode::Move
        ));
        assert!(matches!(
            timeline_clip_drag_mode(
                Some(egui::pos2(108.0, 20.0)),
                clip_rect,
                1.0,
                3.0,
                0.0,
                10.0,
            ),
            TimelineDragMode::TrimEnd
        ));
    }

    #[test]
    fn timeline_drop_rank_uses_release_pointer_not_the_grab_offset() {
        let mut composition = Composition::blank("project", "Séquence");
        composition.text_clips.extend([
            crate::editing_studio::TextClip {
                clip_id: "clip-a".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 4_000_000,
                text: "A".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
            crate::editing_studio::TextClip {
                clip_id: "clip-b".into(),
                track_id: "track-1".into(),
                start_us: 4_000_000,
                duration_us: 1_000_000,
                text: "B".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: TextAlignment::Center,
                bold: false,
                box_style: None,
            },
        ]);
        composition.create_sequence("sequence", "Séquence").unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-a")
            .unwrap();
        composition
            .add_clip_to_sequence("sequence", "clip-b")
            .unwrap();

        // The clip's preserved grab point would leave its center at 2.8 s,
        // before B's center at 4.5 s. The release cursor is at 4.6 s, after B.
        let plan = sequence_drop_plan(&composition, "sequence", "clip-a", 800_000, Some(4_600_000));

        assert_eq!(plan, Some((1, None)));
    }

    #[test]
    fn media_string_payload_still_inserts_a_clip_without_moving_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 4.8, 1);

        // Media drags keep using their String payload; sequence clips carry a
        // typed SequenceClipDragPayload and follow a separate commit path.
        egui::DragAndDrop::set_payload(&ctx, "video-asset".to_owned());
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );

        let composition = workspace.composition.active.as_ref().unwrap();
        assert_eq!(composition.video_clips.len(), 4);
        assert_eq!(composition.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        let inserted = composition
            .video_clips
            .iter()
            .find(|clip| clip.track_id == "track-2")
            .expect("le média est inséré sur la piste visée");
        assert_eq!(inserted.asset_id, "video-asset");
        assert_eq!(inserted.start_us, 4_800_000);
    }

    #[test]
    fn media_drop_on_the_creation_row_adds_a_track_and_undo_restores_the_composition() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let before = workspace.composition.active.clone().unwrap();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());
        egui::DragAndDrop::set_payload(&ctx, "video-asset".to_owned());
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            vec![
                egui::Event::PointerMoved(target_position),
                pointer_button(target_position, false),
            ],
        );

        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        let inserted = after
            .video_clips
            .iter()
            .find(|clip| clip.track_id == new_track_id)
            .expect("le média est inséré sur la piste créée");
        assert_eq!(inserted.asset_id, "video-asset");
        assert_eq!(inserted.start_us, 4_800_000);
        assert_eq!(after.sequences, before.sequences);

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
    }

    #[test]
    fn existing_timeline_clip_drop_on_the_creation_row_moves_to_new_track_and_undoes() {
        let mut workspace = drag_test_workspace(false);
        let linked_title = TextClip {
            clip_id: "linked-free-title".into(),
            track_id: "track-overlay".into(),
            start_us: 8_200_000,
            duration_us: 500_000,
            text: "Titre lié".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        };
        let composition = workspace.composition.active.as_mut().unwrap();
        composition.text_clips.push(linked_title);
        composition
            .link_clips("clip-free", "linked-free-title")
            .unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        // The first paint may sync the script from the existing title clips;
        // capture undo state after that setup and immediately before dragging.
        let before = workspace.composition.active.clone().unwrap();
        let source_position = drag_test_timeline_clip_rect(&ctx, "clip-free").center();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let drop_probe = ctx.data(|data| {
            data.get_temp::<(bool, Option<usize>, bool, bool)>(egui::Id::new(
                "timeline-new-track-drop-probe",
            ))
        });
        assert_eq!(
            drop_probe,
            Some((true, Some(before.tracks.len()), true, true)),
            "la dernière rangée doit être reconnue comme cible avant la fin du geste"
        );
        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        let moved_video = after
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == "clip-free")
            .unwrap();
        assert_eq!(moved_video.track_id, new_track_id);
        assert!((moved_video.start_us - 4_300_000).abs() <= 33_334);
        let moved_title = after
            .text_clips
            .iter()
            .find(|clip| clip.clip_id == "linked-free-title")
            .unwrap();
        assert_eq!(moved_title.track_id, "track-overlay");
        assert_eq!(moved_title.start_us, moved_video.start_us + 200_000);
        assert!(workspace.composition.can_undo());

        workspace.composition.undo();
        let restored = workspace.composition.active.as_ref().unwrap();
        assert_eq!(restored.tracks, before.tracks);
        assert_eq!(
            restored.clip_timing_on_track("clip-free"),
            before.clip_timing_on_track("clip-free")
        );
        assert_eq!(
            restored.clip_timing_on_track("linked-free-title"),
            before.clip_timing_on_track("linked-free-title")
        );
        assert_eq!(restored.sequences, before.sequences);
    }

    #[test]
    fn narrative_timeline_clip_drop_on_the_creation_row_preserves_sequence_and_undoes() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = source_rect.center();
        let target_position =
            drag_test_position(&workspace, timeline_rect, 4.8, before.tracks.len());

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let after = workspace.composition.active.as_ref().unwrap().clone();
        assert_eq!(after.tracks.len(), before.tracks.len() + 1);
        let new_track_id = after.tracks.last().unwrap().track_id.as_str();
        assert_eq!(
            after.sequences[0].clip_ids.len(),
            before.sequences[0].clip_ids.len()
        );
        assert!(after.sequences[0].clip_ids.contains(&"clip-a".to_owned()));
        assert_eq!(
            after.clip_timing_on_track("clip-a").unwrap().2,
            new_track_id
        );
        assert_eq!(after.clip_timing_on_track("clip-b").unwrap().2, "track-1");

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
    }

    #[test]
    fn sequence_list_drag_commits_to_the_released_track_and_reflows_linked_clips() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_sequence_row_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-b", "clip-a"]);
        assert_eq!(
            moved.clip_timing_on_track("clip-a").unwrap(),
            (2_000_000, 1_000_000, "track-2")
        );
        assert_eq!(moved.clip_timing_on_track("clip-b").unwrap().0, 1_000_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            2_200_000
        );
        assert_eq!(
            moved.clip_timing_on_track("clip-free").unwrap().0,
            8_000_000
        );
        let moved = moved.clone();

        workspace.composition.undo();
        let mut restored = workspace.composition.active.as_ref().unwrap().clone();
        restored.updated_at_ms = before.updated_at_ms;
        assert_eq!(restored, before);
        workspace.composition.redo();
        let mut redone = workspace.composition.active.as_ref().unwrap().clone();
        redone.updated_at_ms = moved.updated_at_ms;
        assert_eq!(redone, moved);
        assert!(workspace.composition.can_undo());
        assert!(!workspace.composition.can_redo());
        assert!(workspace.composition.can_undo());
        assert!(!workspace.composition.can_redo());
    }

    #[test]
    fn timeline_clip_drag_commits_the_same_track_and_order_change() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_timeline_clip_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-b", "clip-a"]);
        assert_eq!(
            moved.clip_timing_on_track("clip-a").unwrap(),
            (2_000_000, 1_000_000, "track-2")
        );
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            2_200_000
        );
    }

    #[test]
    fn timeline_clip_drag_preserves_its_grab_offset_when_translating_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.left() + 12.0, clip_rect.center().y);
        let target_position = drag_test_position(&workspace, timeline_rect, 5.3, 0);
        let (_, timeline_left, _, visible_start, px_per_second, _, _) = ctx
            .data(|data| {
                data.get_temp::<(egui::Rect, f32, f32, f64, f64, f32, f32)>(egui::Id::new(
                    "sequence-drag-test-timeline-geometry",
                ))
            })
            .unwrap();
        let original_start_us = workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .clip_timing_on_track("clip-a")
            .unwrap()
            .0;
        let source_pointer_time_us = timeline_pointer_time_us(
            source_position.x,
            timeline_left,
            visible_start,
            px_per_second,
        );
        let target_pointer_time_us = timeline_pointer_time_us(
            target_position.x,
            timeline_left,
            visible_start,
            px_per_second,
        );
        let expected_start_us = original_start_us
            .saturating_add(target_pointer_time_us.saturating_sub(source_pointer_time_us));
        let composition = workspace.composition.active.as_ref().unwrap();
        let frame_tolerance_us =
            ((1_000_000.0 * composition.fps_den as f64 / composition.fps_num as f64) / 2.0).ceil()
                as i64;

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        let moved_start_us = moved.clip_timing_on_track("clip-a").unwrap().0;
        assert!((moved_start_us - expected_start_us).abs() <= frame_tolerance_us);
        assert_eq!(
            moved.clip_timing_on_track("clip-b").unwrap().0,
            moved_start_us + 1_000_000
        );
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            moved_start_us + 200_000
        );
    }

    #[test]
    fn sequence_list_drop_on_locked_track_is_atomic() {
        let mut workspace = drag_test_workspace(true);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        let plan = sequence_drop_plan(&before, "sequence", "clip-a", 2_300_000, None).unwrap();
        assert!(!sequence_move_preview_valid(
            &before, "sequence", "clip-a", plan.0, "track-2", plan.1,
        ));

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());

        let mut timeline_workspace = drag_test_workspace(true);
        let before_timeline = timeline_workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut timeline_workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&timeline_workspace, timeline_rect, 2.8, 1);

        assert!(drag_to_target(
            &ctx,
            &mut timeline_workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(
            timeline_workspace.composition.active.as_ref(),
            Some(&before_timeline)
        );
        assert!(timeline_workspace.composition.error.is_some());
    }

    #[test]
    fn cancelled_outside_and_ab_mode_sequence_drags_do_not_commit() {
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));

        let mut cancelled = drag_test_workspace(false);
        let before_cancelled = cancelled.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut cancelled,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&cancelled, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut cancelled,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            true,
        );
        assert_eq!(
            cancelled.composition.active.as_ref(),
            Some(&before_cancelled)
        );

        let mut timeline_cancelled = drag_test_workspace(false);
        let before_timeline_cancelled = timeline_cancelled.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut timeline_cancelled,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&timeline_cancelled, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut timeline_cancelled,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            true,
        );
        assert_eq!(
            timeline_cancelled.composition.active.as_ref(),
            Some(&before_timeline_cancelled)
        );

        let mut outside = drag_test_workspace(false);
        let before_outside = outside.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let _ = drag_test_frame(&ctx, &mut outside, &mut editor_ui, screen_rect, Vec::new());
        drag_to_target(
            &ctx,
            &mut outside,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            egui::pos2(24.0, 690.0),
            false,
        );
        assert_eq!(outside.composition.active.as_ref(), Some(&before_outside));

        let mut timeline_outside = drag_test_workspace(false);
        let before_timeline_outside = timeline_outside.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let _ = drag_test_frame(
            &ctx,
            &mut timeline_outside,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        drag_to_target(
            &ctx,
            &mut timeline_outside,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            egui::pos2(24.0, 690.0),
            false,
        );
        assert_eq!(
            timeline_outside.composition.active.as_ref(),
            Some(&before_timeline_outside)
        );

        let mut ab_mode = drag_test_workspace(false);
        let before_ab = ab_mode.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.video_ab_assembly.active = true;
        let (_, timeline_rect) =
            drag_test_frame(&ctx, &mut ab_mode, &mut editor_ui, screen_rect, Vec::new());
        let target_position = drag_test_position(&ab_mode, timeline_rect, 2.8, 1);
        drag_to_target(
            &ctx,
            &mut ab_mode,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        );
        assert_eq!(ab_mode.composition.active.as_ref(), Some(&before_ab));
    }

    #[test]
    fn locked_sequence_sources_cannot_start_a_list_or_timeline_drag() {
        let mut workspace = drag_test_workspace(false);
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .tracks
            .iter_mut()
            .find(|track| track.track_id == "track-1")
            .unwrap()
            .locked = true;
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(workspace.composition.active.as_ref(), Some(&before));

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_timeline_clip_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));
        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
    }

    #[test]
    fn a_collision_shows_an_invalid_preview_and_leaves_the_composition_unchanged() {
        let mut workspace = drag_test_workspace(false);
        workspace
            .composition
            .active
            .as_mut()
            .unwrap()
            .video_clips
            .push(VideoClip {
                clip_id: "clip-collision".into(),
                asset_id: "video-asset".into(),
                track_id: "track-2".into(),
                start_us: 2_000_000,
                source_in_us: 3_000_000,
                duration_us: 1_000_000,
            });
        workspace
            .composition
            .active
            .as_ref()
            .unwrap()
            .validate()
            .unwrap();
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());
    }

    #[test]
    fn moving_the_last_member_past_the_composition_end_is_rejected_atomically() {
        let mut workspace = drag_test_workspace(false);
        let max_duration_us = crate::editing_studio::MAX_COMPOSITION_DURATION_US;
        let composition = workspace.composition.active.as_mut().unwrap();
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "clip-a")
            .unwrap()
            .start_us = max_duration_us - 2_000_000;
        composition
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "clip-b")
            .unwrap()
            .start_us = max_duration_us - 1_000_000;
        composition
            .text_clips
            .iter_mut()
            .find(|clip| clip.clip_id == "overlay-a")
            .unwrap()
            .start_us = max_duration_us - 1_800_000;
        composition.validate().unwrap();
        workspace.timeline_zoom = 64.0;
        let duration_seconds = max_duration_us as f64 / 1_000_000.0;
        workspace.timeline_start_seconds =
            duration_seconds - duration_seconds / workspace.timeline_zoom as f64;
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, duration_seconds, 1);

        assert!(drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-b").center(),
            target_position,
            false,
        ));

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
        assert!(workspace.composition.error.is_some());
    }

    #[test]
    fn a_stale_sequence_id_shows_an_invalid_preview_and_cannot_commit() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let source_position = drag_test_sequence_row_rect(&ctx, "clip-a").center();
        let target_position = drag_test_position(&workspace, timeline_rect, 2.8, 1);
        drag_start_and_move(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
        );
        workspace.composition.active.as_mut().unwrap().sequences[0].sequence_id =
            "sequence-remplacee".into();
        let before_release = workspace.composition.active.clone().unwrap();
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            move_pointer_to(target_position),
        );
        assert!(ctx.data(|data| {
            data.get_temp::<bool>(egui::Id::new("sequence-drag-test-invalid-preview"))
                .unwrap_or(false)
        }));

        drag_release(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            target_position,
            false,
        );

        assert_eq!(workspace.composition.active.as_ref(), Some(&before_release));
        assert!(
            workspace
                .composition
                .error
                .as_deref()
                .is_some_and(|error| { error.contains("n’existe plus") })
        );
    }

    #[test]
    fn sequence_drop_snaps_to_the_playhead_when_snapping_is_enabled() {
        let mut workspace = drag_test_workspace(false);
        assert!(workspace.composition.snap_enabled());
        workspace.composition.playhead_us = 5_000_000;
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 5.4, 1);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.clip_timing_on_track("clip-a").unwrap().0, 5_000_000);
        assert_eq!(moved.clip_timing_on_track("clip-b").unwrap().0, 6_000_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            5_200_000
        );
    }

    #[test]
    fn a_single_member_sequence_can_move_to_a_new_time() {
        let mut workspace = drag_test_workspace(false);
        workspace.composition.active.as_mut().unwrap().sequences[0].clip_ids =
            vec!["clip-a".into()];
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let (_, timeline_rect) = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let target_position = drag_test_position(&workspace, timeline_rect, 5.3, 0);

        assert!(!drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            drag_test_sequence_row_rect(&ctx, "clip-a").center(),
            target_position,
            false,
        ));

        let moved = workspace.composition.active.as_ref().unwrap();
        assert_eq!(moved.sequences[0].clip_ids, ["clip-a"]);
        assert_eq!(moved.clip_timing_on_track("clip-a").unwrap().0, 4_800_000);
        assert_eq!(
            moved.clip_timing_on_track("overlay-a").unwrap().0,
            5_000_000
        );
    }

    #[test]
    fn dragging_a_clip_edge_trims_it_without_reordering_the_sequence() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.right() - 2.0, clip_rect.center().y);
        let target_position = source_position + egui::vec2(20.0, 0.0);

        drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            false,
        );

        let trimmed = workspace.composition.active.as_ref().unwrap();
        assert_eq!(trimmed.sequences[0].clip_ids, ["clip-a", "clip-b"]);
        assert_eq!(trimmed.clip_timing_on_track("clip-a").unwrap().0, 1_000_000);
        assert!(trimmed.clip_timing_on_track("clip-a").unwrap().1 > 1_000_000);
        assert_eq!(
            trimmed.clip_timing_on_track("clip-b").unwrap().0,
            1_000_000 + trimmed.clip_timing_on_track("clip-a").unwrap().1
        );
    }

    #[test]
    fn escape_cancels_a_timeline_edge_trim() {
        let mut workspace = drag_test_workspace(false);
        let before = workspace.composition.active.clone().unwrap();
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        let _ = drag_test_frame(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            Vec::new(),
        );
        let clip_rect = drag_test_timeline_clip_rect(&ctx, "clip-a");
        let source_position = egui::pos2(clip_rect.right() - 2.0, clip_rect.center().y);
        let target_position = source_position + egui::vec2(20.0, 0.0);

        drag_to_target(
            &ctx,
            &mut workspace,
            &mut editor_ui,
            screen_rect,
            source_position,
            target_position,
            true,
        );

        assert_eq!(workspace.composition.active.as_ref(), Some(&before));
    }

    #[test]
    fn composition_workspace_panel_skills_tab_renders_without_panic() {
        let mut workspace = drag_test_workspace(false);
        let ctx = egui::Context::default();
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.composition_panel = EditingStudioCompositionPanel::Skills;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                composition_workspace_panel(
                    ui,
                    ctx,
                    &mut workspace,
                    &mut editor_ui,
                    false,
                    false,
                    true,
                );
            });
        });
        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Skills
        );
    }

    #[test]
    fn compact_timeline_quiz_pane_routes_to_the_visible_timeline_panel() {
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.composition_panel = EditingStudioCompositionPanel::Media;
        editor_ui.timeline_composition_panel = EditingStudioCompositionPanel::Sequences;

        set_visible_composition_panel(&mut editor_ui, true, EditingStudioCompositionPanel::Quiz);

        assert_eq!(
            editor_ui.timeline_composition_panel,
            EditingStudioCompositionPanel::Quiz
        );
        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Media
        );

        set_visible_composition_panel(
            &mut editor_ui,
            false,
            EditingStudioCompositionPanel::Effects,
        );

        assert_eq!(
            editor_ui.composition_panel,
            EditingStudioCompositionPanel::Effects
        );
        assert_eq!(
            editor_ui.timeline_composition_panel,
            EditingStudioCompositionPanel::Quiz
        );
    }

    #[test]
    fn timeline_navigation_reserved_height_matches_zoom_state() {
        let mut workspace = drag_test_workspace(false);
        workspace.timeline_zoom = 1.0;
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 0.0),
            (false, 0.0)
        );
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 8.0),
            (false, 0.0)
        );

        workspace.timeline_zoom = 2.0;
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 0.0),
            (true, 14.0)
        );
        assert_eq!(
            timeline_navigation_reserved_height(&workspace, 60.0, 8.0),
            (true, 22.0)
        );
    }

    #[test]
    fn draw_timeline_panel_reclaims_unused_bottom_space_when_zoomed_and_unzoomed() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(false);
        let mut editor_ui = EditingStudioUiState::default();
        if let Some(composition) = workspace.composition.active.as_mut() {
            for index in 4..=12 {
                composition.tracks.push(CompositionTrack {
                    track_id: format!("track-extra-{index}"),
                    name: format!("Piste {index}"),
                    locked: false,
                    visible: true,
                    muted: false,
                });
            }
        }

        let run_panel = |workspace: &mut StudioWorkspace, editor_ui: &mut EditingStudioUiState| {
            let mut panel_rect = None;
            let mut rows_viewport_rect = None;
            for _ in 0..2 {
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280.0, 260.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ctx, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                panel_rect = draw_timeline_panel(
                                    ui, ctx, workspace, editor_ui, 260.0, false, false, false,
                                    "Test",
                                );
                            });
                    },
                );
                rows_viewport_rect = ctx.data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::new(
                        "studio-timeline-test-rows-viewport-rect",
                    ))
                });
            }
            (
                panel_rect.expect("timeline panel rect"),
                rows_viewport_rect.expect("timeline rows viewport rect"),
            )
        };

        workspace.timeline_zoom = 1.0;
        let (unzoomed_panel_rect, unzoomed_rows_rect) = run_panel(&mut workspace, &mut editor_ui);
        assert!(
            (unzoomed_panel_rect.bottom() - 5.0 - unzoomed_rows_rect.bottom()).abs() < 0.5,
            "unzoomed rows bottom {} should reach panel bottom minus margin {}",
            unzoomed_rows_rect.bottom(),
            unzoomed_panel_rect.bottom() - 5.0
        );

        workspace.timeline_zoom = 2.0;
        let (zoomed_panel_rect, zoomed_rows_rect) = run_panel(&mut workspace, &mut editor_ui);
        assert!(
            (zoomed_panel_rect.bottom() - 5.0 - 14.0 - zoomed_rows_rect.bottom()).abs() < 0.5,
            "zoomed rows bottom {} should sit 14pt above panel bottom minus margin {}",
            zoomed_rows_rect.bottom(),
            zoomed_panel_rect.bottom() - 5.0 - 14.0
        );
        assert!(
            ((unzoomed_rows_rect.height() - zoomed_rows_rect.height()) - 14.0).abs() < 0.5,
            "unzoomed ({}) vs zoomed ({}) height delta should be 14pt",
            unzoomed_rows_rect.height(),
            zoomed_rows_rect.height()
        );
    }

    #[test]
    fn chronology_tabs_bar_stays_inside_timeline_panel_below_upper_panes() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(false);
        let second = Composition::blank(&workspace.project_id, "Chronologie 02");
        if let Some(first) = workspace.composition.active.clone() {
            workspace.composition.compositions = vec![first, second];
        }
        let mut editor_ui = EditingStudioUiState::default();
        editor_ui.view = EditingStudioView::MontageVideo;

        let mut bar_rect = None;
        let mut panel_rect = None;
        let mut rows_rect = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            composition_editor_ui(
                                ui,
                                ctx,
                                &mut workspace,
                                &mut editor_ui,
                                false,
                                "Test",
                            );
                        });
                },
            );
            bar_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(
                    "studio-timeline-test-chronology-bar-rect",
                ))
            });
            panel_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new("studio-timeline-test-panel-rect"))
            });
            rows_rect = ctx.data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(
                    "studio-timeline-test-rows-viewport-rect",
                ))
            });
        }

        let bar_rect = bar_rect.expect("chronology tabs bar rect");
        let panel_rect = panel_rect.expect("timeline panel rect");
        let rows_rect = rows_rect.expect("timeline rows rect");
        assert!(
            bar_rect.top() >= panel_rect.top() + 4.0 - 0.1,
            "chronology bar top ({}) should sit inside timeline panel top ({}) clear of resize handle",
            bar_rect.top(),
            panel_rect.top()
        );
        assert!(
            bar_rect.bottom() <= rows_rect.top(),
            "chronology bar bottom ({}) should sit above timeline track rows ({})",
            bar_rect.bottom(),
            rows_rect.top()
        );
        assert!(
            panel_rect.top() > screen_rect.height() * 0.45,
            "timeline panel ({}) should sit in the lower portion below the upper Montage panes",
            panel_rect.top()
        );
    }

    #[test]
    fn import_menu_shows_two_lines_and_remains_enabled_on_locked_track() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(true);
        if let Some(composition) = workspace.composition.active.as_mut() {
            composition.tracks[0].locked = true;
            workspace.composition.selected_track_id = Some(composition.tracks[0].track_id.clone());
        }
        let mut opentoonz_action_requested = None;
        let mut vectorize_action_requested = None;
        let mut vectorize_svg_offer = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 520.0));

        let mut import_button_pos = None;
        for _ in 0..2 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
            for shape in &output.shapes {
                if let egui::epaint::Shape::Text(text) = &shape.shape
                    && text.galley.text() == "+ Importer"
                {
                    import_button_pos = Some(text.pos + egui::vec2(10.0, 5.0));
                }
            }
        }
        let import_button_pos = import_button_pos.expect("+ Importer button position");

        let mut menu_texts = Vec::new();
        let mut media_item_pos = None;
        for step in 0..3 {
            let mut events = Vec::new();
            if step == 0 {
                events.push(egui::Event::PointerMoved(import_button_pos));
                events.push(egui::Event::PointerButton {
                    pos: import_button_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                });
            } else if step == 1 {
                events.push(egui::Event::PointerButton {
                    pos: import_button_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
            if step == 2 {
                for shape in &output.shapes {
                    if let egui::epaint::Shape::Text(text) = &shape.shape {
                        let label = text.galley.text().to_owned();
                        if label == "Importer des médias…" {
                            media_item_pos = Some(text.pos + egui::vec2(10.0, 5.0));
                        }
                        menu_texts.push(label);
                    }
                }
            }
        }

        assert!(
            menu_texts.iter().any(|text| text == "Importer des médias…"),
            "menu texts should include Importer des médias…, got {menu_texts:?}"
        );
        assert!(
            menu_texts
                .iter()
                .any(|text| text == "Animation OpenToonz ▸"),
            "menu texts should include Animation OpenToonz ▸, got {menu_texts:?}"
        );
        for legacy in [
            "Image fixe…",
            "Vidéo source…",
            "Voix off…",
            "Musique…",
            "Effet sonore…",
        ] {
            assert!(
                !menu_texts.iter().any(|text| text == legacy),
                "legacy menu item {legacy} should be removed"
            );
        }

        let media_item_pos = media_item_pos.expect("Importer des médias… position");
        for pressed in [true, false] {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen_rect),
                    events: vec![
                        egui::Event::PointerMoved(media_item_pos),
                        egui::Event::PointerButton {
                            pos: media_item_pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        composition_assets_panel_ui(
                            ui,
                            ctx,
                            &mut workspace.composition,
                            "test-import-menu-list",
                            true,
                            &mut opentoonz_action_requested,
                            &mut vectorize_action_requested,
                            &mut vectorize_svg_offer,
                        );
                    });
                },
            );
        }
        assert!(
            workspace.composition.media_import_pending(),
            "l’import unifié doit rester actif même quand la piste sélectionnée est verrouillée"
        );
    }

    #[test]
    fn sources_du_projet_accepts_dropped_files_when_non_empty() {
        let ctx = egui::Context::default();
        let mut workspace = drag_test_workspace(true);
        assert!(
            !workspace
                .composition
                .active
                .as_ref()
                .unwrap()
                .assets
                .is_empty()
        );
        let mut opentoonz_action_requested = None;
        let mut vectorize_action_requested = None;
        let mut vectorize_svg_offer = None;
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(380.0, 520.0));
        let drop_pos = egui::pos2(190.0, 260.0);

        let hover_output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                hovered_files: vec![egui::HoveredFile {
                    path: Some(std::path::PathBuf::from("C:/fixture/photo.png")),
                    ..Default::default()
                }],
                events: vec![egui::Event::PointerMoved(drop_pos)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    composition_assets_panel_ui(
                        ui,
                        ctx,
                        &mut workspace.composition,
                        "test-non-empty-drop-list",
                        true,
                        &mut opentoonz_action_requested,
                        &mut vectorize_action_requested,
                        &mut vectorize_svg_offer,
                    );
                });
            },
        );
        let mut saw_overlay_text = false;
        for shape in &hover_output.shapes {
            if let egui::epaint::Shape::Text(text) = &shape.shape
                && text.galley.text() == "Relâcher pour importer dans les sources"
            {
                saw_overlay_text = true;
            }
        }
        assert!(
            saw_overlay_text,
            "le survol d’un fichier sur SOURCES DU PROJET déjà rempli doit afficher l’overlay de dépôt"
        );

        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                dropped_files: vec![
                    egui::DroppedFile {
                        path: Some(std::path::PathBuf::from("C:/fixture/photo.png")),
                        ..Default::default()
                    },
                    egui::DroppedFile {
                        path: Some(std::path::PathBuf::from("C:/fixture/music.mp3")),
                        ..Default::default()
                    },
                ],
                events: vec![egui::Event::PointerMoved(drop_pos)],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    composition_assets_panel_ui(
                        ui,
                        ctx,
                        &mut workspace.composition,
                        "test-non-empty-drop-list",
                        true,
                        &mut opentoonz_action_requested,
                        &mut vectorize_action_requested,
                        &mut vectorize_svg_offer,
                    );
                });
            },
        );
        assert!(
            workspace.composition.media_import_pending(),
            "le dépôt sur SOURCES DU PROJET non vide doit lancer l’import"
        );
    }

    #[test]
    fn text_inspector_header_does_not_overlap_body_and_switches_tabs() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project", "Test Inspecteur");
        composition.tracks.push(CompositionTrack {
            track_id: "track-text".into(),
            name: "Texte 1".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "clip-1".into(),
                track_id: "track-text".into(),
                start_us: 0,
                duration_us: 2_000_000,
                text: "Votre texte".into(),
                font_size_px: 72.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: true,
                box_style: None,
            });
        workspace.composition.active = Some(composition);
        workspace.composition.selected_clip_id = Some("clip-1".into());
        let mut editor_ui = EditingStudioUiState::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 760.0));

        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    inspector_panel(ui, ctx, &mut workspace, &mut editor_ui, "Projet", true);
                });
            },
        );

        let mut textes = Vec::new();
        fn gather(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    out.push((text.galley.text().to_owned(), text.visual_bounding_rect()));
                }
                egui::Shape::Vec(children) => {
                    for child in children {
                        gather(child, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            gather(&clipped.shape, &mut textes);
        }

        let tab_text = textes
            .iter()
            .find(|(text, _)| text == "Texte")
            .expect("onglet Texte visible")
            .1;
        let anim_tab = textes
            .iter()
            .find(|(text, _)| text == "Animation")
            .expect("onglet Animation visible")
            .1;
        let basique = textes
            .iter()
            .find(|(text, _)| text == "Basique")
            .expect("sous-onglet Basique visible")
            .1;
        // L'en-tête mesure 36 pt depuis le bord du panneau : le sous-onglet
        // Basique doit démarrer nettement en dessous des onglets Texte/Animation.
        assert!(
            basique.top() > tab_text.bottom() + 12.0,
            "chevauchement détecté : basique.top()={} tab_text.bottom()={}",
            basique.top(),
            tab_text.bottom()
        );
        assert!(
            !textes.iter().any(|(text, _)| text == "ANIMATION"),
            "la section images-clés ne doit pas être dupliquée sous l'onglet Texte"
        );
        let police_label = textes
            .iter()
            .find(|(text, _)| text == "Police")
            .expect("libellé Police visible")
            .1;
        let align_label = textes
            .iter()
            .find(|(text, _)| text == "Alignement")
            .expect("libellé Alignement visible")
            .1;
        let hex_label = textes
            .iter()
            .find(|(text, _)| text == "#FFFFFF")
            .expect("valeur hex visible")
            .1;
        assert!(
            (police_label.left() - align_label.left()).abs() < 1.0,
            "les libellés doivent être alignés à gauche : Police={} Alignement={}",
            police_label.left(),
            align_label.left()
        );
        assert!(
            hex_label.left() > align_label.right(),
            "la colonne des contrôles doit démarrer après le plus long libellé : hex={} align_right={}",
            hex_label.left(),
            align_label.right()
        );

        // Cliquer sur l'onglet Animation bascule réellement vers Recettes / Images-clés.
        let mut switched = Vec::new();
        for pressed in [true, false] {
            let next = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events: vec![
                        egui::Event::PointerMoved(anim_tab.center()),
                        egui::Event::PointerButton {
                            pos: anim_tab.center(),
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        inspector_panel(ui, ctx, &mut workspace, &mut editor_ui, "Projet", true);
                    });
                },
            );
            switched.clear();
            for clipped in &next.shapes {
                gather(&clipped.shape, &mut switched);
            }
        }
        assert!(switched.iter().any(|(text, _)| text == "Recettes"));
        assert!(switched.iter().any(|(text, _)| text == "Images-clés"));
    }
}
