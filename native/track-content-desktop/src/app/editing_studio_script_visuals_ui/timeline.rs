use super::egui;
use crate::editing_studio::{
    ScriptVisualDocument, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, VisualTimingBasis, Workspace as StudioWorkspace,
    snap_script_visual_time_to_frame,
};

use super::super::app_state::{ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState};
use super::{ScriptVisualsUiState, TEXT_MUTED, WARNING};

const LABEL_WIDTH: f32 = 104.0;
const ROW_HEIGHT: f32 = 50.0;
const SNAP_DISTANCE_PX: f32 = 8.0;
const MIN_DURATION_US: i64 = 1;
const MIN_TIMELINE_PIXELS_PER_SECOND: f32 = 0.01;
const MAX_TIMELINE_PIXELS_PER_SECOND: f32 = 360.0;

pub(super) fn render(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) -> Option<egui::Rect> {
    let mut reader_rect = None;
    egui::Frame::group(ui.style())
        .fill(egui::Color32::from_rgb(24, 29, 38))
        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(63, 72, 88)))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            let available = ui.available_width().max(240.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading("Script / Voix + Visuels");
                ui.label(
                    egui::RichText::new("Playhead et lecture partagés avec le montage")
                        .small()
                        .color(TEXT_MUTED),
                );
                super::render_global_transfer_controls(ui, state, document, ctx);
            });
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        let play_label = if workspace.is_playing {
                            "⏸ Pause"
                        } else {
                            "▶ Lire"
                        };
                        if ui.button(play_label).clicked() {
                            workspace.is_playing = !workspace.is_playing;
                            ctx.request_repaint();
                        }
                        let playhead_us = workspace.composition.playhead_us;
                        let time = format!("{:.2} s", playhead_us.max(0) as f64 / 1_000_000.0);
                        ui.label(time);
                        if let Some(word) = document.passages.iter().find_map(|passage| {
                            passage.word_cues.iter().find_map(|cue| {
                                let (Some(start_us), Some(end_us)) = (cue.start_us, cue.end_us)
                                else {
                                    return None;
                                };
                                (playhead_us >= start_us && playhead_us < end_us)
                                    .then_some(cue.text.as_str())
                            })
                        }) {
                            ui.label(
                                egui::RichText::new(format!("Mot parlé : {word}"))
                                    .small()
                                    .strong()
                                    .color(egui::Color32::from_rgb(250, 202, 72)),
                            );
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Zoom");
                        ui.add_sized(
                            [88.0, ui.spacing().interact_size.y],
                            egui::Slider::new(
                                &mut state.timeline_pixels_per_second,
                                MIN_TIMELINE_PIXELS_PER_SECOND..=MAX_TIMELINE_PIXELS_PER_SECOND,
                            )
                            .logarithmic(true)
                            .show_value(false),
                        );
                        ui.label(format!("{:.0}%", state.timeline_pixels_per_second / 0.72));
                        if ui.small_button("−").clicked() {
                            state.timeline_pixels_per_second = (state.timeline_pixels_per_second
                                / 1.25)
                                .max(MIN_TIMELINE_PIXELS_PER_SECOND);
                        }
                        if ui.small_button("＋").clicked() {
                            state.timeline_pixels_per_second = (state.timeline_pixels_per_second
                                * 1.25)
                                .min(MAX_TIMELINE_PIXELS_PER_SECOND);
                        }
                        if ui.button("Tout voir").clicked() {
                            state.timeline_pixels_per_second = fit_scale(document, available);
                        }
                    });
                });
                ui.add_space(6.0);
                reader_rect = render_composition_preview(ui, workspace);
            });
            ui.add_space(4.0);
            let composition_duration_us = workspace
                .composition
                .active
                .as_ref()
                .map_or(0, crate::editing_studio::Composition::duration_us);
            let end_us = timeline_end_us(document)
                .max(composition_duration_us)
                .max(10_000_000);
            let scale = state.timeline_pixels_per_second.clamp(
                MIN_TIMELINE_PIXELS_PER_SECOND,
                MAX_TIMELINE_PIXELS_PER_SECOND,
            );
            state.timeline_pixels_per_second = scale;
            let plot_width = (end_us as f64 / 1_000_000.0 * scale as f64) as f32;
            let content_width = LABEL_WIDTH + plot_width.max(available - LABEL_WIDTH) + 8.0;
            let height = 26.0 + ROW_HEIGHT * 2.0 + 8.0;
            let viewport_rect = ui.available_rect_before_wrap();
            let scroll_area_id =
                ui.make_persistent_id(egui::Id::new("script-visuals-two-ribbon-timeline"));
            let current_scroll_x = egui::containers::scroll_area::State::load(ctx, scroll_area_id)
                .map_or(0.0, |scroll| scroll.offset.x);
            let mut zoom_scroll_offset = None;
            if ui.rect_contains_pointer(viewport_rect) {
                let (scroll, zoom_modifier, pointer) = ctx.input(|input| {
                    (
                        input.smooth_scroll_delta,
                        input.modifiers.ctrl || input.modifiers.command,
                        input.pointer.hover_pos(),
                    )
                });
                if zoom_modifier && scroll != egui::Vec2::ZERO {
                    let scroll_amount = if scroll.y.abs() > f32::EPSILON {
                        scroll.y
                    } else {
                        scroll.x
                    };
                    let pointer_x = pointer.map_or(viewport_rect.left(), |position| {
                        position
                            .x
                            .clamp(viewport_rect.left(), viewport_rect.right())
                    });
                    let pointer_offset_x = pointer_x - viewport_rect.left();
                    let anchor_seconds = (current_scroll_x + pointer_offset_x - LABEL_WIDTH)
                        .max(0.0) as f64
                        / scale as f64;
                    let new_scale = (scale * (scroll_amount * 0.01).exp()).clamp(
                        MIN_TIMELINE_PIXELS_PER_SECOND,
                        MAX_TIMELINE_PIXELS_PER_SECOND,
                    );
                    state.timeline_pixels_per_second = new_scale;
                    zoom_scroll_offset = Some(
                        (LABEL_WIDTH as f64 + anchor_seconds * new_scale as f64
                            - pointer_offset_x as f64)
                            .max(0.0) as f32,
                    );
                    ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
                    ctx.request_repaint();
                }
            }
            let mut scroll_area = egui::ScrollArea::horizontal()
                .id_salt("script-visuals-two-ribbon-timeline")
                .auto_shrink([false, true]);
            if let Some(offset) = zoom_scroll_offset {
                scroll_area = scroll_area.horizontal_scroll_offset(offset);
            }
            scroll_area.show(ui, |ui| {
                ui.set_min_width(content_width);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(content_width, height), egui::Sense::hover());
                draw_ruler(ui, rect, content_width, scale, end_us, workspace, ctx);
                draw_script_ribbon(ui, rect, content_width, scale, document, state, workspace);
                draw_visual_ribbon(
                    ui,
                    rect,
                    content_width,
                    scale,
                    document,
                    state,
                    workspace,
                    ctx,
                );
                draw_playhead(ui, rect, scale, workspace.composition.playhead_us);

                let released =
                    ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary));
                if released {
                    state.dragging_candidate_id = None;
                    state.timeline_drag = None;
                }
            });
        });
    reader_rect
}

