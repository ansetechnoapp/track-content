use std::collections::HashMap;

use crate::editing_studio::{
    Composition, CompositionEditorState, TimelineShareContext, TimelineShareTarget,
    timeline_share_target_label,
};

use super::{
    ACCENT, CANVAS, ON_ACCENT, PANEL_RAISED, SEPARATOR, TEXT, TEXT_ICON, TEXT_MUTED, egui,
    format_timestamp,
};

#[derive(Clone, Debug)]
pub(super) struct ClipShareDetails {
    pub label: String,
    pub start_us: i64,
    pub end_us: i64,
}

pub(super) fn target_clip_details(
    composition: &Composition,
    targets: &[TimelineShareTarget],
) -> HashMap<String, ClipShareDetails> {
    let mut result = HashMap::new();
    for target in targets {
        let TimelineShareTarget::Clip { clip_id } = target else {
            continue;
        };
        let details = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == *clip_id)
            .map(|clip| {
                let name = composition
                    .asset(&clip.asset_id)
                    .map_or("Vidéo", |asset| asset.name.as_str());
                (
                    format!("VIDÉO · {name}"),
                    clip.start_us,
                    clip.start_us.saturating_add(clip.duration_us),
                )
            })
            .or_else(|| {
                composition
                    .image_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .map(|clip| {
                        let name = composition
                            .asset(&clip.asset_id)
                            .map_or("Image", |asset| asset.name.as_str());
                        (
                            format!("IMAGE · {name}"),
                            clip.start_us,
                            clip.start_us.saturating_add(clip.duration_us),
                        )
                    })
            })
            .or_else(|| {
                composition
                    .text_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .map(|clip| {
                        (
                            format!("TEXTE · {}", clip.text),
                            clip.start_us,
                            clip.start_us.saturating_add(clip.duration_us),
                        )
                    })
            })
            .or_else(|| {
                composition
                    .audio_clips
                    .iter()
                    .find(|clip| clip.clip_id == *clip_id)
                    .map(|clip| {
                        let name = composition
                            .asset(&clip.asset_id)
                            .map_or("Audio", |asset| asset.name.as_str());
                        let start_us =
                            composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
                        (
                            format!("AUDIO · {name}"),
                            start_us,
                            start_us.saturating_add(clip.duration_us),
                        )
                    })
            });
        if let Some((label, start_us, end_us)) = details {
            result.insert(
                clip_id.clone(),
                ClipShareDetails {
                    label,
                    start_us,
                    end_us,
                },
            );
        }
    }
    result
}

pub(super) fn timeline_selection_button(ui: &mut egui::Ui, editor: &mut CompositionEditorState) {
    let enabled = editor.active.is_some() && !editor.loading && !editor.load_failed;
    let selection = editor.timeline_share_selection();
    let active = selection.enabled();
    let response = ui
        .add_enabled(
            enabled,
            egui::Button::selectable(active, " ").min_size(egui::vec2(28.0, 28.0)),
        )
        .on_hover_text(if active {
            "Désactiver le mode · la liste actuelle sera conservée"
        } else {
            "Sélectionner des plages et des clips à partager ensemble"
        });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, "Sélection de passages")
    });
    let icon_color = if !enabled {
        TEXT_MUTED()
    } else if active {
        ACCENT()
    } else if response.hovered() {
        TEXT()
    } else {
        TEXT_ICON()
    };
    let center = response.rect.center();
    let icon_stroke = egui::Stroke::new(1.5, icon_color);
    let icon_line = |start, end| ui.painter().line_segment([start, end], icon_stroke);
    for y in [-5.0, 0.0, 5.0] {
        if y == 0.0 {
            icon_line(
                egui::pos2(center.x - 7.0, center.y + y),
                egui::pos2(center.x - 3.0, center.y + y),
            );
            icon_line(
                egui::pos2(center.x + 3.0, center.y + y),
                egui::pos2(center.x + 7.0, center.y + y),
            );
        } else {
            icon_line(
                egui::pos2(center.x - 7.0, center.y + y),
                egui::pos2(center.x + 7.0, center.y + y),
            );
        }
    }
    for (x, direction) in [(-3.0, -1.0), (3.0, 1.0)] {
        icon_line(
            egui::pos2(center.x + x, center.y - 2.5),
            egui::pos2(center.x + x, center.y + 2.5),
        );
        icon_line(
            egui::pos2(center.x + x, center.y - 2.5),
            egui::pos2(center.x + x + direction * 1.5, center.y - 2.5),
        );
        icon_line(
            egui::pos2(center.x + x, center.y + 2.5),
            egui::pos2(center.x + x + direction * 1.5, center.y + 2.5),
        );
    }
    if response.clicked() {
        editor.cancel_pending_link();
        editor.timeline_share_selection_mut().set_enabled(!active);
    }
}

