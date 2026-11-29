use super::super::app_state::{
    EditingStudioUiState, ScriptPassageTimelineDragState, ScriptVisualTimelineDragMode,
    ScriptVisualTimelineDragState,
};
use super::super::editing_studio_composition_ui::{
    TimelineClip, TimelineClipKind, TimelineClipMedia, clip_context_menu,
    timeline_clip_drag_mode, timeline_track_layout,
};
use super::super::editing_studio_theme::{
    CANVAS, CLIP_AUDIO_HEAD, CLIP_IMAGE_BODY, CLIP_IMAGE_HEAD, CLIP_SEQUENCER_BODY,
    CLIP_SEQUENCER_HEAD, CLIP_TEXT_HEAD, CLIP_VIDEO_BODY, CLIP_VIDEO_HEAD, GRID, STATUS_ACCENT_BG,
    WORK_AREA_ACCENT, track_hidden_clip_tint, track_hidden_row_tint,
};
use super::super::editing_studio_timeline_cursor::{
    TimelineClipHitTest, TimelineCursorContext, TimelineHoverZone, paint_clip_trim_feedback,
    paint_drag_delta_badge, paint_ruler_scrub_indicator, resolve_clip_cursor,
};
use super::egui;
use super::timeline;
use super::timeline_headers::{self, MONTAGE_TRACK_HEIGHT, ScriptVisualsRowHeights};
use super::{
    ACCENT, CLIP_AUDIO_BODY, CLIP_TEXT_BODY, ROW_SELECTED, SEPARATOR, STATUS_SUCCESS,
    STATUS_WARNING_BG, ScriptVisualsUiState, TEXT, TEXT_MUTED, TIMELINE_HIGHLIGHT_BG,
    TIMELINE_HIGHLIGHT_TEXT, WARNING,
};
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionTrack, ScriptVisualDocument, ScriptVisualPlacement,
    ScriptVisualPlacementReviewState, TimelineDragMode, Workspace as StudioWorkspace,
};

const MIN_SCALE: f32 = 0.01;
const MAX_SCALE: f32 = 360.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_timeline_tracks(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    row_heights: ScriptVisualsRowHeights,
    state: &mut ScriptVisualsUiState,
    editor_ui: &mut EditingStudioUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    available_rows_height: f32,
    project_title: &str,
) {
    let mut scale = state.timeline_pixels_per_second.clamp(MIN_SCALE, MAX_SCALE);
    state.timeline_pixels_per_second = scale;
    let composition_duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, crate::editing_studio::Composition::duration_us);
    let end_us = timeline::timeline_end_us(document)
        .max(composition_duration_us)
        .max(10_000_000);

    // Gestes molette alignés sur Montage vidéo, Texte et Audio :
    // - Ctrl + molette / Maj + molette / pinch : zoom ancré sous le pointeur.
    // - Shift/Alt ou scroll horizontal : défilement horizontal.
    if ui.rect_contains_pointer(rect) {
        let (scroll, zoom_modifier, pointer, zoom_delta) = ctx.input(|input| {
            (
                input.smooth_scroll_delta,
                input.modifiers.ctrl || input.modifiers.shift,
                input.pointer.hover_pos(),
                input.zoom_delta(),
            )
        });
        let pinch_gesture = (zoom_delta - 1.0).abs() > f32::EPSILON;
        let pointer_zoom = scroll != egui::Vec2::ZERO && zoom_modifier;
        if pointer_zoom || pinch_gesture {
            let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                scroll.y
            } else {
                scroll.x
            };
            let factor = if pinch_gesture {
                zoom_delta
            } else {
                (scroll_amount * 0.01).exp()
            };
            let pointer_x = pointer.map_or(rect.left(), |pos| pos.x.clamp(rect.left(), rect.right()));
            let pointer_offset_x = (pointer_x - rect.left()).max(0.0);
            let old_scale = scale;
            let anchor_seconds =
                (state.timeline_last_scroll_x + pointer_offset_x) as f64 / old_scale as f64;
            let next_scale = (old_scale * factor).clamp(MIN_SCALE, MAX_SCALE);
            if (next_scale - old_scale).abs() > f32::EPSILON {
                scale = next_scale;
                state.timeline_pixels_per_second = next_scale;
                state.timeline_scroll_offset_override = Some(
                    (anchor_seconds * next_scale as f64 - pointer_offset_x as f64).max(0.0) as f32,
                );
            }
            ctx.input_mut(|input| {
                input.smooth_scroll_delta = egui::Vec2::ZERO;
                input.raw_scroll_delta = egui::Vec2::ZERO;
            });
            ctx.request_repaint();
        }
    }

    let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
    let content_width = (plot_width + 20.0).max(rect.width());
    let ruler_h = timeline_headers::ruler_height();

    let mut scroll_area = egui::ScrollArea::horizontal()
        .id_salt("script-visuals-new-timeline")
        .min_scrolled_width(0.0)
        .auto_shrink([false, false]);
    if let Some(offset) = state.timeline_scroll_offset_override.take() {
        scroll_area = scroll_area.horizontal_scroll_offset(offset.max(0.0));
    }
    let scroll_output = scroll_area.show_viewport(ui, |ui, viewport| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.set_min_width(content_width);
        let (ruler_canvas, _) =
            ui.allocate_exact_size(egui::vec2(content_width, ruler_h), egui::Sense::hover());
        let visible_start_sec = (viewport.min.x.max(0.0) as f64) / scale as f64;
        let visible_end_sec = (viewport.max.x.max(viewport.min.x) as f64) / scale as f64;
        let visible_ruler = egui::Rect::from_min_max(
            egui::pos2(rect.left(), ruler_canvas.top()),
            egui::pos2(rect.right(), ruler_canvas.bottom()),
        );
        let full_canvas = egui::Rect::from_min_size(
            ruler_canvas.min,
            egui::vec2(content_width, ruler_h + available_rows_height.max(1.0)),
        );

        draw_ruler(
            ui,
            full_canvas,
            visible_ruler,
            scale,
            end_us,
            visible_start_sec,
            visible_end_sec,
            workspace,
            ctx,
        );

        // Toutes les pistes (préparation + montage) dans une liste verticale unifiée
        // synchronisée avec les en-têtes à gauche.
        let track_scroll = egui::ScrollArea::vertical()
            .id_salt("script-visuals-unified-track-rows")
            .max_height(available_rows_height.max(1.0))
            .vertical_scroll_offset(state.timeline_vertical_scroll)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.set_min_width(content_width);
                if row_heights.expanded {
                    draw_script_track(
                        ui,
                        content_width,
                        row_heights.script,
                        scale,
                        end_us,
                        document,
                        state,
                        workspace,
                        ctx,
                    );
                    draw_waveform_track(
                        ui,
                        content_width,
                        row_heights.waveform,
                        scale,
                        end_us,
                        visible_start_sec,
                        visible_end_sec,
                        document,
                        state,
                        editor_ui,
                        workspace,
                        ctx,
                        project_title,
                    );
                    draw_visuals_track(
                        ui,
                        content_width,
                        row_heights.visuals,
                        scale,
                        end_us,
                        document,
                        state,
                        workspace,
                        ctx,
                    );
                } else {
                    draw_collapsed_preparation_track(
                        ui,
                        content_width,
                        row_heights.collapsed_banner,
                        document,
                        state,
                    );
                }

                draw_active_composition_tracks(
                    ui,
                    ctx,
                    content_width,
                    scale,
                    end_us,
                    visible_start_sec,
                    visible_end_sec,
                    document,
                    state,
                    editor_ui,
                    workspace,
                    project_title,
                );
            });
        state.timeline_vertical_scroll = track_scroll.state.offset.y;

        draw_marker_guides(
            ui,
            full_canvas,
            rect,
            scale,
            visible_start_sec,
            visible_end_sec,
            workspace,
        );
        draw_playhead(
            ui,
            full_canvas,
            visible_ruler,
            scale,
            workspace.composition.playhead_us,
        );

        if let Some(pointer_pos) = ctx
            .input(|input| input.pointer.hover_pos())
            .filter(|pointer_pos| visible_ruler.contains(*pointer_pos))
        {
            let playhead_x = ruler_canvas.left()
                + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0
                    * scale as f64) as f32;
            if (pointer_pos.x - playhead_x).abs() > 6.0 {
                let time_seconds =
                    (pointer_pos.x - ruler_canvas.left()).max(0.0) as f64 / scale as f64;
                paint_ruler_scrub_indicator(
                    ui,
                    &ui.painter(),
                    visible_ruler,
                    full_canvas,
                    pointer_pos,
                    time_seconds,
                );
            }
        }

        let released =
            ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary));
        if released {
            state.dragging_candidate_id = None;
            state.timeline_drag = None;
            state.script_drag = None;
            state.timeline_drag_snapshot_pushed = false;
            if workspace.composition.timeline_drag_active() {
                workspace.composition.finish_timeline_drag();
            }
        }
    });
    state.timeline_last_scroll_x = scroll_output.state.offset.x.max(0.0);
}