fn render_composition_preview(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
) -> Option<egui::Rect> {
    let composition = workspace.composition.active.as_ref()?;
    let aspect = composition.width.max(1) as f32 / composition.height.max(1) as f32;
    let width = ui.available_width().min(250.0);
    if width < 80.0 {
        return None;
    }
    ui.vertical(|ui| {
        ui.small("Aperçu de la Composition");
        let height = (width / aspect).min(140.0).max(45.0);
        let (preview_area, _) =
            ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
        let video_width = width.min(height * aspect);
        let video_height = (video_width / aspect).min(height);
        let video_rect = egui::Rect::from_center_size(
            preview_area.center(),
            egui::vec2(video_width, video_height),
        );
        let painter = ui.painter();
        painter.rect_filled(video_rect, 4.0, egui::Color32::from_rgb(10, 13, 18));
        let playhead_us = workspace.composition.playhead_us;
        let solo_track_id = workspace.composition.temporary_solo_track_id();
        workspace.player.paint_composition(
            painter,
            video_rect,
            composition,
            playhead_us,
            solo_track_id,
        );
        painter.rect_stroke(
            video_rect,
            4.0,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(63, 72, 88)),
            egui::StrokeKind::Inside,
        );
        Some(video_rect)
    })
    .inner
}

fn draw_ruler(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    content_width: f32,
    scale: f32,
    end_us: i64,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let painter = ui.painter_at(rect);
    let plot_left = rect.left() + LABEL_WIDTH;
    let ruler = egui::Rect::from_min_max(
        egui::pos2(plot_left, rect.top()),
        egui::pos2(rect.right(), rect.top() + 24.0),
    );
    let step: usize = if scale > 180.0 {
        1
    } else if scale > 90.0 {
        2
    } else if scale > 42.0 {
        4
    } else if scale > 20.0 {
        8
    } else if scale > 10.0 {
        15
    } else if scale > 5.0 {
        30
    } else if scale > 2.0 {
        60
    } else if scale > 1.0 {
        120
    } else if scale > 0.5 {
        300
    } else if scale > 0.1 {
        600
    } else {
        3_600
    };
    for second in (0..=end_us / 1_000_000).step_by(step) {
        let x = plot_left + second as f32 * scale;
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 19.0),
                egui::pos2(x, rect.bottom()),
            ],
            egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 58, 72)),
        );
        painter.text(
            egui::pos2(x + 3.0, rect.top() + 9.0),
            egui::Align2::LEFT_CENTER,
            super::format_time(second),
            egui::FontId::proportional(10.0),
            TEXT_MUTED,
        );
    }
    let response = ui.interact(
        ruler,
        egui::Id::new("script-visuals-timeline-ruler-playhead"),
        egui::Sense::click_and_drag(),
    );
    if (response.clicked() || response.dragged())
        && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
    {
        seek_playhead(
            workspace,
            pointer_to_time_us(pointer.x, plot_left, scale, end_us),
        );
    }
    let label = egui::Rect::from_min_size(
        rect.min + egui::vec2(3.0, 26.0),
        egui::vec2(LABEL_WIDTH - 5.0, ROW_HEIGHT - 2.0),
    );
    painter.text(
        label.left_center(),
        egui::Align2::LEFT_CENTER,
        "Script / Voix",
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
    );
    let visual_label = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 3.0, rect.top() + 26.0 + ROW_HEIGHT),
        egui::vec2(LABEL_WIDTH - 5.0, ROW_HEIGHT - 2.0),
    );
    painter.text(
        visual_label.left_center(),
        egui::Align2::LEFT_CENTER,
        "Visuels",
        egui::FontId::proportional(11.0),
        TEXT_MUTED,
    );
    let _ = content_width;
}