pub(super) fn selection_bar(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
    tracks: &[crate::editing_studio::CompositionTrack],
    context: TimelineShareContext,
    clip_details: &HashMap<String, ClipShareDetails>,
) {
    let selection = editor.timeline_share_selection();
    if !selection.enabled() {
        return;
    }

    let context_changed = editor.timeline_share_selection_mut().set_context(context);
    if context_changed && let Some(notice) = editor.timeline_share_selection_mut().take_notice() {
        editor.notice = Some(notice);
        ui.ctx().request_repaint();
    }
    let targets = editor.timeline_share_selection().targets().to_vec();
    if !targets.is_empty() {
        clear_share_selection_notice(editor);
    }
    let share_notice = editor
        .timeline_share_selection()
        .persistent_notice()
        .map(str::to_owned);
    let all_track_ids = tracks
        .iter()
        .map(|track| track.track_id.clone())
        .collect::<Vec<_>>();
    let (bar_rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 35.0), egui::Sense::hover());
    let painter = ui.painter_at(bar_rect);
    painter.rect_filled(bar_rect, egui::CornerRadius::ZERO, CANVAS());
    painter.line_segment(
        [bar_rect.left_bottom(), bar_rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let inner = bar_rect.shrink2(egui::vec2(8.0, 3.0));
    let mut bar_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("studio-timeline-share-selection-bar")
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bar_ui.set_clip_rect(ui.clip_rect().intersect(inner));
    bar_ui.spacing_mut().item_spacing.x = 7.0;
    bar_ui.label(
        egui::RichText::new("À PARTAGER")
            .small()
            .strong()
            .color(TEXT_MUTED()),
    );

    let compact = bar_ui.available_width() < 560.0;
    let clear_width = 92.0;
    let has_multiple_targets = targets.len() > 1;
    let scroll_id = bar_ui.make_persistent_id("studio-timeline-share-target-offset");
    let scroll_offset_id = scroll_id.with("offset");
    let max_scroll_id = scroll_id.with("max-offset");
    let (mut scroll_offset, max_scroll_offset) = bar_ui.ctx().data(|data| {
        (
            data.get_temp::<f32>(scroll_offset_id).unwrap_or_default(),
            data.get_temp::<f32>(max_scroll_id).unwrap_or_default(),
        )
    });
    let scroll_controls_width = if has_multiple_targets { 68.0 } else { 0.0 };
    let chips_width =
        (bar_ui.available_width() - clear_width - scroll_controls_width - 16.0).max(24.0);

    if has_multiple_targets {
        if bar_ui
            .add_enabled(
                scroll_offset > 0.0,
                egui::Button::new("‹").min_size(egui::vec2(22.0, 24.0)),
            )
            .on_hover_text("Faire défiler les cibles vers la gauche")
            .clicked()
        {
            scroll_offset = (scroll_offset - 160.0).max(0.0);
        }
        if bar_ui
            .add_enabled(
                scroll_offset + 1.0 < max_scroll_offset,
                egui::Button::new("›").min_size(egui::vec2(22.0, 24.0)),
            )
            .on_hover_text("Faire défiler les cibles vers la droite")
            .clicked()
        {
            scroll_offset = (scroll_offset + 160.0).min(max_scroll_offset);
        }
    }

    let previous_max_scroll_offset = max_scroll_offset;
    let scroll_output = egui::ScrollArea::horizontal()
        .id_salt("studio-timeline-share-targets")
        .horizontal_scroll_offset(scroll_offset)
        .max_width(chips_width)
        .auto_shrink([false, true])
        .show(&mut bar_ui, |chips_ui| {
            chips_ui.horizontal(|chips_ui| {
                chips_ui.spacing_mut().item_spacing.x = 6.0;
                if targets.is_empty() {
                    if let Some(notice) = &share_notice {
                        let summary = if notice.starts_with("Le montage a été modifié") {
                            "Sélection effacée : montage modifié"
                        } else {
                            "Sélection effacée : projet ou montage changé"
                        };
                        chips_ui
                            .label(
                                egui::RichText::new(summary)
                                    .small()
                                    .color(egui::Color32::from_rgb(245, 190, 110)),
                            )
                            .on_hover_text(notice);
                    } else {
                        chips_ui.label(
                            egui::RichText::new(
                                if compact {
                                    "Glisse pour ajouter une plage · clique un clip entier"
                                } else {
                                    "Glisse sur la timeline pour ajouter un passage · clique un clip pour l’ajouter entier"
                                },
                            )
                            .small()
                            .color(TEXT_MUTED()),
                        );
                    }
                } else {
                    for (index, target) in targets.iter().enumerate() {
                        draw_target_chip(
                            chips_ui,
                            editor,
                            tracks,
                            &all_track_ids,
                            clip_details,
                            index,
                            target,
                            compact,
                        );
                    }
                }
            });
        });
    let max_scroll_offset =
        (scroll_output.content_size.x - scroll_output.inner_rect.width()).max(0.0);
    scroll_offset = scroll_output.state.offset.x.clamp(0.0, max_scroll_offset);
    bar_ui.ctx().data_mut(|data| {
        data.insert_temp(scroll_offset_id, scroll_offset);
        data.insert_temp(max_scroll_id, max_scroll_offset);
    });
    if (max_scroll_offset - previous_max_scroll_offset).abs() > 0.5 {
        bar_ui.ctx().request_repaint();
    }

    let clear_button = bar_ui.add_enabled(!targets.is_empty(), egui::Button::new("Tout effacer"));
    if clear_button.clicked() {
        editor.timeline_share_selection_mut().clear();
    }
}

pub(super) fn is_share_selection_notice(notice: &str) -> bool {
    notice.starts_with("Le montage a été modifié : la sélection à partager a été effacée.")
        || notice.starts_with(
            "Le projet ou le montage a changé : la sélection à partager a été effacée.",
        )
}

pub(super) fn clear_share_selection_notice(editor: &mut CompositionEditorState) {
    editor.timeline_share_selection_mut().clear_notice();
    if editor
        .notice
        .as_deref()
        .is_some_and(is_share_selection_notice)
    {
        editor.notice = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_target_chip(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
    tracks: &[crate::editing_studio::CompositionTrack],
    all_track_ids: &[String],
    clip_details: &HashMap<String, ClipShareDetails>,
    index: usize,
    target: &TimelineShareTarget,
    compact: bool,
) {
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, ACCENT()))
        .corner_radius(egui::CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(
                    egui::RichText::new(timeline_share_target_label(index))
                        .small()
                        .strong()
                        .color(ACCENT()),
                );
                match target {
                    TimelineShareTarget::Range {
                        start_us,
                        end_us,
                        track_ids,
                    } => {
                        let start = format_timestamp(*start_us as f64 / 1_000_000.0);
                        let end = format_timestamp(*end_us as f64 / 1_000_000.0);
                        let label = if compact {
                            format!("{start}–{end}")
                        } else {
                            format!("PASSAGE · {start}–{end}")
                        };
                        ui.label(egui::RichText::new(label).small().color(TEXT()));
                        let selected_count = track_ids.as_ref().map(Vec::len);
                        let track_label = selected_count.map_or_else(
                            || {
                                if compact {
                                    "Toutes".to_owned()
                                } else {
                                    "Pistes : toutes".to_owned()
                                }
                            },
                            |count| {
                                if compact {
                                    if count == 1 {
                                        "1 piste".to_owned()
                                    } else {
                                        format!("{count} pistes")
                                    }
                                } else {
                                    format!("Pistes : {count}")
                                }
                            },
                        );
                        ui.menu_button(track_label, |menu| {
                            if menu
                                .add_enabled(
                                    all_track_ids.len() > 1,
                                    egui::Button::selectable(
                                        track_ids.is_none(),
                                        "Toutes les pistes",
                                    ),
                                )
                                .clicked()
                            {
                                editor.timeline_share_selection_mut().set_range_track_scope(
                                    index,
                                    None,
                                    all_track_ids,
                                );
                                menu.close();
                            }
                            menu.separator();
                            for track in tracks {
                                let mut selected = track_ids
                                    .as_ref()
                                    .is_none_or(|ids| ids.iter().any(|id| id == &track.track_id));
                                if menu
                                    .add_enabled(
                                        all_track_ids.len() > 1,
                                        egui::Checkbox::new(&mut selected, &track.name),
                                    )
                                    .changed()
                                {
                                    editor.timeline_share_selection_mut().toggle_range_track(
                                        index,
                                        &track.track_id,
                                        all_track_ids,
                                    );
                                }
                            }
                        });
                    }
                    TimelineShareTarget::Clip { clip_id } => {
                        let full_text = clip_details.get(clip_id).map_or_else(
                            || "Clip indisponible".to_owned(),
                            |details| {
                                format!(
                                    "{} · {}–{}",
                                    details.label,
                                    format_timestamp(details.start_us as f64 / 1_000_000.0),
                                    format_timestamp(details.end_us as f64 / 1_000_000.0),
                                )
                            },
                        );
                        let display_text = clip_details.get(clip_id).map_or_else(
                            || full_text.clone(),
                            |details| {
                                let max_label_chars = if compact { 20 } else { 36 };
                                format!(
                                    "{} · {}–{}",
                                    truncate_share_label(&details.label, max_label_chars),
                                    format_timestamp(details.start_us as f64 / 1_000_000.0),
                                    format_timestamp(details.end_us as f64 / 1_000_000.0),
                                )
                            },
                        );
                        ui.label(egui::RichText::new(display_text).small().color(TEXT()))
                            .on_hover_text(full_text);
                    }
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Retirer cette cible")
                    .clicked()
                {
                    editor.timeline_share_selection_mut().remove(index);
                }
            });
        });
}

