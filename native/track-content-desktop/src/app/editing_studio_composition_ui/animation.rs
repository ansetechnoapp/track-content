use super::*;

const ANIMATED_PROPERTIES: [AnimationProperty; 6] = [
    AnimationProperty::PositionX,
    AnimationProperty::PositionY,
    AnimationProperty::ScaleX,
    AnimationProperty::ScaleY,
    AnimationProperty::RotationDegrees,
    AnimationProperty::Opacity,
];

pub(super) fn inspector_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref().cloned() else {
        return;
    };
    let Some((clip_start_us, clip_duration_us, is_audio)) = clip_range(&composition, &clip_id)
    else {
        return;
    };
    if is_audio {
        return;
    }

    ui.add_space(10.0);
    ui.separator();
    ui.label(
        egui::RichText::new("ANIMATION")
            .small()
            .strong()
            .color(ACCENT()),
    );
    let property_id = egui::Id::new(("studio-animation-property", clip_id.as_str()));
    let default_property = AnimationProperty::Opacity;
    let supported = ANIMATED_PROPERTIES.to_vec();
    let mut property = ctx
        .data(|data| data.get_temp::<AnimationProperty>(property_id))
        .filter(|property| supported.contains(property))
        .unwrap_or(default_property);
    egui::ComboBox::from_id_salt(property_id)
        .selected_text(property.label())
        .show_ui(ui, |ui| {
            for candidate in &supported {
                ui.selectable_value(&mut property, *candidate, candidate.label());
            }
        });
    ctx.data_mut(|data| data.insert_temp(property_id, property));

    let local_time_us = workspace
        .composition
        .playhead_us
        .saturating_sub(clip_start_us);
    let playhead_inside = (0..clip_duration_us).contains(&local_time_us);
    let frame = us_to_frame(&composition, local_time_us.max(0))
        .min(max_keyframe_frame(&composition, clip_duration_us));
    if !playhead_inside {
        ui.small("Place le curseur dans le calque sélectionné pour poser une clé.");
        return;
    }

    let exact_key = composition
        .keyframes
        .iter()
        .find(|key| key.clip_id == clip_id && key.property == property && key.frame == frame);
    let current_value = evaluate_property(&composition, &clip_id, property, local_time_us);
    let current_interpolation = exact_key
        .map(|key| key.interpolation.clone())
        .unwrap_or_default();
    let (mut shown_value, factor, suffix, minimum, maximum) = value_editor_state(
        property,
        current_value,
        composition.width,
        composition.height,
    );
    let mut value_changed = false;
    ui.horizontal(|ui| {
        ui.label("Valeur");
        value_changed = ui
            .add(
                egui::DragValue::new(&mut shown_value)
                    .range(minimum..=maximum)
                    .speed(if factor == 100.0 { 0.5 } else { 1.0 })
                    .suffix(suffix),
            )
            .on_hover_text("Modifier cette valeur crée ou met à jour une clé à l’image courante.")
            .changed();
        let key_label = if exact_key.is_some() {
            "◆ Supprimer la clé"
        } else {
            "◇ Clé au curseur"
        };
        if ui
            .add_enabled(true, egui::Button::new(key_label))
            .on_hover_text(if exact_key.is_some() {
                format!("Supprimer la clé de l’image {frame}")
            } else {
                format!("Créer une clé à l’image {frame} avec la valeur affichée")
            })
            .clicked()
        {
            if exact_key.is_some() {
                apply_animation_edit(
                    workspace,
                    TimelineEdit::RemoveKeyframe {
                        clip_id: clip_id.clone(),
                        property,
                        frame,
                    },
                    format!("animation:{clip_id}:{property:?}:{frame}"),
                );
            } else {
                commit_keyframe(
                    workspace,
                    &clip_id,
                    property,
                    frame,
                    shown_value / factor,
                    current_interpolation.clone(),
                );
            }
        }
    });
    if value_changed {
        commit_keyframe(
            workspace,
            &clip_id,
            property,
            frame,
            shown_value / factor,
            current_interpolation.clone(),
        );
    }

    let key_count = composition
        .keyframes
        .iter()
        .filter(|key| key.clip_id == clip_id && key.property == property)
        .count();
    ui.small(format!(
        "Image {frame} · {key_count} clé(s) pour {}",
        property.label()
    ));

    ui.add_enabled_ui(exact_key.is_some(), |ui| {
        ui.horizontal(|ui| {
            ui.label("Interpolation");
            let curve_id =
                egui::Id::new(("studio-animation-interpolation", clip_id.as_str(), property));
            let selected_text = interpolation_label(&current_interpolation);
            egui::ComboBox::from_id_salt(curve_id)
                .selected_text(selected_text)
                .show_ui(ui, |ui| {
                    let mut next = current_interpolation.clone();
                    if ui
                        .selectable_value(&mut next, KeyframeInterpolation::Hold, "Maintien")
                        .clicked()
                    {
                        set_interpolation(workspace, &clip_id, property, frame, next);
                    }
                    let mut next = current_interpolation.clone();
                    if ui
                        .selectable_value(&mut next, KeyframeInterpolation::Linear, "Linéaire")
                        .clicked()
                    {
                        set_interpolation(workspace, &clip_id, property, frame, next);
                    }
                    let mut next = current_interpolation.clone();
                    if ui
                        .selectable_value(
                            &mut next,
                            KeyframeInterpolation::CubicBezier {
                                x1: 0.25,
                                y1: 0.1,
                                x2: 0.25,
                                y2: 1.0,
                            },
                            "Bézier cubique",
                        )
                        .clicked()
                    {
                        set_interpolation(workspace, &clip_id, property, frame, next);
                    }
                });
        });

        let mut curve = current_interpolation.clone();
        if let KeyframeInterpolation::CubicBezier { x1, y1, x2, y2 } = &mut curve {
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.small("P1");
                changed |= ui
                    .add(egui::DragValue::new(x1).range(0.0..=1.0).speed(0.01))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(y1).range(-8.0..=8.0).speed(0.02))
                    .changed();
                ui.small("P2");
                changed |= ui
                    .add(egui::DragValue::new(x2).range(0.0..=1.0).speed(0.01))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(y2).range(-8.0..=8.0).speed(0.02))
                    .changed();
            });
            if changed {
                set_interpolation(workspace, &clip_id, property, frame, curve.clone());
            }
        }
        paint_curve(ui, &current_interpolation);
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_keyframe_markers(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    clip: &super::TimelineClip,
    clip_rect: egui::Rect,
    timeline_left: f32,
    start_seconds: f64,
    px_per_second: f64,
) {
    let keyframes = {
        let Some(composition) = workspace.composition.active.as_ref() else {
            return;
        };
        composition
            .keyframes
            .iter()
            .filter(|key| key.clip_id == clip.id)
            .map(|key| {
                (
                    key.keyframe_id.clone(),
                    key.property,
                    key.frame,
                    clip.start_us
                        .saturating_add(frame_to_us(composition, key.frame)),
                )
            })
            .collect::<Vec<_>>()
    };
    for (keyframe_id, property, frame, key_time_us) in keyframes {
        let key_seconds = key_time_us as f64 / 1_000_000.0;
        let x = timeline_left + ((key_seconds - start_seconds) * px_per_second) as f32;
        if x < clip_rect.left() || x > clip_rect.right() {
            continue;
        }
        let lane = property_lane(property);
        let center = egui::pos2(x, clip_rect.bottom() - 6.0 - lane as f32 * 6.0);
        let color = property_color(property);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(center.x, center.y - 4.5),
                egui::pos2(center.x + 4.5, center.y),
                egui::pos2(center.x, center.y + 4.5),
                egui::pos2(center.x - 4.5, center.y),
            ],
            color,
            egui::Stroke::new(0.8, TEXTURE_TINT()),
        ));
        let marker_response = ui.interact(
            egui::Rect::from_center_size(center, egui::vec2(12.0, 12.0)),
            egui::Id::new(("studio-keyframe", keyframe_id.as_str())),
            egui::Sense::click(),
        );
        marker_response.clone().on_hover_cursor(if marker_response.dragged() {
            egui::CursorIcon::Grabbing
        } else {
            egui::CursorIcon::PointingHand
        });
        if marker_response.clicked() {
            workspace.composition.select_timeline_clip(&clip.id);
            workspace.composition.set_playhead_us(key_time_us);
            ctx.data_mut(|data| {
                data.insert_temp(
                    egui::Id::new(("studio-animation-property", clip.id.as_str())),
                    property,
                )
            });
        }
        marker_response.on_hover_text(format!("{} · image {frame}", property.label()));
    }
}