fn draw_script_ribbon(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    content_width: f32,
    scale: f32,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + 26.0;
    let row = egui::Rect::from_min_size(
        egui::pos2(rect.left() + LABEL_WIDTH, top),
        egui::vec2(
            (content_width - LABEL_WIDTH - 8.0).max(1.0),
            ROW_HEIGHT - 3.0,
        ),
    );
    painter.rect_filled(row, 4.0, egui::Color32::from_rgb(30, 36, 46));
    for (index, passage) in document.passages.iter().enumerate() {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        let segment = time_rect(rect, scale, start, end, top + 3.0, 29.0);
        let playhead_us = workspace.composition.playhead_us;
        let is_active = playhead_us >= start && playhead_us < end;
        let color = if state.selected_passage_id.as_deref() == Some(passage.passage_id.as_str()) {
            egui::Color32::from_rgb(57, 117, 135)
        } else if is_active {
            egui::Color32::from_rgb(119, 102, 47)
        } else if index % 2 == 0 {
            egui::Color32::from_rgb(67, 98, 136)
        } else {
            egui::Color32::from_rgb(58, 113, 111)
        };
        painter.rect_filled(segment, 4.0, color);
        painter.text(
            segment.center(),
            egui::Align2::CENTER_CENTER,
            super::fit_timeline_label(
                &painter,
                &passage.text,
                segment.width() - 10.0,
                egui::FontId::proportional(10.0),
                egui::Color32::WHITE,
            ),
            egui::FontId::proportional(10.0),
            egui::Color32::WHITE,
        );
        if let Some(cue) = passage.word_cues.iter().find(|cue| {
            cue.start_us
                .zip(cue.end_us)
                .is_some_and(|(cue_start, cue_end)| {
                    workspace.composition.playhead_us >= cue_start
                        && workspace.composition.playhead_us < cue_end
                })
        }) {
            if let (Some(cue_start), Some(cue_end)) = (cue.start_us, cue.end_us) {
                let cue_rect = time_rect(
                    rect,
                    scale,
                    cue_start,
                    cue_end,
                    segment.top(),
                    segment.height(),
                );
                painter.rect_filled(
                    cue_rect.shrink(1.0),
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(250, 202, 72, 100),
                );
                painter.rect_stroke(
                    cue_rect,
                    2.0,
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(250, 202, 72)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let response = ui
            .interact(
                segment,
                egui::Id::new(("script-visuals-passage-block", &passage.passage_id)),
                egui::Sense::click(),
            )
            .on_hover_text(format!(
                "{}\n{}\n{}",
                passage.text,
                format_time_range(start, end),
                "Script / voix"
            ));
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            seek_playhead(workspace, start);
        }
    }
    if let Some(voice) = &document.voice_reference {
        let stripe = time_rect(rect, scale, voice.start_us, voice.end_us, top + 34.0, 6.0);
        painter.rect_filled(stripe, 2.0, egui::Color32::from_rgb(91, 180, 148));
        painter.text(
            stripe.left_center() + egui::vec2(3.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "Voix",
            egui::FontId::proportional(8.0),
            egui::Color32::WHITE,
        );
        ui.interact(
            stripe,
            egui::Id::new("script-visuals-voice-reference"),
            egui::Sense::hover(),
        )
        .on_hover_text(format!(
            "Voix repère\n{}",
            format_time_range(voice.start_us, voice.end_us)
        ));
    }
}

fn draw_visual_ribbon(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    content_width: f32,
    scale: f32,
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    let painter = ui.painter_at(rect);
    let top = rect.top() + 26.0 + ROW_HEIGHT;
    let row = egui::Rect::from_min_size(
        egui::pos2(rect.left() + LABEL_WIDTH, top),
        egui::vec2(
            (content_width - LABEL_WIDTH - 8.0).max(1.0),
            ROW_HEIGHT - 3.0,
        ),
    );
    painter.rect_filled(row, 4.0, egui::Color32::from_rgb(25, 31, 40));
    let active_placements = document
        .placements
        .iter()
        .filter(|placement| placement.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect::<Vec<_>>();
    let passages = document.passages.clone();
    for passage in &passages {
        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
            continue;
        };
        if active_placements.iter().any(|placement| {
            placement
                .passage_ids
                .iter()
                .any(|id| id == &passage.passage_id)
        }) {
            continue;
        }
        let target = time_rect(rect, scale, start, end, top + 4.0, ROW_HEIGHT - 12.0);
        hatch_rect(&painter, target, egui::Color32::from_rgb(122, 134, 151));
        painter.text(
            target.center(),
            egui::Align2::CENTER_CENTER,
            "À illustrer · déposer un visuel",
            egui::FontId::proportional(9.0),
            TEXT_MUTED,
        );
        let response = ui
            .interact(
                target,
                egui::Id::new(("script-visuals-drop-passage", &passage.passage_id)),
                egui::Sense::click(),
            )
            .on_hover_text(format!(
                "À illustrer\n{}\n{}",
                format_time_range(start, end),
                passage.text
            ));
        if response.clicked() {
            state.selected_passage_id = Some(passage.passage_id.clone());
            seek_playhead(workspace, start);
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|position| target.contains(position))
        {
            if let Some(candidate_id) = state.dragging_candidate_id.clone() {
                add_candidate_to_passage(
                    document,
                    state,
                    &candidate_id,
                    &passage.passage_id,
                    start,
                    end,
                    workspace,
                );
            }
        }
    }

    let placements = document
        .placements
        .iter()
        .filter(|placement| placement.review_state != ScriptVisualPlacementReviewState::Reserved)
        .cloned()
        .collect::<Vec<_>>();
    for placement in placements {
        let segment = time_rect(
            rect,
            scale,
            placement.start_us,
            placement.end_us,
            top + 4.0,
            ROW_HEIGHT - 12.0,
        );
        painter.rect_filled(
            segment,
            4.0,
            if state.selected_placement_id.as_deref() == Some(placement.placement_id.as_str()) {
                egui::Color32::from_rgb(22, 148, 158)
            } else if workspace.composition.playhead_us >= placement.start_us
                && workspace.composition.playhead_us < placement.end_us
            {
                egui::Color32::from_rgb(151, 112, 42)
            } else {
                egui::Color32::from_rgb(59, 105, 137)
            },
        );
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
                    segment.shrink(3.0),
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(
                    segment.center(),
                    egui::Align2::CENTER_CENTER,
                    &candidate.title,
                    egui::FontId::proportional(9.0),
                    egui::Color32::WHITE,
                );
            }
        }
        if placement.review_state == ScriptVisualPlacementReviewState::Proposed
            || placement.timing_needs_review
        {
            painter.rect_stroke(
                segment,
                4.0,
                egui::Stroke::new(1.0, WARNING),
                egui::StrokeKind::Inside,
            );
        }
        draw_trim_handles(&painter, segment);
        let candidate_title = document
            .candidate(&placement.candidate_id)
            .map_or("Visuel", |candidate| candidate.title.as_str());
        let response = ui
            .interact(
                segment,
                egui::Id::new(("script-visuals-placement-block", &placement.placement_id)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text(format!(
                "{candidate_title}\n{}",
                format_time_range(placement.start_us, placement.end_us)
            ));
        let trim_edge = 10.0;
        let hovering_trim = response.hover_pos().is_some_and(|pointer| {
            pointer.x <= segment.left() + trim_edge || pointer.x >= segment.right() - trim_edge
        });
        response.clone().on_hover_cursor(if hovering_trim {
            egui::CursorIcon::ResizeHorizontal
        } else {
            egui::CursorIcon::Grab
        });
        if response.clicked() {
            state.selected_placement_id = Some(placement.placement_id.clone());
            state.selected_candidate_id = Some(placement.candidate_id.clone());
            seek_playhead(workspace, placement.start_us);
        }
        if response.drag_started() {
            let pointer_x = ctx.input(|input| input.pointer.press_origin()).map(|p| p.x);
            let edge = 10.0;
            let mode = pointer_x
                .map(|x| {
                    if x <= segment.left() + edge {
                        ScriptVisualTimelineDragMode::TrimStart
                    } else if x >= segment.right() - edge {
                        ScriptVisualTimelineDragMode::TrimEnd
                    } else {
                        ScriptVisualTimelineDragMode::Move
                    }
                })
                .unwrap_or(ScriptVisualTimelineDragMode::Move);
            state.timeline_drag = Some(ScriptVisualTimelineDragState {
                placement_id: placement.placement_id.clone(),
                original_start_us: placement.start_us,
                original_end_us: placement.end_us,
                original_source_in_us: placement.source_in_us,
                mode,
            });
            state.selected_placement_id = Some(placement.placement_id.clone());
            state.selected_candidate_id = Some(placement.candidate_id.clone());
        }
        if response.dragged()
            && let Some(drag) = state
                .timeline_drag
                .as_ref()
                .filter(|drag| drag.placement_id == placement.placement_id)
                .cloned()
        {
            if let Some(total_drag_delta) = response.total_drag_delta() {
                let delta_us =
                    (total_drag_delta.x as f64 / scale as f64 * 1_000_000.0).round() as i64;
                apply_drag(
                    document,
                    state,
                    &drag,
                    delta_us,
                    scale,
                    workspace.composition.playhead_us,
                );
            }
        }
        if state.dragging_candidate_id.is_some()
            && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
            && ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|position| segment.contains(position))
        {
            if let Some(candidate_id) = state.dragging_candidate_id.clone() {
                replace_placement_candidate(
                    document,
                    state,
                    &placement.placement_id,
                    &candidate_id,
                );
            }
        }
    }
}

fn apply_drag(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    drag: &ScriptVisualTimelineDragState,
    delta_us: i64,
    scale: f32,
    playhead_us: i64,
) {
    let Some(index) = document
        .placements
        .iter()
        .position(|placement| placement.placement_id == drag.placement_id)
    else {
        return;
    };
    let placement = document.placements[index].clone();
    let candidate = document.candidate(&placement.candidate_id).cloned();
    let (fps_num, fps_den) = timeline_fps(state);
    let frame_us = ((1_000_000_i64 * fps_den as i64 + fps_num as i64 - 1) / fps_num.max(1) as i64)
        .max(MIN_DURATION_US);
    let (passage_start, passage_end) = placement_bounds(document, &placement);
    let source_end = candidate.as_ref().and_then(|candidate| {
        (candidate.kind == crate::editing_studio::VisualCandidateKind::Video)
            .then_some(candidate.media_duration_us)
    });
    let max_duration = source_end
        .map(|duration| duration.saturating_sub(drag.original_source_in_us))
        .unwrap_or(i64::MAX);
    let targets = snap_targets(document, &placement, playhead_us);
    let mut start = drag.original_start_us;
    let mut end = drag.original_end_us;
    let mut source_in = drag.original_source_in_us;
    match drag.mode {
        ScriptVisualTimelineDragMode::Move => {
            let proposed_start = drag.original_start_us.saturating_add(delta_us);
            let proposed_end = drag.original_end_us.saturating_add(delta_us);
            let start_adjusted =
                snap_near_targets(proposed_start, &targets, scale, fps_num, fps_den);
            let end_adjusted = snap_near_targets(proposed_end, &targets, scale, fps_num, fps_den);
            let from_start = start_adjusted.saturating_sub(drag.original_start_us);
            let from_end = end_adjusted.saturating_sub(drag.original_end_us);
            let shift = if from_start.abs_diff(delta_us) <= from_end.abs_diff(delta_us) {
                from_start
            } else {
                from_end
            };
            let duration = drag.original_end_us.saturating_sub(drag.original_start_us);
            start = drag
                .original_start_us
                .saturating_add(shift)
                .max(passage_start);
            end = start.saturating_add(duration);
            if end > passage_end {
                end = passage_end;
                start = end.saturating_sub(duration).max(passage_start);
            }
        }
        ScriptVisualTimelineDragMode::TrimStart => {
            let proposed = drag.original_start_us.saturating_add(delta_us);
            start = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .clamp(passage_start, drag.original_end_us.saturating_sub(frame_us));
            source_in = drag
                .original_source_in_us
                .saturating_add(start.saturating_sub(drag.original_start_us));
            if source_in < 0 {
                start = start.saturating_sub(source_in).max(passage_start);
                source_in = 0;
            }
        }
        ScriptVisualTimelineDragMode::TrimEnd => {
            let proposed = drag.original_end_us.saturating_add(delta_us);
            end = snap_near_targets(proposed, &targets, scale, fps_num, fps_den)
                .clamp(drag.original_start_us.saturating_add(frame_us), passage_end);
        }
    }
    if end.saturating_sub(start) > max_duration {
        match drag.mode {
            ScriptVisualTimelineDragMode::Move => {
                end = start.saturating_add(max_duration);
            }
            ScriptVisualTimelineDragMode::TrimStart => {
                start = end.saturating_sub(max_duration).max(passage_start);
                source_in = drag
                    .original_source_in_us
                    .saturating_add(start.saturating_sub(drag.original_start_us));
            }
            ScriptVisualTimelineDragMode::TrimEnd => {
                end = start.saturating_add(max_duration);
            }
        }
    }
    if end <= start {
        return;
    }
    let updated = &mut document.placements[index];
    if updated.start_us != start || updated.end_us != end || updated.source_in_us != source_in {
        updated.start_us = start;
        updated.end_us = end;
        updated.source_in_us = source_in.max(0);
        updated.timing_basis = VisualTimingBasis::Manual;
        updated.timing_needs_review = false;
        super::mark_dirty(state);
    }
}

fn snap_targets(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    playhead_us: i64,
) -> Vec<i64> {
    let mut targets = vec![0, playhead_us.max(0)];
    for passage in &document.passages {
        if let (Some(start), Some(end)) = (passage.start_us, passage.end_us) {
            targets.push(start);
            targets.push(end);
        }
    }
    for other in &document.placements {
        if other.placement_id != placement.placement_id
            && other.review_state != ScriptVisualPlacementReviewState::Reserved
        {
            targets.push(other.start_us);
            targets.push(other.end_us);
        }
    }
    targets.sort_unstable();
    targets.dedup();
    targets
}

fn snap_near_targets(time_us: i64, targets: &[i64], scale: f32, fps_num: u32, fps_den: u32) -> i64 {
    let frame = snap_script_visual_time_to_frame(time_us.max(0), fps_num, fps_den).max(0);
    let threshold_us = (SNAP_DISTANCE_PX as f64 / scale.max(MIN_TIMELINE_PIXELS_PER_SECOND) as f64
        * 1_000_000.0)
        .round() as i64;
    targets
        .iter()
        .map(|target| snap_script_visual_time_to_frame((*target).max(0), fps_num, fps_den).max(0))
        .filter(|target| target.abs_diff(frame) <= threshold_us as u64)
        .min_by_key(|target| target.abs_diff(frame))
        .unwrap_or(frame)
}

fn placement_bounds(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
) -> (i64, i64) {
    let bounds = placement
        .passage_ids
        .iter()
        .filter_map(|id| document.passage(id))
        .filter_map(|passage| Some((passage.start_us?, passage.end_us?)))
        .fold(None, |bounds: Option<(i64, i64)>, next| {
            Some(match bounds {
                Some((start, end)) => (start.min(next.0), end.max(next.1)),
                None => next,
            })
        });
    bounds.unwrap_or((0, timeline_end_us(document).max(21_600_000_000)))
}

fn timeline_fps(state: &ScriptVisualsUiState) -> (u32, u32) {
    state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id)
        .map(|composition| {
            crate::editing_studio::composition_frame_rate(composition.fps_num, composition.fps_den)
        })
        .unwrap_or((30, 1))
}

pub(super) fn replace_placement_candidate(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    placement_id: &str,
    candidate_id: &str,
) {
    let Some(index) = document
        .placements
        .iter()
        .position(|placement| placement.placement_id == placement_id)
    else {
        return;
    };
    let Some(replacement) = document.candidate(candidate_id).cloned() else {
        return;
    };
    let old_id = document.placements[index].candidate_id.clone();
    if old_id == candidate_id {
        return;
    }
    let original_end_us = document.placements[index].end_us;
    if let Some(old) = document
        .candidates
        .iter_mut()
        .find(|candidate| candidate.candidate_id == old_id)
    {
        old.recommendation_role = ScriptVisualRecommendationRole::Alternative;
    }
    let placement = &mut document.placements[index];
    placement.candidate_id = candidate_id.to_owned();
    placement.source_in_us = 0;
    if !replacement.passage_ids.is_empty() {
        placement.passage_ids = replacement.passage_ids.clone();
    }
    if replacement.kind == crate::editing_studio::VisualCandidateKind::Video {
        let available = replacement
            .media_duration_us
            .saturating_sub(placement.source_in_us)
            .max(1);
        placement.end_us = placement
            .end_us
            .min(placement.start_us.saturating_add(available));
    }
    let shortened = placement.end_us < original_end_us;
    placement.review_state = ScriptVisualPlacementReviewState::Proposed;
    placement.timing_needs_review = true;
    state.selected_placement_id = Some(placement_id.to_owned());
    state.selected_candidate_id = Some(candidate_id.to_owned());
    state.notice = Some(if shortened {
        "Visuel remplacé. L’ancienne proposition reste une alternative; le créneau a été raccourci à la durée disponible du nouveau clip. Vérifie le minutage avant validation.".into()
    } else {
        "Visuel remplacé. L’ancienne proposition reste une alternative; vérifie le minutage avant validation.".into()
    });
    super::mark_dirty(state);
}

pub(super) fn add_candidate_to_passage(
    document: &mut ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
    candidate_id: &str,
    passage_id: &str,
    start_us: i64,
    end_us: i64,
    workspace: &mut StudioWorkspace,
) {
    if document
        .placements
        .iter()
        .any(|placement| placement.candidate_id == candidate_id)
    {
        return;
    }
    let placement = ScriptVisualPlacement {
        placement_id: uuid::Uuid::new_v4().to_string(),
        candidate_id: candidate_id.to_owned(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: vec![passage_id.to_owned()],
        start_us,
        end_us: document
            .candidate(candidate_id)
            .filter(|candidate| candidate.kind == crate::editing_studio::VisualCandidateKind::Video)
            .map(|candidate| end_us.min(start_us.saturating_add(candidate.media_duration_us)))
            .unwrap_or(end_us),
        timing_basis: VisualTimingBasis::Estimated,
        source_in_us: 0,
        timing_needs_review: true,
    };
    if placement.end_us <= placement.start_us {
        return;
    }
    state.selected_placement_id = Some(placement.placement_id.clone());
    state.selected_candidate_id = Some(candidate_id.to_owned());
    seek_playhead(workspace, start_us);
    document.placements.push(placement);
    super::mark_dirty(state);
}

pub(super) fn seek_playhead(workspace: &mut StudioWorkspace, playhead_us: i64) {
    workspace.composition.set_playhead_us(playhead_us);
    let seconds = workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0;
    workspace.current_time_seconds = seconds;
    if let Err(error) = workspace.player.command("seek", Some(seconds)) {
        workspace.player_error = Some(error);
    }
}

fn draw_trim_handles(painter: &egui::Painter, rect: egui::Rect) {
    for x in [rect.left() + 4.0, rect.right() - 4.0] {
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 8.0),
                egui::pos2(x, rect.bottom() - 8.0),
            ],
            egui::Stroke::new(2.0, egui::Color32::WHITE),
        );
    }
}