fn truncate_share_label(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let shortened = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{shortened}…")
    } else {
        shortened
    }
}

pub(super) fn snap_timeline_time(
    fps_num: u32,
    fps_den: u32,
    duration_us: i64,
    seconds: f64,
) -> i64 {
    let requested_us = (seconds.max(0.0) * 1_000_000.0).round() as i64;
    let fps_num = fps_num.max(1);
    let fps_den = fps_den.max(1);
    let frame_denominator = 1_000_000_i128 * i128::from(fps_den);
    let frame_numerator = i128::from(requested_us) * i128::from(fps_num);
    let max_end_us = duration_us.max(0);
    let max_frame_numerator = i128::from(max_end_us) * i128::from(fps_num);
    let max_frame = ((max_frame_numerator + frame_denominator - 1) / frame_denominator)
        .clamp(0, i128::from(u32::MAX));
    let frame = ((frame_numerator + frame_denominator / 2) / frame_denominator).clamp(0, max_frame);
    let time_numerator = frame * frame_denominator;
    
    ((time_numerator + i128::from(fps_num) / 2) / i128::from(fps_num))
        .min(i128::from(i64::MAX)) as i64
}

#[allow(clippy::too_many_arguments)]
pub(super) fn handle_range_drag(
    response: &egui::Response,
    editor: &mut CompositionEditorState,
    fps_num: u32,
    fps_den: u32,
    duration_us: i64,
    timeline_left: f32,
    timeline_right: f32,
    start_seconds: f64,
    px_per_second: f64,
) {
    if !editor.timeline_share_selection().enabled() {
        return;
    }

    if response.drag_started()
        && let Some(position) = response.interact_pointer_pos()
    {
        let delta = response.total_drag_delta().unwrap_or(egui::Vec2::ZERO);
        let origin_x = position.x - delta.x;
        if (timeline_left..=timeline_right).contains(&origin_x) {
            clear_share_selection_notice(editor);
            let origin_seconds = start_seconds + (origin_x - timeline_left) as f64 / px_per_second;
            editor
                .timeline_share_selection_mut()
                .begin_range(snap_timeline_time(
                    fps_num,
                    fps_den,
                    duration_us,
                    origin_seconds,
                ));
        }
    }

    if (response.dragged() || response.drag_stopped())
        && let Some(position) = response.interact_pointer_pos()
        && editor.timeline_share_selection().range_preview().is_some()
    {
        let seconds = start_seconds + (position.x - timeline_left) as f64 / px_per_second;
        editor
            .timeline_share_selection_mut()
            .update_range(snap_timeline_time(fps_num, fps_den, duration_us, seconds));
    }

    if response.drag_stopped() {
        editor
            .timeline_share_selection_mut()
            .finish_range(duration_us);
    }
}