fn commit_keyframe(
    workspace: &mut StudioWorkspace,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
    value: f64,
    interpolation: KeyframeInterpolation,
) {
    apply_animation_edit(
        workspace,
        TimelineEdit::SetKeyframe {
            clip_id: clip_id.to_owned(),
            property,
            frame,
            value,
            interpolation,
        },
        format!("animation:{clip_id}:{property:?}:{frame}"),
    );
}

fn set_interpolation(
    workspace: &mut StudioWorkspace,
    clip_id: &str,
    property: AnimationProperty,
    frame: u32,
    interpolation: KeyframeInterpolation,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let Some(key) = composition
        .keyframes
        .iter()
        .find(|key| key.clip_id == clip_id && key.property == property && key.frame == frame)
    else {
        workspace.composition.error =
            Some("Ajoute une clé à cette image avant de modifier sa courbe.".into());
        return;
    };
    let value = key.value;
    commit_keyframe(workspace, clip_id, property, frame, value, interpolation);
}

fn apply_animation_edit(workspace: &mut StudioWorkspace, edit: TimelineEdit, undo_key: String) {
    let Some(mut candidate) = workspace.composition.active.clone() else {
        return;
    };
    if let Err(error) = candidate.apply_timeline_edit(&edit) {
        workspace.composition.error = Some(error);
        return;
    }
    workspace.composition.snapshot_undo_coalesced(&undo_key);
    workspace.composition.active = Some(candidate);
    workspace.composition.mark_changed();
}