#[allow(clippy::too_many_arguments)]
fn draw_ruler(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    visible_ruler: egui::Rect,
    scale: f32,
    end_us: i64,
    visible_start_sec: f64,
    visible_end_sec: f64,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let plot_left = canvas.left();
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |composition| {
            composition.fps_num as f64 / composition.fps_den.max(1) as f64
        });
    super::super::editing_studio_timeline_chassis::paint_unified_ruler_ticks(
        ui,
        ctx,
        visible_ruler,
        Some(canvas.bottom()),
        plot_left,
        scale as f64,
        visible_start_sec,
        visible_end_sec,
        fps,
    );
    if let Some(composition) = workspace.composition.active.as_ref() {
        let painter = ui.painter_at(visible_ruler);
        for marker in &composition.timeline_markers {
            let marker_seconds = marker.time_us.max(0) as f64 / 1_000_000.0;
            if marker_seconds < visible_start_sec - 1.0 || marker_seconds > visible_end_sec + 1.0 {
                continue;
            }
            let x = plot_left + (marker_seconds * scale as f64) as f32;
            if x < visible_ruler.left() - 6.0 || x > visible_ruler.right() + 6.0 {
                continue;
            }
            let color = if marker.label.starts_with("Révision") {
                WORK_AREA_ACCENT()
            } else {
                ACCENT()
            };
            let top = visible_ruler.bottom() - 10.0;
            let bottom = visible_ruler.bottom() - 1.0;
            painter.add(egui::Shape::convex_polygon(
                vec![
                    egui::pos2(x - 4.0, top),
                    egui::pos2(x + 4.0, top),
                    egui::pos2(x + 4.0, bottom - 3.0),
                    egui::pos2(x, bottom),
                    egui::pos2(x - 4.0, bottom - 3.0),
                ],
                color,
                egui::Stroke::NONE,
            ));
        }
    }
    let response = ui.interact(
        visible_ruler,
        egui::Id::new("script-visuals-timeline-ruler-playhead"),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer_pos) = response.hover_pos() {
        let playhead_x = plot_left
            + (workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
        let over_playhead = (pointer_pos.x - playhead_x).abs() <= 6.0;
        response.clone().on_hover_cursor(if response.dragged() {
            egui::CursorIcon::Grabbing
        } else if over_playhead {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::PointingHand
        });
    }
    if response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if (response.clicked() || response.dragged())
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        timeline::seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, plot_left, scale, end_us),
        );
    }
}