pub(super) fn selection_clip_target_index(
    targets: &[TimelineShareTarget],
    clip_id: &str,
) -> Option<usize> {
    targets.iter().position(|target| {
        matches!(target, TimelineShareTarget::Clip { clip_id: selected } if selected == clip_id)
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_range_targets(
    painter: &egui::Painter,
    rect: egui::Rect,
    timeline_left: f32,
    timeline_right: f32,
    timeline_start: f64,
    timeline_end: f64,
    px_per_second: f64,
    ruler_height: f32,
    row_height: f32,
    tracks: &[crate::editing_studio::CompositionTrack],
    targets: &[TimelineShareTarget],
    preview: Option<(i64, i64)>,
) {
    let draw_range =
        |start_us: i64, end_us: i64, track_ids: Option<&[String]>, label: Option<String>| {
            let start = start_us as f64 / 1_000_000.0;
            let end = end_us as f64 / 1_000_000.0;
            if end <= timeline_start || start >= timeline_end {
                return;
            }
            let x1 = (timeline_left
                + ((start.max(timeline_start) - timeline_start) * px_per_second) as f32)
                .clamp(timeline_left, timeline_right);
            let x2 = (timeline_left
                + ((end.min(timeline_end) - timeline_start) * px_per_second) as f32)
                .clamp(timeline_left, timeline_right);
            if x2 <= x1 {
                return;
            }
            for (row, track) in tracks.iter().enumerate() {
                if track_ids.is_some_and(|ids| !ids.iter().any(|id| id == &track.track_id)) {
                    continue;
                }
                let row_top = rect.top() + ruler_height + row_height * row as f32;
                let selection_rect = egui::Rect::from_min_max(
                    egui::pos2(x1, row_top + 1.0),
                    egui::pos2(x2, row_top + row_height - 1.0),
                );
                painter.rect_filled(
                    selection_rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_rgba_unmultiplied(0, 193, 205, 35),
                );
                painter.rect_stroke(
                    selection_rect,
                    egui::CornerRadius::ZERO,
                    egui::Stroke::new(1.2, ACCENT()),
                    egui::StrokeKind::Inside,
                );
                if let Some(label) = &label {
                    let badge = egui::Rect::from_min_size(
                        selection_rect.left_top() + egui::vec2(4.0, 4.0),
                        egui::vec2(18.0, 16.0),
                    );
                    painter.rect_filled(badge, egui::CornerRadius::same(2), ACCENT());
                    painter.text(
                        badge.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(10.0),
                        ON_ACCENT(),
                    );
                }
            }
        };

    for (index, target) in targets.iter().enumerate() {
        if let TimelineShareTarget::Range {
            start_us,
            end_us,
            track_ids,
        } = target
        {
            draw_range(
                *start_us,
                *end_us,
                track_ids.as_deref(),
                Some(timeline_share_target_label(index)),
            );
        }
    }
    if let Some((start_us, end_us)) = preview {
        draw_range(start_us, end_us, None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::{handle_range_drag, snap_timeline_time};
    use crate::app::egui;
    use crate::editing_studio::{
        Composition, CompositionEditorState, TextAlignment, TextClip, TimelineShareContext,
        TimelineShareTarget,
    };

    fn send_pointer_frame(
        ctx: &egui::Context,
        editor: &mut CompositionEditorState,
        composition: &Composition,
        events: Vec<egui::Event>,
    ) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(420.0, 180.0),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let rect =
                    egui::Rect::from_min_size(egui::pos2(4.0, 4.0), egui::vec2(400.0, 100.0));
                let response = ui.interact(
                    rect,
                    egui::Id::new("share-range-gesture-test"),
                    egui::Sense::click_and_drag(),
                );
                handle_range_drag(
                    &response,
                    editor,
                    composition.fps_num,
                    composition.fps_den,
                    composition.duration_us(),
                    4.0,
                    404.0,
                    0.0,
                    100.0,
                );
            });
        });
    }

    #[test]
    fn snap_timeline_time_uses_composition_frame_boundaries() {
        assert_eq!(snap_timeline_time(30, 1, 10_000_000, 1.017), 1_033_333);
        assert_eq!(
            snap_timeline_time(30_000, 1_001, 10_000_000, 1.002),
            1_001_000
        );
        assert_eq!(
            snap_timeline_time(30_000, 1_001, 1_000_000, 1.002),
            1_001_000
        );
        assert_eq!(snap_timeline_time(0, 0, 10_000_000, -1.0), 0);
    }

    #[test]
    fn snap_timeline_time_keeps_partial_timeline_ends_on_full_frame_boundaries() {
        assert_eq!(snap_timeline_time(30, 1, 10_020_000, 10.02), 10_033_333);
    }

    #[test]
    fn egui_range_drag_changes_only_the_share_selection() {
        let mut editor = CompositionEditorState::default();
        let mut composition = Composition::blank("project-share-test", "Montage de test");
        composition.text_clips.push(TextClip {
            clip_id: "clip-share-test".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 3_000_000,
            text: "Essai de sélection".into(),
            font_size_px: 48.0,
            color_hex: "#ffffff".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        editor.active = Some(composition.clone());
        let edit_revision = editor.edit_revision();
        editor
            .timeline_share_selection_mut()
            .set_context(TimelineShareContext {
                project_id: composition.project_id.clone(),
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                edit_revision,
                fps_num: composition.fps_num,
                fps_den: composition.fps_den,
            });
        editor.timeline_share_selection_mut().set_enabled(true);

        let ctx = egui::Context::default();
        let start = egui::pos2(24.0, 40.0);
        send_pointer_frame(
            &ctx,
            &mut editor,
            &composition,
            vec![egui::Event::PointerMoved(start)],
        );
        send_pointer_frame(
            &ctx,
            &mut editor,
            &composition,
            vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            }],
        );
        send_pointer_frame(
            &ctx,
            &mut editor,
            &composition,
            vec![egui::Event::PointerMoved(egui::pos2(104.0, 40.0))],
        );
        send_pointer_frame(
            &ctx,
            &mut editor,
            &composition,
            vec![egui::Event::PointerButton {
                pos: egui::pos2(104.0, 40.0),
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
        );

        assert_eq!(editor.active.as_ref(), Some(&composition));
        assert_eq!(editor.edit_revision(), 0);
        assert!(!editor.dirty);
        assert_eq!(editor.playhead_us, 0);
        let targets = editor.timeline_share_selection().targets();
        assert!(
            matches!(
                targets,
                [TimelineShareTarget::Range {
                    start_us: 200_000,
                    end_us: 1_000_000,
                    track_ids: None,
                }]
            ),
            "unexpected timeline selection: {targets:#?}"
        );
    }
}