fn value_editor_state(
    property: AnimationProperty,
    value: f64,
    width: u32,
    height: u32,
) -> (f64, f64, &'static str, f64, f64) {
    match property {
        AnimationProperty::PositionX => (
            value,
            1.0,
            " px",
            -f64::from(width) * 8.0,
            f64::from(width) * 8.0,
        ),
        AnimationProperty::PositionY => (
            value,
            1.0,
            " px",
            -f64::from(height) * 8.0,
            f64::from(height) * 8.0,
        ),
        AnimationProperty::ScaleX | AnimationProperty::ScaleY => (value, 1.0, " ×", 0.0, 20.0),
        AnimationProperty::RotationDegrees => (value, 1.0, " °", -36_000.0, 36_000.0),
        AnimationProperty::Opacity => (value * 100.0, 100.0, " %", 0.0, 100.0),
    }
}

fn clip_range(composition: &Composition, clip_id: &str) -> Option<(i64, i64, bool)> {
    composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| (clip.start_us, clip.duration_us, false))
        .or_else(|| {
            composition
                .image_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us, false))
        })
        .or_else(|| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| (clip.start_us, clip.duration_us, true))
        })
}

fn interpolation_label(interpolation: &KeyframeInterpolation) -> &'static str {
    match interpolation {
        KeyframeInterpolation::Hold => "Maintien",
        KeyframeInterpolation::Linear => "Linéaire",
        KeyframeInterpolation::CubicBezier { .. } => "Bézier cubique",
    }
}

fn paint_curve(ui: &mut egui::Ui, interpolation: &KeyframeInterpolation) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 70.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(RADIUS_PANEL), INPUT_BG());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(RADIUS_PANEL),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    let graph = rect.shrink2(egui::vec2(8.0, 7.0));
    painter.line_segment(
        [graph.left_bottom(), graph.right_top()],
        egui::Stroke::new(1.0, GRID()),
    );
    let mut points = (0..=32)
        .map(|index| {
            let t = index as f64 / 32.0;
            let progress = interpolation.progress(t).clamp(-0.2, 1.2);
            egui::pos2(
                graph.left() + graph.width() * t as f32,
                graph.bottom() - graph.height() * progress as f32,
            )
        })
        .collect::<Vec<_>>();
    if matches!(interpolation, KeyframeInterpolation::Hold) {
        points.push(graph.right_bottom());
        points.push(graph.right_top());
    }
    painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, ACCENT())));
    if let KeyframeInterpolation::CubicBezier { x1, y1, x2, y2 } = interpolation {
        let p0 = graph.left_bottom();
        let p3 = graph.right_top();
        let p1 = egui::pos2(
            graph.left() + graph.width() * *x1 as f32,
            graph.bottom() - graph.height() * *y1 as f32,
        );
        let p2 = egui::pos2(
            graph.left() + graph.width() * *x2 as f32,
            graph.bottom() - graph.height() * *y2 as f32,
        );
        painter.line_segment([p0, p1], egui::Stroke::new(1.0, TEXT_MUTED()));
        painter.line_segment([p3, p2], egui::Stroke::new(1.0, TEXT_MUTED()));
        painter.circle_filled(p1, 3.0, TEXTURE_TINT());
        painter.circle_filled(p2, 3.0, TEXTURE_TINT());
    }
}

fn property_lane(property: AnimationProperty) -> usize {
    match property {
        AnimationProperty::PositionX => 0,
        AnimationProperty::PositionY => 1,
        AnimationProperty::ScaleX => 2,
        AnimationProperty::ScaleY => 3,
        AnimationProperty::RotationDegrees => 4,
        AnimationProperty::Opacity => 5,
    }
}

fn property_color(property: AnimationProperty) -> egui::Color32 {
    match property {
        AnimationProperty::PositionX | AnimationProperty::PositionY => KEYFRAME_POSITION(),
        AnimationProperty::ScaleX | AnimationProperty::ScaleY => KEYFRAME_SCALE(),
        AnimationProperty::RotationDegrees => KEYFRAME_ROTATION(),
        AnimationProperty::Opacity => KEYFRAME_OPACITY(),
    }
}