fn draw_marker_guides(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    viewport_rect: egui::Rect,
    scale: f32,
    visible_start_sec: f64,
    visible_end_sec: f64,
    workspace: &StudioWorkspace,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    if composition.timeline_markers.is_empty() {
        return;
    }
    let ruler_h = timeline_headers::ruler_height();
    let tracks_rect = egui::Rect::from_min_max(
        egui::pos2(viewport_rect.left(), canvas.top() + ruler_h),
        egui::pos2(viewport_rect.right(), canvas.bottom()),
    );
    let painter = ui.painter_at(tracks_rect);
    for marker in &composition.timeline_markers {
        let marker_seconds = marker.time_us.max(0) as f64 / 1_000_000.0;
        if marker_seconds < visible_start_sec - 1.0 || marker_seconds > visible_end_sec + 1.0 {
            continue;
        }
        let x = canvas.left() + (marker_seconds * scale as f64) as f32;
        if x < tracks_rect.left() - 2.0 || x > tracks_rect.right() + 2.0 {
            continue;
        }
        let color = if marker.label.starts_with("Révision") {
            WORK_AREA_ACCENT()
        } else {
            ACCENT()
        };
        painter.line_segment(
            [
                egui::pos2(x, tracks_rect.top()),
                egui::pos2(x, tracks_rect.bottom()),
            ],
            egui::Stroke::new(1.0, color.gamma_multiply(0.45)),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_script_track(
    ui: &mut egui::Ui,
    content_width: f32,
    row_height: f32,
    scale: f32,
    end_us: i64,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let (row, row_resp) =
        ui.allocate_exact_size(egui::vec2(content_width, row_height), egui::Sense::click());
    let painter = ui.painter_at(row);
    painter.rect_filled(row, egui::CornerRadius::ZERO, CANVAS());
    if !state.script_track_visible {
        painter.rect_filled(row, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );

    let clip_h = (row_height - 8.0).max(12.0);
    let passages_snapshot: Vec<_> = document
        .passages
        .iter()
        .enumerate()
        .filter_map(|(index, passage)| {
            let (start, end) = (passage.start_us?, passage.end_us?);
            Some((index, passage.clone(), start, end))
        })
        .collect();

    let mut any_passage_interacted = false;
    for (index, passage, start, end) in passages_snapshot {
        let segment = time_rect(row, scale, start, end, row.top() + 4.0, clip_h);
        let playhead_us = workspace.composition.playhead_us;
        let is_active = playhead_us >= start && playhead_us < end;
        let selected = state.selected_passage_id.as_deref() == Some(passage.passage_id.as_str());
        let color = if selected {
            ROW_SELECTED()
        } else if is_active {
            STATUS_WARNING_BG()
        } else if index % 2 == 0 {
            CLIP_AUDIO_BODY()
        } else {
            CLIP_TEXT_BODY()
        };
        painter.rect_filled(segment, 3.0, color);
        painter.rect_stroke(
            segment,
            3.0,
            egui::Stroke::new(
                if selected { 1.8 } else { 1.0 },
                if selected { ACCENT() } else { SEPARATOR() },
            ),
            egui::StrokeKind::Inside,
        );
        if !state.script_track_visible {
            painter.rect_filled(segment, 3.0, track_hidden_clip_tint());
        }
        painter.text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            super::fit_timeline_label(
                &painter,
                &passage.text,
                segment.width() - 10.0,
                egui::FontId::proportional(10.0),
                if is_active {
                    TIMELINE_HIGHLIGHT_TEXT()
                } else {
                    TEXT()
                },
            ),
            egui::FontId::proportional(10.0),
            if is_active {
                TIMELINE_HIGHLIGHT_TEXT()
            } else {
                TEXT()
            },
        );
        if let Some(cue) = passage.word_cues.iter().find(|cue| {
            cue.start_us.zip(cue.end_us).is_some_and(|(cs, ce)| {
                workspace.composition.playhead_us >= cs && workspace.composition.playhead_us < ce
            })
        }) && let (Some(cs), Some(ce)) = (cue.start_us, cue.end_us)
        {
            let cue_rect = time_rect(row, scale, cs, ce, segment.top(), segment.height());
            painter.rect_filled(cue_rect.shrink(1.0), 2.0, TIMELINE_HIGHLIGHT_BG());
            painter.rect_stroke(
                cue_rect,
                2.0,
                egui::Stroke::new(1.0, WARNING()),
                egui::StrokeKind::Inside,
            );
        }
        let response = ui
            .interact(
                segment,
                egui::Id::new(("script-visuals-passage-block", &passage.passage_id)),
                if state.script_track_locked {
                    egui::Sense::click()
                } else {
                    egui::Sense::click_and_drag()
                },
            )
            .on_hover_text(format!(
                "{}\n{}\nGlisser pour déplacer · les bords pour rogner",
                passage.text,
                format_time_range(start, end)
            ));
        let (cursor, hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect: segment,
            pointer_pos: response.hover_pos(),
            handle_max_width: 8.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: state.script_track_locked,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        response.clone().on_hover_cursor(cursor);
        if response.hovered() {
            paint_clip_trim_feedback(&painter, segment, hover_zone, ACCENT());
        }
        if response.clicked() {
            any_passage_interacted = true;
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
        if !state.script_track_locked && response.drag_started() {
            any_passage_interacted = true;
            let press_origin = ctx
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
                clip_rect: segment,
                pointer_pos: press_origin,
                handle_max_width: 8.0,
                can_trim_start: true,
                can_trim_end: true,
                is_locked: false,
                is_read_only: false,
                context: TimelineCursorContext::Normal,
            });
            let mode = match zone {
                TimelineHoverZone::TrimStart => ScriptVisualTimelineDragMode::TrimStart,
                TimelineHoverZone::TrimEnd => ScriptVisualTimelineDragMode::TrimEnd,
                _ => ScriptVisualTimelineDragMode::Move,
            };
            state.script_drag = Some(ScriptPassageTimelineDragState {
                passage_id: passage.passage_id.clone(),
                original_start_us: start,
                original_end_us: end,
                mode,
            });
            state.timeline_drag_snapshot_pushed = false;
            state.selected_passage_id = Some(passage.passage_id.clone());
        }
        if !state.script_track_locked
            && response.dragged()
            && let Some(drag) = state
                .script_drag
                .as_ref()
                .filter(|d| d.passage_id == passage.passage_id)
                .cloned()
        {
            any_passage_interacted = true;
            ctx.set_cursor_icon(match drag.mode {
                ScriptVisualTimelineDragMode::Move => egui::CursorIcon::Grabbing,
                ScriptVisualTimelineDragMode::TrimStart
                | ScriptVisualTimelineDragMode::TrimEnd => egui::CursorIcon::ResizeHorizontal,
            });
            if let (Some(pointer_pos), Some(delta)) =
                (response.interact_pointer_pos(), response.total_drag_delta())
            {
                paint_drag_delta_badge(
                    &ui.painter(),
                    pointer_pos,
                    delta.x as f64 / scale.max(0.01) as f64,
                    false,
                );
            }
            if let Some(total) = response.total_drag_delta() {
                let delta_us = (total.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                timeline::apply_passage_drag(
                    document,
                    state,
                    &drag,
                    delta_us,
                    scale,
                    workspace.composition.playhead_us,
                );
            }
        }
    }
    if let Some(voice) = &document.voice_reference {
        let stripe = time_rect(row, scale, voice.start_us, voice.end_us, row.bottom() - 5.0, 3.0);
        painter.rect_filled(stripe, 1.5, STATUS_SUCCESS().gamma_multiply(0.75));
    }
    if !any_passage_interacted
        && row_resp.clicked()
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        timeline::seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, row.left(), scale, end_us),
        );
    }
}

fn draw_collapsed_preparation_track(
    ui: &mut egui::Ui,
    content_width: f32,
    row_height: f32,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
) {
    let (row, resp) =
        ui.allocate_exact_size(egui::vec2(content_width, row_height), egui::Sense::click());
    let painter = ui.painter_at(row);
    painter.rect_filled(row, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );
    let hint = if document.passages.is_empty() && document.placements.is_empty() {
        "Chronologie libre (aucun script ni audio imposé) · cliquer sur Déplier pour ouvrir la préparation"
    } else {
        "Préparation repliée · cliquer sur Déplier pour afficher Script, Voix et Visuels · Recherche"
    };
    painter.text(
        egui::pos2(row.left() + 14.0, row.center().y),
        egui::Align2::LEFT_CENTER,
        hint,
        egui::FontId::proportional(10.0),
        TEXT_MUTED(),
    );
    if resp.clicked() {
        state.preparation_drawer_override = Some(true);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_waveform_track(
    ui: &mut egui::Ui,
    content_width: f32,
    row_height: f32,
    scale: f32,
    end_us: i64,
    visible_start_sec: f64,
    visible_end_sec: f64,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    editor_ui: &mut EditingStudioUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
    project_title: &str,
) {
    let (row, row_resp) =
        ui.allocate_exact_size(egui::vec2(content_width, row_height), egui::Sense::click());
    let backing_track = timeline_headers::voice_backing_track(workspace);
    let track_muted = backing_track
        .as_ref()
        .map_or(state.voice_track_muted, |t| t.muted || state.voice_track_muted);
    let painter = ui.painter_at(row);
    painter.rect_filled(row, egui::CornerRadius::ZERO, CANVAS());
    if track_muted {
        painter.rect_filled(row, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );

    let mut drawn_any_audio = false;
    let mut interacted_clip = false;
    if let Some(composition) = workspace.composition.active.clone() {
        let track_layout = timeline_track_layout(&composition);
        let mut clips: Vec<_> = composition
            .audio_clips
            .iter()
            .filter(|clip| !composition.clip_is_disabled(&clip.clip_id))
            .cloned()
            .collect();
        let has_voiceover = clips
            .iter()
            .any(|clip| clip.kind == AudioClipKind::Voiceover);
        if has_voiceover {
            clips.retain(|clip| clip.kind == AudioClipKind::Voiceover);
        }
        let clip_h = (row_height - 8.0).max(12.0);
        for clip in clips {
            drawn_any_audio = true;
            let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
            let clip_rect = time_rect(row, scale, clip.start_us, clip_end_us, row.top() + 4.0, clip_h);
            let selected = workspace.composition.is_clip_selected(&clip.clip_id);
            let track_locked = state.voice_track_locked
                || composition.track_is_locked(&clip.track_id)
                || workspace.composition.read_only();
            painter.rect_filled(
                clip_rect,
                3.0,
                if selected {
                    ACCENT().gamma_multiply(0.35)
                } else {
                    CLIP_AUDIO_BODY().gamma_multiply(0.75)
                },
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    clip_rect.left_top(),
                    egui::pos2(clip_rect.right(), (clip_rect.top() + 3.0).min(clip_rect.bottom())),
                ),
                egui::CornerRadius::ZERO,
                CLIP_AUDIO_HEAD(),
            );
            painter.rect_stroke(
                clip_rect,
                3.0,
                egui::Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        ACCENT()
                    } else {
                        WARNING().gamma_multiply(0.55)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            if let Some(asset) = composition.asset(&clip.asset_id) {
                workspace.composition.request_peak_profile(
                    &clip.asset_id,
                    &asset.path,
                    asset.duration_us.max(clip.duration_us),
                    ctx,
                );
            }
            if let Some(profile) = workspace.composition.peak_profile(&clip.asset_id)
                && !profile.peaks.is_empty()
                && clip_rect.width() >= 4.0
            {
                let step = 3.0_f32;
                let mut x = clip_rect.left() + 1.0;
                let max_x = clip_rect.right() - 1.0;
                let center_y = clip_rect.center().y;
                let half_h = (clip_rect.height() * 0.40).max(2.0);
                let clip_w = clip_rect.width().max(1.0);
                while x < max_x {
                    let frac = ((x - clip_rect.left()) / clip_w).clamp(0.0, 1.0);
                    let idx = ((frac * (profile.peaks.len() - 1) as f32).round() as usize)
                        .min(profile.peaks.len() - 1);
                    let amp = (profile.peaks[idx].clamp(0.08, 1.0)) * half_h;
                    painter.line_segment(
                        [egui::pos2(x, center_y - amp), egui::pos2(x, center_y + amp)],
                        egui::Stroke::new(1.0, STATUS_SUCCESS()),
                    );
                    x += step;
                }
            }
            let asset = composition.asset(&clip.asset_id);
            let title = asset.map_or_else(|| "Voix".to_owned(), |a| a.name.clone());
            let row_idx = track_layout
                .iter()
                .position(|t| t.track_id == clip.track_id)
                .unwrap_or(0);
            let timeline_clip = TimelineClip {
                id: clip.clip_id.clone(),
                label: title.clone(),
                kind_label: if clip.kind == AudioClipKind::Voiceover {
                    "VOIX"
                } else {
                    "AUDIO"
                },
                start_us: clip.start_us,
                duration_us: clip.duration_us,
                row: row_idx,
                fill: CLIP_AUDIO_BODY(),
                kind: TimelineClipKind::Audio,
                disabled: false,
                effect_count: 0,
                variation_labels: Vec::new(),
                media: asset.map(|a| TimelineClipMedia::Audio {
                    asset_id: a.asset_id.clone(),
                    waveform_path: a.waveform_path.clone(),
                    is_candidate: clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status
                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                    }),
                }),
            };

            let response = ui
                .interact(
                    clip_rect,
                    egui::Id::new(("script-visuals-waveform-clip", &clip.clip_id)),
                    if track_locked {
                        egui::Sense::click()
                    } else {
                        egui::Sense::click_and_drag()
                    },
                )
                .on_hover_text(format!(
                    "Audio · {title}\n{}\nGlisser pour déplacer · les bords pour rogner · clic droit pour les actions",
                    format_time_range(clip.start_us, clip_end_us)
                ));
            clip_context_menu::attach(
                project_title,
                ctx,
                &response,
                workspace,
                editor_ui,
                &timeline_clip,
                &track_layout,
                0.0,
                row.left(),
                scale as f64,
                false,
                &mut interacted_clip,
            );
            let clip_start_sec = clip.start_us as f64 / 1_000_000.0;
            let clip_end_sec = clip_end_us as f64 / 1_000_000.0;
            let (cursor, hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
                clip_rect,
                pointer_pos: response.hover_pos(),
                handle_max_width: 8.0,
                can_trim_start: clip_start_sec >= visible_start_sec,
                can_trim_end: clip_end_sec <= visible_end_sec,
                is_locked: track_locked,
                is_read_only: workspace.composition.read_only(),
                context: TimelineCursorContext::Normal,
            });
            response.clone().on_hover_cursor(cursor);
            if response.hovered() || response.dragged() {
                paint_clip_trim_feedback(&painter, clip_rect, hover_zone, ACCENT());
            }
            if response.clicked() {
                interacted_clip = true;
                state.selected_placement_id = None;
                workspace.composition.select_track(&clip.track_id);
                let additive = ui.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift);
                if additive {
                    workspace.composition.toggle_clip_selection(&clip.clip_id);
                } else {
                    workspace.composition.select_timeline_clip(&clip.clip_id);
                }
                if let Some(pointer) = response.interact_pointer_pos() {
                    timeline::seek_playhead(
                        workspace,
                        pointer_to_time_us(pointer.x, row.left(), scale, end_us),
                    );
                }
            }
            if !track_locked && response.drag_started() {
                interacted_clip = true;
                state.selected_placement_id = None;
                let press_origin = ctx
                    .input(|input| input.pointer.press_origin())
                    .or_else(|| response.interact_pointer_pos());
                let mode = timeline_clip_drag_mode(
                    press_origin,
                    clip_rect,
                    clip_start_sec,
                    clip_end_sec,
                    visible_start_sec,
                    visible_end_sec,
                );
                workspace.composition.select_track(&clip.track_id);
                workspace.composition.select_timeline_clip(&clip.clip_id);
                workspace.composition.begin_timeline_drag(&clip.clip_id, mode);
            }
            if !track_locked
                && (response.dragged() || response.drag_stopped())
                && workspace.composition.timeline_drag_clip_id() == Some(clip.clip_id.as_str())
                && let Some(total_delta) = response.total_drag_delta()
            {
                interacted_clip = true;
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                if let Some(pointer_pos) = response.interact_pointer_pos() {
                    paint_drag_delta_badge(
                        &ui.painter(),
                        pointer_pos,
                        total_delta.x as f64 / scale.max(0.01) as f64,
                        workspace.composition.timeline_drag_rejected(),
                    );
                }
                let delta_us = (total_delta.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                let snap_tolerance_us = (8_000_000.0 / scale.max(0.1)).round() as i64;
                let playhead_us = workspace.composition.playhead_us;
                workspace.composition.update_timeline_drag_with_snap(
                    delta_us,
                    None,
                    state.timeline_snapping,
                    snap_tolerance_us,
                    playhead_us,
                );
                if response.drag_stopped() {
                    workspace.composition.finish_timeline_drag();
                }
                ctx.request_repaint();
            }
        }
    }

    if !drawn_any_audio {
        if let Some(voice) = &document.voice_reference {
            let voice_rect = time_rect(
                row,
                scale,
                voice.start_us,
                voice.end_us,
                row.top() + 4.0,
                (row_height - 8.0).max(12.0),
            );
            painter.rect_filled(voice_rect, 3.0, CLIP_AUDIO_BODY().gamma_multiply(0.45));
            painter.rect_stroke(
                voice_rect,
                3.0,
                egui::Stroke::new(1.0, WARNING().gamma_multiply(0.45)),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.text(
                egui::pos2(row.left() + 12.0, row.center().y),
                egui::Align2::LEFT_CENTER,
                "Aucun audio sur cette chronologie",
                egui::FontId::proportional(9.5),
                TEXT_MUTED(),
            );
        }
    }

    if !interacted_clip
        && row_resp.clicked()
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        if let Some(track) = backing_track.as_ref() {
            workspace.composition.select_track(&track.track_id);
        }
        timeline::seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, row.left(), scale, end_us),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_visuals_track(
    ui: &mut egui::Ui,
    content_width: f32,
    row_height: f32,
    scale: f32,
    end_us: i64,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let (row, row_resp) =
        ui.allocate_exact_size(egui::vec2(content_width, row_height), egui::Sense::click());
    let painter = ui.painter_at(row);
    painter.rect_filled(row, egui::CornerRadius::ZERO, CANVAS());
    if !state.research_track_visible {
        painter.rect_filled(row, egui::CornerRadius::ZERO, track_hidden_row_tint());
    }
    painter.line_segment(
        [row.left_bottom(), row.right_bottom()],
        egui::Stroke::new(1.0, GRID()),
    );

    let active_placements: Vec<ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|p| p.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect();
    let passages = document.passages.clone();
    let clip_h = (row_height - 8.0).max(14.0);
    let mut interacted_any = false;
    for passage in &passages {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        if active_placements
            .iter()
            .any(|pl| pl.passage_ids.contains(&passage.passage_id))
        {
            continue;
        }
        let target = time_rect(row, scale, start, end, row.top() + 4.0, clip_h);
        timeline::hatch_rect(&painter, target, egui::Color32::from_rgb(122, 134, 151));
        painter.text(
            target.center(),
            egui::Align2::CENTER_CENTER,
            "À illustrer · déposer",
            egui::FontId::proportional(9.0),
            TEXT_MUTED(),
        );
        let response = ui.interact(
            target,
            egui::Id::new(("drop", &passage.passage_id)),
            egui::Sense::click(),
        );
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            interacted_any = true;
            state.selected_passage_id = Some(passage.passage_id.clone());
            timeline::seek_playhead(workspace, start);
        }
        if !state.research_track_locked
            && state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| target.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::add_candidate_to_passage(
                    document,
                    state,
                    &cid,
                    &passage.passage_id,
                    start,
                    end,
                    workspace,
                );
            }
        }
    }

    if passages.is_empty() && document.placements.is_empty() {
        painter.text(
            egui::pos2(row.left() + 14.0, row.center().y),
            egui::Align2::LEFT_CENTER,
            "Glisser un média ici ou directement sur une piste du montage",
            egui::FontId::proportional(9.5),
            TEXT_MUTED(),
        );
    }
    if !state.research_track_locked
        && let Some(cid) = state.dragging_candidate_id.clone()
        && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
        && let Some(pointer) = ctx.input(|i| i.pointer.interact_pos())
        && row.contains(pointer)
        && !active_placements.iter().any(|pl| {
            time_rect(row, scale, pl.start_us, pl.end_us, row.top() + 4.0, clip_h).contains(pointer)
        })
    {
        let drop_us = pointer_to_time_us(pointer.x, row.left(), scale, i64::MAX);
        timeline::add_candidate_free(document, state, &cid, drop_us, workspace);
    }

    let placements: Vec<ScriptVisualPlacement> = document
        .placements
        .iter()
        .filter(|p| p.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect();
    let mut split_target_id: Option<String> = None;
    let mut delete_target_id: Option<String> = None;
    let mut place_target_candidate: Option<(String, i64)> = None;
    for placement in placements {
        let segment = time_rect(
            row,
            scale,
            placement.start_us,
            placement.end_us,
            row.top() + 4.0,
            clip_h,
        );
        let selected =
            state.selected_placement_id.as_deref() == Some(placement.placement_id.as_str());
        let active = workspace.composition.playhead_us >= placement.start_us
            && workspace.composition.playhead_us < placement.end_us;
        let color = if selected {
            ACCENT()
        } else if active {
            STATUS_WARNING_BG()
        } else {
            CLIP_AUDIO_BODY()
        };
        painter.rect_filled(segment, 3.0, color);
        if let Some(candidate) = document.candidate(&placement.candidate_id) {
            let key = super::gallery::preview_key(candidate);
            let texture = state.gallery.thumbnail(&key);
            if texture.is_none()
                && matches!(
                    candidate.kind,
                    crate::editing_studio::VisualCandidateKind::Image
                        | crate::editing_studio::VisualCandidateKind::Video
                )
                && !candidate.media_path.is_empty()
            {
                state.gallery.queue_preview(
                    key,
                    candidate.kind,
                    &state.project_id,
                    state
                        .external_revision_generation
                        .wrapping_add(state.candidate_import_generation),
                );
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            if let Some(texture) = texture {
                painter.image(
                    texture.id(),
                    segment.shrink(2.0),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(
                    segment.center(),
                    egui::Align2::CENTER_CENTER,
                    &candidate.title,
                    egui::FontId::proportional(9.0),
                    if selected {
                        super::ON_ACCENT()
                    } else if active {
                        TIMELINE_HIGHLIGHT_TEXT()
                    } else {
                        TEXT()
                    },
                );
            }
        }
        if !state.research_track_visible {
            painter.rect_filled(segment, 3.0, track_hidden_clip_tint());
        }
        let transferred_to_active = workspace
            .composition
            .active
            .as_ref()
            .is_some_and(|active_comp| {
                state.transfer_receipts.values().any(|receipt| {
                    receipt.placement_id == placement.placement_id
                        && receipt.composition_id == active_comp.composition_id
                })
            });
        if transferred_to_active {
            painter.rect_stroke(
                segment,
                3.0,
                egui::Stroke::new(1.5, STATUS_SUCCESS()),
                egui::StrokeKind::Inside,
            );
            painter.text(
                egui::pos2(segment.right() - 9.0, segment.top() + 8.0),
                egui::Align2::CENTER_CENTER,
                "✓",
                egui::FontId::proportional(9.0),
                STATUS_SUCCESS(),
            );
        } else if placement.review_state == ScriptVisualPlacementReviewState::Proposed
            || placement.timing_needs_review
        {
            painter.rect_stroke(
                segment,
                3.0,
                egui::Stroke::new(1.0, WARNING()),
                egui::StrokeKind::Inside,
            );
        }
        for x in [segment.left() + 4.0, segment.right() - 4.0] {
            painter.line_segment(
                [
                    egui::pos2(x, segment.top() + 6.0),
                    egui::pos2(x, segment.bottom() - 6.0),
                ],
                egui::Stroke::new(2.0, egui::Color32::WHITE),
            );
        }
        let candidate_title = document
            .candidate(&placement.candidate_id)
            .map_or("Visuel", |c| c.title.as_str());
        let response = ui
            .interact(
                segment,
                egui::Id::new(("placement", &placement.placement_id)),
                if state.research_track_locked {
                    egui::Sense::click()
                } else {
                    egui::Sense::click_and_drag()
                },
            )
            .on_hover_text(format!(
                "{}\n{}",
                candidate_title,
                format_time_range(placement.start_us, placement.end_us)
            ));
        let (cursor, hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
            clip_rect: segment,
            pointer_pos: response.hover_pos(),
            handle_max_width: 10.0,
            can_trim_start: true,
            can_trim_end: true,
            is_locked: state.research_track_locked,
            is_read_only: false,
            context: TimelineCursorContext::Normal,
        });
        response.clone().on_hover_cursor(cursor);
        if response.hovered() {
            paint_clip_trim_feedback(&painter, segment, hover_zone, ACCENT());
        }
        if response.clicked() {
            interacted_any = true;
            workspace.composition.clear_clip_selection();
            state.selected_placement_id = Some(placement.placement_id.clone());
            if let Some(c) = document.candidate(&placement.candidate_id) {
                state.selected_candidate_id = Some(c.candidate_id.clone());
            }
            timeline::seek_playhead(workspace, placement.start_us);
        }
        if response.secondary_clicked() {
            interacted_any = true;
            workspace.composition.clear_clip_selection();
            state.selected_placement_id = Some(placement.placement_id.clone());
        }
        let can_split_here = !state.research_track_locked
            && workspace.composition.playhead_us > placement.start_us
            && workspace.composition.playhead_us < placement.end_us;
        let _ = response.clone().context_menu(|menu| {
            menu.set_min_width(220.0);
            if menu
                .add_enabled(can_split_here, egui::Button::new("Couper au curseur (Ctrl+B)"))
                .clicked()
            {
                split_target_id = Some(placement.placement_id.clone());
                menu.close();
            }
            if workspace.composition.active.is_some()
                && menu
                    .button("Placer sur la piste sélectionnée du montage")
                    .clicked()
            {
                place_target_candidate =
                    Some((placement.candidate_id.clone(), placement.start_us));
                menu.close();
            }
            menu.separator();
            if menu
                .add_enabled(!state.research_track_locked, egui::Button::new("Supprimer (Suppr)"))
                .clicked()
            {
                delete_target_id = Some(placement.placement_id.clone());
                menu.close();
            }
        });
        if !state.research_track_locked && response.drag_started() {
            interacted_any = true;
            workspace.composition.clear_clip_selection();
            let press_origin = ctx
                .input(|input| input.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos());
            let (_, zone) = resolve_clip_cursor(TimelineClipHitTest {
                clip_rect: segment,
                pointer_pos: press_origin,
                handle_max_width: 10.0,
                can_trim_start: true,
                can_trim_end: true,
                is_locked: false,
                is_read_only: false,
                context: TimelineCursorContext::Normal,
            });
            let mode = match zone {
                TimelineHoverZone::TrimStart => ScriptVisualTimelineDragMode::TrimStart,
                TimelineHoverZone::TrimEnd => ScriptVisualTimelineDragMode::TrimEnd,
                _ => ScriptVisualTimelineDragMode::Move,
            };
            state.timeline_drag = Some(ScriptVisualTimelineDragState {
                placement_id: placement.placement_id.clone(),
                original_start_us: placement.start_us,
                original_end_us: placement.end_us,
                original_source_in_us: placement.source_in_us,
                mode,
            });
            state.timeline_drag_snapshot_pushed = false;
            state.selected_placement_id = Some(placement.placement_id.clone());
        }
        if !state.research_track_locked
            && response.dragged()
            && let Some(drag) = state
                .timeline_drag
                .as_ref()
                .filter(|d| d.placement_id == placement.placement_id)
                .cloned()
        {
            interacted_any = true;
            ctx.set_cursor_icon(match drag.mode {
                ScriptVisualTimelineDragMode::Move => egui::CursorIcon::Grabbing,
                ScriptVisualTimelineDragMode::TrimStart
                | ScriptVisualTimelineDragMode::TrimEnd => egui::CursorIcon::ResizeHorizontal,
            });
            if let (Some(pointer_pos), Some(delta)) =
                (response.interact_pointer_pos(), response.total_drag_delta())
            {
                paint_drag_delta_badge(
                    &ui.painter(),
                    pointer_pos,
                    delta.x as f64 / scale.max(0.01) as f64,
                    false,
                );
            }
            if let Some(total) = response.total_drag_delta() {
                let delta_us = (total.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                timeline::apply_drag(
                    document,
                    state,
                    &drag,
                    delta_us,
                    scale,
                    workspace.composition.playhead_us,
                );
            }
        }
        if !state.research_track_locked
            && state.dragging_candidate_id.is_some()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| segment.contains(p))
        {
            if let Some(cid) = state.dragging_candidate_id.clone() {
                timeline::replace_placement_candidate(
                    document,
                    state,
                    &placement.placement_id,
                    &cid,
                );
            }
        }
    }

    if let Some(id) = split_target_id {
        state.selected_placement_id = Some(id);
        super::timeline_toolbar::split_selected_placement(
            document,
            state,
            workspace.composition.playhead_us.max(0),
        );
    }
    if let Some(id) = delete_target_id {
        state.selected_placement_id = Some(id);
        super::timeline_toolbar::delete_selected_placement(document, state);
    }
    if let Some((candidate_id, start_us)) = place_target_candidate
        && let Some(candidate) = super::ensure_candidate_in_document(document, state, &candidate_id)
    {
        let selected_track = workspace.composition.selected_track_id.clone();
        super::place_candidate_on_track_at(
            workspace,
            &candidate,
            document,
            selected_track.as_deref(),
            Some(start_us),
        );
        state.notice = Some(format!("Visuel '{}' placé sur la piste cible.", candidate.title));
    }

    if !interacted_any
        && row_resp.clicked()
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        timeline::seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, row.left(), scale, end_us),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_active_composition_tracks(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    content_width: f32,
    scale: f32,
    end_us: i64,
    visible_start_sec: f64,
    visible_end_sec: f64,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    editor_ui: &mut EditingStudioUiState,
    workspace: &mut StudioWorkspace,
    project_title: &str,
) {
    let Some(composition) = workspace.composition.active.clone() else {
        let (row, _) = ui.allocate_exact_size(
            egui::vec2(content_width, MONTAGE_TRACK_HEIGHT),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(row);
        painter.rect_filled(row, egui::CornerRadius::ZERO, CANVAS());
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, GRID()),
        );
        painter.text(
            egui::pos2(row.left() + 14.0, row.center().y),
            egui::Align2::LEFT_CENTER,
            "Aucune chronologie active",
            egui::FontId::proportional(10.0),
            TEXT_MUTED(),
        );
        return;
    };

    let track_layout = timeline_track_layout(&composition);
    let selected_track_id = workspace.composition.selected_track_id.clone();
    let composition_read_only = workspace.composition.read_only();
    let link_pending = workspace.composition.link_pending();
    let mut row_rects: Vec<(usize, &CompositionTrack, egui::Rect, egui::Response)> =
        Vec::with_capacity(track_layout.len());

    for (row_idx, track) in track_layout.iter().enumerate() {
        let (row, row_resp) = ui.allocate_exact_size(
            egui::vec2(content_width, MONTAGE_TRACK_HEIGHT),
            egui::Sense::click(),
        );
        let row_selected = selected_track_id.as_deref() == Some(track.track_id.as_str());
        let row_visible = composition.timeline_row_effective_visible(&track.track_id);
        let painter = ui.painter_at(row);
        painter.rect_filled(
            row,
            egui::CornerRadius::ZERO,
            if row_selected { ROW_SELECTED() } else { CANVAS() },
        );
        if !row_visible {
            painter.rect_filled(row, egui::CornerRadius::ZERO, track_hidden_row_tint());
        }
        painter.line_segment(
            [row.left_bottom(), row.right_bottom()],
            egui::Stroke::new(1.0, GRID()),
        );
        row_rects.push((row_idx, track, row, row_resp));
    }

    let pointer_pos_now = ctx.input(|input| input.pointer.hover_pos().or(input.pointer.interact_pos()));
    let hover_target_track_id = pointer_pos_now.and_then(|pos| {
        row_rects
            .iter()
            .find(|(_, _, rect, _)| rect.top() <= pos.y && pos.y <= rect.bottom())
            .map(|(_, track, _, _)| track.track_id.as_str())
    });

    let mut any_clip_interacted = false;
    let mut dropped_candidate: Option<(String, String, i64)> = None;
    let mut clicked_track: Option<(String, i64)> = None;

    for (row_idx, track, row, row_resp) in &row_rects {
        let row_visible = composition.timeline_row_effective_visible(&track.track_id);
        let clips = collect_track_timeline_clips(&composition, *row_idx, &track.track_id);
        let clip_h = (MONTAGE_TRACK_HEIGHT - 8.0).max(14.0);

        for timeline_clip in clips {
            let start_us = timeline_clip.start_us;
            let end_clip_us = start_us.saturating_add(timeline_clip.duration_us);
            let segment = time_rect(*row, scale, start_us, end_clip_us, row.top() + 4.0, clip_h);
            let selected = workspace.composition.is_clip_selected(&timeline_clip.id);
            let disabled = timeline_clip.disabled;
            let painter = ui.painter_at(*row);

            painter.rect_filled(
                segment,
                3.0,
                if selected {
                    timeline_clip.fill
                } else {
                    timeline_clip.fill
                },
            );
            let head_rect = egui::Rect::from_min_max(
                segment.left_top(),
                egui::pos2(segment.right(), (segment.top() + 3.0).min(segment.bottom())),
            );
            let head_fill = match timeline_clip.kind {
                TimelineClipKind::Video => CLIP_VIDEO_HEAD(),
                TimelineClipKind::Image => CLIP_IMAGE_HEAD(),
                TimelineClipKind::Text => CLIP_TEXT_HEAD(),
                TimelineClipKind::Audio => CLIP_AUDIO_HEAD(),
                TimelineClipKind::Quiz => ACCENT(),
                TimelineClipKind::Graphic | TimelineClipKind::Sequencer => CLIP_SEQUENCER_HEAD(),
            };
            painter.rect_filled(head_rect, egui::CornerRadius::ZERO, head_fill);

            if !row_visible {
                painter.rect_filled(segment, 3.0, track_hidden_clip_tint());
            }
            if disabled {
                painter.rect_filled(segment, 3.0, egui::Color32::from_black_alpha(150));
            }
            painter.rect_stroke(
                segment,
                3.0,
                egui::Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        ACCENT()
                    } else {
                        SEPARATOR()
                    },
                ),
                egui::StrokeKind::Inside,
            );
            if segment.width() >= 24.0 {
                let text_color = if row_visible && !disabled {
                    TEXT()
                } else {
                    TEXT_MUTED()
                };
                let full_label = format!("{} · {}", timeline_clip.kind_label, timeline_clip.label);
                let label = super::fit_timeline_label(
                    &painter,
                    &full_label,
                    segment.width() - 8.0,
                    egui::FontId::proportional(9.5),
                    text_color,
                );
                painter.text(
                    segment.center() + egui::vec2(0.0, 1.5),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(9.5),
                    text_color,
                );
            }
            if timeline_clip.effect_count > 0 && segment.width() >= 54.0 {
                let badge = egui::Rect::from_min_size(
                    egui::pos2(segment.right() - 36.0, segment.top() + 5.0),
                    egui::vec2(32.0, 13.0),
                );
                painter.rect_filled(badge, 2.0, STATUS_ACCENT_BG());
                painter.text(
                    badge.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("FX {}", timeline_clip.effect_count),
                    egui::FontId::proportional(8.0),
                    ACCENT(),
                );
            }

            let response_sense = if link_pending || track.locked || composition_read_only {
                egui::Sense::click()
            } else {
                egui::Sense::click_and_drag()
            };
            let response = ui
                .interact(
                    segment,
                    egui::Id::new(("script-visuals-active-comp-clip", &timeline_clip.id)),
                    response_sense,
                )
                .on_hover_text(format!(
                    "{} · {}\n{}\nGlisser pour déplacer (horizontalement ou vers une autre piste) · les bords pour rogner · clic droit pour les actions",
                    timeline_clip.kind_label,
                    timeline_clip.label,
                    format_time_range(start_us, end_clip_us)
                ));

            clip_context_menu::attach(
                project_title,
                ctx,
                &response,
                workspace,
                editor_ui,
                &timeline_clip,
                &track_layout,
                0.0,
                row.left(),
                scale as f64,
                false,
                &mut any_clip_interacted,
            );

            let clip_start_sec = start_us as f64 / 1_000_000.0;
            let clip_end_sec = end_clip_us as f64 / 1_000_000.0;
            let (mut cursor, mut hover_zone) = resolve_clip_cursor(TimelineClipHitTest {
                clip_rect: segment,
                pointer_pos: response.hover_pos(),
                handle_max_width: 8.0,
                can_trim_start: clip_start_sec >= visible_start_sec,
                can_trim_end: clip_end_sec <= visible_end_sec,
                is_locked: track.locked,
                is_read_only: composition_read_only,
                context: if link_pending {
                    TimelineCursorContext::LinkPending {
                        is_eligible_target: !track.locked && !composition_read_only,
                    }
                } else {
                    TimelineCursorContext::Normal
                },
            });
            let mut invalid_target = track.locked
                || composition_read_only
                || workspace.composition.timeline_drag_rejected();
            if response.dragged() {
                let target_locked = hover_target_track_id
                    .is_some_and(|tid| composition.track_is_locked(tid));
                invalid_target |= target_locked;
                if invalid_target {
                    cursor = egui::CursorIcon::NotAllowed;
                } else if let Some(mode) = ctx.data(|data| {
                    data.get_temp::<TimelineDragMode>(egui::Id::new((
                        "script-visuals-comp-drag-mode",
                        timeline_clip.id.as_str(),
                    )))
                }) {
                    let (drag_cursor, drag_zone) = match mode {
                        TimelineDragMode::Move => {
                            (egui::CursorIcon::Grabbing, TimelineHoverZone::Body)
                        }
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
            if response.dragged() {
                ctx.set_cursor_icon(cursor);
            }
            if response.hovered() || response.dragged() {
                paint_clip_trim_feedback(&painter, segment, hover_zone, ACCENT());
            }
            if response.dragged()
                && let Some(pointer_pos) = response.interact_pointer_pos()
                && let Some(delta) = response.total_drag_delta()
            {
                paint_drag_delta_badge(
                    &ui.painter(),
                    pointer_pos,
                    delta.x as f64 / scale.max(0.01) as f64,
                    invalid_target,
                );
            }

            if response.clicked() {
                any_clip_interacted = true;
                state.selected_placement_id = None;
                workspace.composition.select_track(&track.track_id);
                let additive =
                    ui.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.shift);
                if additive {
                    workspace.composition.toggle_clip_selection(&timeline_clip.id);
                } else {
                    workspace.composition.select_timeline_clip(&timeline_clip.id);
                }
                if let Some(pointer) = response.interact_pointer_pos() {
                    timeline::seek_playhead(
                        workspace,
                        pointer_to_time_us(pointer.x, row.left(), scale, end_us),
                    );
                }
            }

            let drag_mode_id = egui::Id::new((
                "script-visuals-comp-drag-mode",
                timeline_clip.id.as_str(),
            ));
            if !track.locked && !composition_read_only && response.drag_started() {
                any_clip_interacted = true;
                state.selected_placement_id = None;
                let press_origin = ctx
                    .input(|input| input.pointer.press_origin())
                    .or_else(|| response.interact_pointer_pos());
                let mode = timeline_clip_drag_mode(
                    press_origin,
                    segment,
                    clip_start_sec,
                    clip_end_sec,
                    visible_start_sec,
                    visible_end_sec,
                );
                ctx.data_mut(|data| data.insert_temp(drag_mode_id, mode));
                workspace.composition.select_track(&track.track_id);
                if !workspace.composition.is_clip_selected(&timeline_clip.id) {
                    workspace.composition.select_timeline_clip(&timeline_clip.id);
                }
                workspace
                    .composition
                    .begin_timeline_drag(&timeline_clip.id, mode);
            }

            if !track.locked
                && !composition_read_only
                && (response.dragged() || response.drag_stopped())
                && workspace.composition.timeline_drag_clip_id() == Some(timeline_clip.id.as_str())
                && let Some(total_drag_delta) = response.total_drag_delta()
            {
                any_clip_interacted = true;
                let delta_us =
                    (total_drag_delta.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                let snap_tolerance_us = (8_000_000.0 / scale.max(0.1)).round() as i64;
                let playhead_us = workspace.composition.playhead_us;
                workspace.composition.update_timeline_drag_with_snap(
                    delta_us,
                    hover_target_track_id,
                    state.timeline_snapping,
                    snap_tolerance_us,
                    playhead_us,
                );
                if response.drag_stopped() {
                    workspace.composition.finish_timeline_drag();
                }
                ctx.request_repaint();
            }
        }

        if !any_clip_interacted
            && row_resp.clicked()
            && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
        {
            clicked_track = Some((
                track.track_id.clone(),
                pointer_to_time_us(pointer.x, row.left(), scale, end_us),
            ));
        }

        if !track.locked
            && !composition_read_only
            && let Some(cid) = state.dragging_candidate_id.as_ref()
            && ctx.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && let Some(pointer) = ctx.input(|i| i.pointer.interact_pos())
            && row.contains(pointer)
        {
            dropped_candidate = Some((
                cid.clone(),
                track.track_id.clone(),
                pointer_to_time_us(pointer.x, row.left(), scale, end_us),
            ));
        }
    }

    if let Some((track_id, seek_us)) = clicked_track {
        workspace.composition.select_track(&track_id);
        timeline::seek_playhead(workspace, seek_us);
    }

    if let Some((cid, track_id, drop_us)) = dropped_candidate
        && let Some(candidate) = super::ensure_candidate_in_document(document, state, &cid)
    {
        super::place_candidate_on_track_at(
            workspace,
            &candidate,
            document,
            Some(&track_id),
            Some(drop_us),
        );
        state.notice = Some(format!(
            "Visuel '{}' placé sur la piste cible.",
            candidate.title
        ));
    }
}

fn collect_track_timeline_clips(
    composition: &Composition,
    row_idx: usize,
    track_id: &str,
) -> Vec<TimelineClip> {
    let fps = composition.fps_num as f64 / composition.fps_den.max(1) as f64;
    let mut clips = Vec::new();
    for clip in composition
        .video_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        let asset = composition.asset(&clip.asset_id);
        let clip_fps = asset.map_or(fps, |a| a.fps_num as f64 / a.fps_den.max(1) as f64);
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: asset.map_or_else(|| "Vidéo".to_owned(), |a| a.name.clone()),
            kind_label: "VIDÉO",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_VIDEO_BODY(),
            kind: TimelineClipKind::Video,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: composition.clip_effects.get(&clip.clip_id).map_or(0, Vec::len),
            variation_labels: Vec::new(),
            media: asset.map(|a| TimelineClipMedia::Video {
                asset_id: a.asset_id.clone(),
                path: a.path.clone(),
                frame_index: ((clip.source_in_us.max(0) as f64 / 1_000_000.0) * clip_fps.max(1.0))
                    .round() as u64,
            }),
        });
    }
    for clip in composition
        .image_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        let asset = composition.asset(&clip.asset_id);
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: asset.map_or_else(|| "Image".to_owned(), |a| a.name.clone()),
            kind_label: "IMAGE",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_IMAGE_BODY(),
            kind: TimelineClipKind::Image,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: composition.clip_effects.get(&clip.clip_id).map_or(0, Vec::len),
            variation_labels: Vec::new(),
            media: asset.map(|a| TimelineClipMedia::Image {
                asset_id: a.asset_id.clone(),
                path: a.path.clone(),
            }),
        });
    }
    for clip in composition
        .text_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: clip.text.clone(),
            kind_label: "TEXTE",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_TEXT_BODY(),
            kind: TimelineClipKind::Text,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: 0,
            variation_labels: Vec::new(),
            media: None,
        });
    }
    for clip in composition
        .quiz_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: clip.draft.question.clone(),
            kind_label: "QUIZ",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_TEXT_BODY(),
            kind: TimelineClipKind::Quiz,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: 0,
            variation_labels: Vec::new(),
            media: None,
        });
    }
    for clip in composition
        .graphic_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: clip.label.clone(),
            kind_label: "GRAPHISME",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_SEQUENCER_BODY(),
            kind: TimelineClipKind::Graphic,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: 0,
            variation_labels: Vec::new(),
            media: None,
        });
    }
    for clip in composition
        .audio_clips
        .iter()
        .filter(|c| c.track_id == track_id)
    {
        let asset = composition.asset(&clip.asset_id);
        clips.push(TimelineClip {
            id: clip.clip_id.clone(),
            label: asset.map_or_else(|| "Audio".to_owned(), |a| a.name.clone()),
            kind_label: "AUDIO",
            start_us: clip.start_us,
            duration_us: clip.duration_us,
            row: row_idx,
            fill: CLIP_AUDIO_BODY(),
            kind: TimelineClipKind::Audio,
            disabled: composition.clip_is_disabled(&clip.clip_id),
            effect_count: 0,
            variation_labels: Vec::new(),
            media: asset.map(|a| TimelineClipMedia::Audio {
                asset_id: a.asset_id.clone(),
                waveform_path: a.waveform_path.clone(),
                is_candidate: clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                    metadata.status
                        == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                }),
            }),
        });
    }
    for seq in composition
        .image_sequencers
        .iter()
        .filter(|s| s.track_id == track_id)
    {
        clips.push(TimelineClip {
            id: seq.instance_id.clone(),
            label: "Séquenceur d'images".to_owned(),
            kind_label: "SÉQUENCEUR",
            start_us: seq.start_us,
            duration_us: seq.duration_us,
            row: row_idx,
            fill: CLIP_SEQUENCER_BODY(),
            kind: TimelineClipKind::Sequencer,
            disabled: composition.clip_is_disabled(&seq.instance_id),
            effect_count: 0,
            variation_labels: Vec::new(),
            media: None,
        });
    }
    clips.sort_by_key(|clip| clip.start_us);
    clips
}

