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
    let label_width = unified_header_width(rect.width()).min((rect.width() * 0.45).max(0.0));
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
                ui.painter(),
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
    if share_mode
        && let Some((fps_num, fps_den, duration_us)) =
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

#[allow(clippy::too_many_arguments)]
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

    let track_row_visible = track_layout
        .iter()
        .map(|track| {
            workspace
                .composition
                .active
                .as_ref()
                .map_or(track.visible, |composition| {
                    composition.timeline_row_effective_visible(&track.track_id)
                })
        })
        .collect::<Vec<_>>();
    let mut template_fold_chips: Vec<(f32, crate::editing_studio::TemplateInstanceMetadata)> =
        Vec::new();
    for (index, track) in track_layout.iter().enumerate() {
        let row_visible = track_row_visible.get(index).copied().unwrap_or(track.visible);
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
        if !row_visible {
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
                if row_visible { TEXT() } else { TEXT_MUTED() },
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
                        TimelineClip {
                            id: clip.clip_id.clone(),
                            label: asset
                                .map_or_else(|| "Vidéo".to_owned(), |asset| asset.name.clone()),
                            kind_label: "VIDÉO",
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
                        TimelineClip {
                            id: clip.clip_id.clone(),
                            label: asset
                                .map_or_else(|| "Image".to_owned(), |asset| asset.name.clone()),
                            kind_label: "IMAGE",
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
        let track_visible = track_row_visible
            .get(clip.row)
            .copied()
            .unwrap_or_else(|| track_layout.get(clip.row).is_none_or(|track| track.visible));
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
        if clip.kind == TimelineClipKind::Sequencer
            && let Some(instance) = sequencer_instance.as_ref() {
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
                    && let Some(total_delta) = response.total_drag_delta() {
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
                ui.painter(),
                pointer_pos,
                delta.x as f64 / px_per_second.max(0.1),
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
            egui::DragAndDrop::payload::<String>(ctx)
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


include!("timeline_and_inspector_part3.rs");