fn hatch_rect(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(30, 36, 45));
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
    let spacing = 10.0;
    let mut offset = -rect.height();
    while offset < rect.width() {
        let start_x = rect.left() + offset.max(0.0);
        let start_y = rect.bottom() - (-offset).max(0.0);
        let end_x = (rect.left() + offset + rect.height()).min(rect.right());
        let end_y = start_y - (end_x - start_x);
        painter.line_segment(
            [egui::pos2(start_x, start_y), egui::pos2(end_x, end_y)],
            egui::Stroke::new(0.7, color.gamma_multiply(0.28)),
        );
        offset += spacing;
    }
}

fn draw_playhead(ui: &mut egui::Ui, rect: egui::Rect, scale: f32, playhead_us: i64) {
    let x =
        rect.left() + LABEL_WIDTH + (playhead_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    ui.painter().line_segment(
        [
            egui::pos2(x, rect.top() + 2.0),
            egui::pos2(x, rect.bottom()),
        ],
        egui::Stroke::new(2.0, egui::Color32::from_rgb(250, 202, 72)),
    );
    ui.painter().circle_filled(
        egui::pos2(x, rect.top() + 3.0),
        5.0,
        egui::Color32::from_rgb(250, 202, 72),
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
    let left =
        rect.left() + LABEL_WIDTH + (start_us.max(0) as f64 / 1_000_000.0 * scale as f64) as f32;
    let right = rect.left()
        + LABEL_WIDTH
        + (end_us.max(start_us + 1) as f64 / 1_000_000.0 * scale as f64) as f32;
    egui::Rect::from_min_max(
        egui::pos2(left, top),
        egui::pos2(right.max(left + 3.0), top + height),
    )
}

fn format_time_range(start_us: i64, end_us: i64) -> String {
    let duration_us = end_us.saturating_sub(start_us).max(0);
    format!(
        "Début {} · Fin {} · Durée {}",
        format_timecode_us(start_us),
        format_timecode_us(end_us),
        format_timecode_us(duration_us)
    )
}

fn format_timecode_us(time_us: i64) -> String {
    let time_us = time_us.max(0);
    let milliseconds = (time_us % 1_000_000) / 1_000;
    format!(
        "{}.{milliseconds:03}",
        super::format_time(time_us / 1_000_000)
    )
}

fn pointer_to_time_us(x: f32, plot_left: f32, scale: f32, end_us: i64) -> i64 {
    (((x - plot_left).max(0.0) as f64 / scale.max(MIN_TIMELINE_PIXELS_PER_SECOND) as f64)
        * 1_000_000.0)
        .round()
        .clamp(0.0, end_us.max(0) as f64) as i64
}

fn timeline_end_us(document: &ScriptVisualDocument) -> i64 {
    let passages = document
        .passages
        .iter()
        .filter_map(|passage| passage.end_us)
        .max()
        .unwrap_or(0);
    let placements = document
        .placements
        .iter()
        .filter(|placement| placement.review_state != ScriptVisualPlacementReviewState::Reserved)
        .map(|placement| placement.end_us)
        .max()
        .unwrap_or(0);
    passages.max(placements).saturating_add(2_000_000)
}

fn fit_scale(document: &ScriptVisualDocument, width: f32) -> f32 {
    fit_scale_for(timeline_end_us(document).max(10_000_000), width)
}

fn fit_scale_for(end_us: i64, width: f32) -> f32 {
    ((width.max(100.0) - LABEL_WIDTH - 20.0) / (end_us.max(10_000_000) as f32 / 1_000_000.0)).clamp(
        MIN_TIMELINE_PIXELS_PER_SECOND,
        MAX_TIMELINE_PIXELS_PER_SECOND,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        apply_drag, fit_scale_for, format_time_range, format_timecode_us, pointer_to_time_us,
        replace_placement_candidate, seek_playhead, snap_near_targets,
    };
    use crate::app::app_state::{
        ScriptVisualTimelineDragMode, ScriptVisualTimelineDragState, ScriptVisualsUiState,
    };
    use crate::editing_studio::{
        Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
        ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
        ScriptVisualRecommendationRole, TextAlignment, TextClip, VisualCandidateKind,
        VisualDecision, VisualTimingBasis, Workspace as StudioWorkspace,
    };

    fn drag_fixture(
        kind: VisualCandidateKind,
        media_duration_us: i64,
    ) -> (ScriptVisualDocument, ScriptVisualsUiState) {
        let mut document = ScriptVisualDocument::new("project-a");
        document.passages.push(ScriptVisualPassage {
            passage_id: "passage-a".into(),
            start_char: 0,
            end_char: 8,
            text: "Un matin".into(),
            meaning: String::new(),
            intent: String::new(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(1_000_000),
            end_us: Some(5_000_000),
            timing_basis: Some(VisualTimingBasis::Manual),
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
        });
        document.candidates.push(ScriptVisualCandidate {
            candidate_id: "candidate-a".into(),
            kind,
            title: "Plan de test".into(),
            description: String::new(),
            rationale: None,
            origin: ScriptVisualOrigin::Agent,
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
            media_duration_us,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec!["passage-a".into()],
        });
        document.placements.push(ScriptVisualPlacement {
            placement_id: "placement-a".into(),
            candidate_id: "candidate-a".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["passage-a".into()],
            start_us: 2_000_000,
            end_us: 3_000_000,
            timing_basis: VisualTimingBasis::Manual,
            source_in_us: 0,
            timing_needs_review: false,
        });
        (document, ScriptVisualsUiState::default())
    }

    fn drag(mode: ScriptVisualTimelineDragMode) -> ScriptVisualTimelineDragState {
        ScriptVisualTimelineDragState {
            placement_id: "placement-a".into(),
            original_start_us: 2_000_000,
            original_end_us: 3_000_000,
            original_source_in_us: 0,
            mode,
        }
    }

    #[test]
    fn pointer_time_uses_local_scale_and_stays_inside_document() {
        assert_eq!(pointer_to_time_us(200.0, 100.0, 50.0, 3_000_000), 2_000_000);
        assert_eq!(pointer_to_time_us(900.0, 100.0, 50.0, 3_000_000), 3_000_000);
    }

    #[test]
    fn pointer_time_respects_fractional_zoom_and_clamps_invalid_scale() {
        assert_eq!(
            pointer_to_time_us(150.0, 100.0, 0.5, 200_000_000),
            100_000_000
        );
        let clamped_scale_seconds =
            (50.0_f64 / f64::from(super::MIN_TIMELINE_PIXELS_PER_SECOND)) * 1_000_000.0;
        assert_eq!(
            pointer_to_time_us(150.0, 100.0, 0.0, 20_000_000_000),
            clamped_scale_seconds.round() as i64
        );
    }

    #[test]
    fn fit_scale_tracks_duration_and_respects_zoom_bounds() {
        assert!((fit_scale_for(10_000_000, 1_200.0) - 107.6).abs() < 0.01);
        assert!((fit_scale_for(600_000_000, 1_200.0) - 1.7933333).abs() < 0.01);
        assert_eq!(
            fit_scale_for(i64::MAX, 1_200.0),
            super::MIN_TIMELINE_PIXELS_PER_SECOND
        );
        assert_eq!(
            fit_scale_for(10_000_000, 1_000_000.0),
            super::MAX_TIMELINE_PIXELS_PER_SECOND
        );
    }

    #[test]
    fn timeline_timecodes_show_milliseconds_and_saturate_negative_values() {
        assert_eq!(format_timecode_us(4_200_000), "00:04.200");
        assert_eq!(format_timecode_us(3_600_999_999), "01:00:00.999");
        assert_eq!(format_timecode_us(-1), "00:00.000");
        assert_eq!(
            format_time_range(4_200_000, 7_700_000),
            "Début 00:04.200 · Fin 00:07.700 · Durée 00:03.500"
        );
    }

    #[test]
    fn seek_playhead_uses_the_composition_clock_and_clamps_to_its_duration() {
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project-a", "Shared clock");
        composition.text_clips.push(TextClip {
            clip_id: "ten-second-title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 10_000_000,
            text: "Test".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        workspace.composition.active = Some(composition);

        seek_playhead(&mut workspace, 12_000_000);

        assert_eq!(workspace.composition.playhead_us, 10_000_000);
        assert_eq!(workspace.current_time_seconds, 10.0);
    }

    #[test]
    fn trim_stays_inside_passage_and_keeps_at_least_one_frame() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        apply_drag(
            &mut document,
            &mut state,
            &drag(ScriptVisualTimelineDragMode::TrimEnd),
            20_000_000,
            1_000.0,
            0,
        );
        let placement = &document.placements[0];
        assert_eq!(placement.end_us, 5_000_000);
        assert!(placement.end_us - placement.start_us >= 33_334);

        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let trim_start = drag(ScriptVisualTimelineDragMode::TrimStart);
        apply_drag(
            &mut document,
            &mut state,
            &trim_start,
            20_000_000,
            1_000.0,
            0,
        );
        let placement = &document.placements[0];
        assert_eq!(placement.end_us, 3_000_000);
        assert!(placement.end_us - placement.start_us >= 33_334);
        assert!(placement.start_us >= 1_000_000);
    }

    #[test]
    fn video_trim_cannot_extend_beyond_remaining_source_duration() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Video, 500_000);
        document.placements[0].source_in_us = 200_000;
        let mut trim = drag(ScriptVisualTimelineDragMode::TrimEnd);
        trim.original_source_in_us = 200_000;
        apply_drag(&mut document, &mut state, &trim, 1_000_000, 1_000.0, 0);

        let placement = &document.placements[0];
        assert!(placement.end_us - placement.start_us <= 300_000);
        assert!(placement.end_us > placement.start_us);
        assert!(placement.source_in_us >= 0);
    }

    #[test]
    fn swapping_visual_keeps_slot_and_preserves_previous_candidate_as_alternative() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        let mut replacement = document.candidates[0].clone();
        replacement.candidate_id = "candidate-b".into();
        replacement.title = "Alternative choisie".into();
        document.candidates.push(replacement);

        replace_placement_candidate(&mut document, &mut state, "placement-a", "candidate-b");

        let placement = &document.placements[0];
        assert_eq!(placement.candidate_id, "candidate-b");
        assert_eq!(
            (placement.start_us, placement.end_us),
            (2_000_000, 3_000_000)
        );
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
        assert!(placement.timing_needs_review);
        assert_eq!(
            document.candidates[0].recommendation_role,
            ScriptVisualRecommendationRole::Alternative
        );
        assert_eq!(state.selected_candidate_id.as_deref(), Some("candidate-b"));
        assert!(
            state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("reste une alternative"))
        );
        assert!(state.dirty);
    }

    #[test]
    fn swapping_to_short_video_explains_the_trimmed_slot() {
        let (mut document, mut state) = drag_fixture(VisualCandidateKind::Image, 0);
        document.placements[0].end_us = 4_000_000;
        let mut replacement = document.candidates[0].clone();
        replacement.candidate_id = "candidate-video".into();
        replacement.kind = VisualCandidateKind::Video;
        replacement.media_duration_us = 500_000;
        document.candidates.push(replacement);

        replace_placement_candidate(&mut document, &mut state, "placement-a", "candidate-video");

        assert_eq!(document.placements[0].end_us, 2_500_000);
        assert!(
            state
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("raccourci"))
        );
        assert!(document.placements[0].timing_needs_review);
    }

    #[test]
    fn snap_uses_rational_frame_grid_then_nearby_timeline_boundary() {
        let snapped = snap_near_targets(1_020_000, &[1_050_000], 30.0, 30_000, 1_001);
        assert_eq!(snapped, 1_034_367);
        assert_eq!(
            crate::editing_studio::snap_script_visual_time_to_frame(snapped, 30_000, 1_001),
            snapped
        );
    }
}