fn draw_playhead(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    visible_ruler: egui::Rect,
    scale: f32,
    playhead_us: i64,
) {
    let x = canvas.left() + (playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let visible_canvas = egui::Rect::from_min_max(
        egui::pos2(visible_ruler.left(), canvas.top()),
        egui::pos2(visible_ruler.right(), canvas.bottom()),
    );
    super::super::editing_studio_timeline_chassis::paint_unified_playhead(
        &ui.painter_at(visible_canvas),
        visible_ruler,
        canvas.bottom(),
        x,
    );
}

fn time_rect(
    rect: egui::Rect,
    scale: f32,
    start_us: i64,
    end_us: i64,
    top: f32,
    height: f32,
) -> egui::Rect {
    let left = rect.left() + (start_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let right = rect.left() + (end_us.max(start_us + 1) as f64 / 1_000_000.0 * scale as f64) as f32;
    egui::Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(right.max(left + 3.0), top + height),
    )
}

fn format_time_range(start_us: i64, end_us: i64) -> String {
    format!(
        "Début {} · Fin {} · Durée {}",
        format_timecode_us(start_us),
        format_timecode_us(end_us),
        format_timecode_us(end_us.saturating_sub(start_us).max(0))
    )
}

fn format_timecode_us(time_us: i64) -> String {
    let time_us = time_us.max(0);
    let milliseconds = (time_us % 1_000_000) / 1_000;
    format!("{}.{milliseconds:03}", super::format_time(time_us / 1_000_000))
}

fn pointer_to_time_us(x: f32, plot_left: f32, scale: f32, end_us: i64) -> i64 {
    (((x - plot_left).max(0.0) as f64 / scale.max(MIN_SCALE) as f64) * 1_000_000.0)
        .round()
        .clamp(0.0, end_us.max(0) as f64) as i64
}
