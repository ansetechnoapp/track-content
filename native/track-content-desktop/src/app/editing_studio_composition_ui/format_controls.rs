use crate::editing_studio::{
    CompositionAspectRatio, MediaFitMode, TimelineEdit, Workspace as StudioWorkspace,
};

use super::egui;

pub(super) fn creation_format_selector(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    project_id: &str,
) -> CompositionAspectRatio {
    let id = egui::Id::new(("studio-new-composition-aspect-ratio", project_id));
    let mut selected = ctx
        .data_mut(|data| data.get_temp::<CompositionAspectRatio>(id))
        .unwrap_or_default();
    ui.label(
        egui::RichText::new("FORMAT DE SORTIE")
            .small()
            .strong()
            .color(super::ACCENT),
    );
    ui.small("Le premier média ne remplacera pas ce choix.");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let card_width =
            ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).clamp(128.0, 220.0);
        if aspect_ratio_card(
            ui,
            card_width,
            selected == CompositionAspectRatio::Landscape16x9,
            CompositionAspectRatio::Landscape16x9,
            "Paysage",
            "Vidéo horizontale",
        ) {
            selected = CompositionAspectRatio::Landscape16x9;
        }
        if aspect_ratio_card(
            ui,
            card_width,
            selected == CompositionAspectRatio::Portrait9x16,
            CompositionAspectRatio::Portrait9x16,
            "Vertical",
            "Vidéo verticale",
        ) {
            selected = CompositionAspectRatio::Portrait9x16;
        }
    });
    ctx.data_mut(|data| data.insert_temp(id, selected));
    ui.small("Le cadrage de chaque clip pourra être ajusté ensuite.");
    selected
}

fn aspect_ratio_card(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    ratio: CompositionAspectRatio,
    title: &str,
    description: &str,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 76.0), egui::Sense::click());
    let fill = if selected {
        super::PANEL_RAISED
    } else {
        super::PANEL
    };
    let stroke = if selected {
        egui::Stroke::new(1.5, super::ACCENT)
    } else {
        egui::Stroke::new(1.0, super::SEPARATOR)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(8), fill);
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        stroke,
        egui::StrokeKind::Inside,
    );

    let icon_size = match ratio {
        CompositionAspectRatio::Landscape16x9 => egui::vec2(42.0, 26.0),
        CompositionAspectRatio::Portrait9x16 => egui::vec2(21.0, 37.0),
    };
    let icon_rect =
        egui::Rect::from_center_size(egui::pos2(rect.left() + 34.0, rect.center().y), icon_size);
    ui.painter()
        .rect_filled(icon_rect, egui::CornerRadius::same(3), super::PANEL_HEADER);
    ui.painter().rect_stroke(
        icon_rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(
            1.0,
            if selected {
                super::ACCENT
            } else {
                super::SEPARATOR
            },
        ),
        egui::StrokeKind::Inside,
    );

    let text_left = icon_rect.right() + 10.0;
    let text_top = rect.top() + 11.0;
    ui.painter().text(
        egui::pos2(text_left, text_top),
        egui::Align2::LEFT_TOP,
        title,
        egui::FontId::proportional(13.0),
        super::TEXT,
    );
    ui.painter().text(
        egui::pos2(text_left, text_top + 16.0),
        egui::Align2::LEFT_TOP,
        ratio.label().split('·').next().unwrap_or_default().trim(),
        egui::FontId::proportional(12.0),
        super::ACCENT,
    );
    ui.painter().text(
        egui::pos2(text_left, text_top + 34.0),
        egui::Align2::LEFT_TOP,
        description,
        egui::FontId::proportional(10.0),
        super::TEXT_MUTED,
    );
    let marker_center = egui::pos2(rect.right() - 13.0, rect.top() + 12.0);
    if selected {
        ui.painter()
            .circle_filled(marker_center, 6.0, super::ACCENT);
        ui.painter().text(
            marker_center,
            egui::Align2::CENTER_CENTER,
            "✓",
            egui::FontId::proportional(9.0),
            super::PANEL,
        );
    } else {
        ui.painter().circle_stroke(
            marker_center,
            6.0,
            egui::Stroke::new(1.0, super::TEXT_MUTED),
        );
    }
    response
        .on_hover_text(format!("{} · {}", title, ratio.label()))
        .clicked()
}

pub(super) fn preview_format_selector(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    compact: bool,
) {
    let Some((composition_id, current_ratio)) =
        workspace.composition.active.as_ref().map(|composition| {
            (
                composition.composition_id.clone(),
                composition.aspect_ratio.or_else(|| {
                    CompositionAspectRatio::from_dimensions(composition.width, composition.height)
                }),
            )
        })
    else {
        return;
    };

    let mut selected_ratio = None;
    let editable = !workspace.composition.read_only();
    let response = ui.add_enabled_ui(editable, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if !compact {
                ui.label(
                    egui::RichText::new("Format")
                        .size(12.0)
                        .color(super::TEXT_MUTED),
                );
            }
            egui::ComboBox::from_id_salt(("studio-preview-output-format", composition_id))
                .selected_text(current_ratio.map_or_else(
                    || "Perso.".to_owned(),
                    |ratio| match ratio {
                        CompositionAspectRatio::Landscape16x9 => "16:9".to_owned(),
                        CompositionAspectRatio::Portrait9x16 => "9:16".to_owned(),
                    },
                ))
                .width(if compact { 68.0 } else { 72.0 })
                .show_ui(ui, |ui| {
                    for ratio in CompositionAspectRatio::ALL {
                        if ui
                            .selectable_label(current_ratio == Some(ratio), ratio.label())
                            .clicked()
                        {
                            selected_ratio = Some(ratio);
                        }
                    }
                    ui.small("Change le canevas et le rendu final.");
                });
        });
    });
    if !editable {
        response
            .response
            .on_hover_text("Le montage est en lecture seule.");
    }

    if editable && let Some(aspect_ratio) = selected_ratio {
        workspace
            .composition
            .apply_edit(TimelineEdit::SetAspectRatio { aspect_ratio });
    }
}

pub(super) fn preview_video_fit_selector(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    compact: bool,
) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let selected_clip_id = workspace.composition.selected_clip_id.as_deref();
    let selected_video = selected_clip_id.and_then(|selected| {
        composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == selected)
    });
    let target_clip_ids = if let Some(clip) = selected_video {
        vec![clip.clip_id.clone()]
    } else {
        composition
            .video_clips
            .iter()
            .map(|clip| clip.clip_id.clone())
            .collect::<Vec<_>>()
    };
    let mut modes = target_clip_ids
        .iter()
        .map(|clip_id| composition.video_fit_mode(clip_id));
    let current_fit_mode = modes
        .next()
        .filter(|first| modes.all(|mode| mode == *first));
    let any_target_track_locked = composition.video_clips.iter().any(|clip| {
        target_clip_ids.iter().any(|target| target == &clip.clip_id)
            && composition.track_is_locked(&clip.track_id)
    });
    let can_edit = !target_clip_ids.is_empty()
        && !workspace.composition.read_only()
        && !any_target_track_locked;
    let composition_id = composition.composition_id.clone();
    let scope_id = selected_video.map_or("all-videos", |clip| clip.clip_id.as_str());
    let mut selected_fit_mode = current_fit_mode.unwrap_or_default();
    let mut fit_mode_selected = false;
    let enabled_response = ui.add_enabled_ui(can_edit, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if !compact {
                ui.label(
                    egui::RichText::new("Vidéo")
                        .size(12.0)
                        .color(super::TEXT_MUTED),
                );
            }
            egui::ComboBox::from_id_salt((
                "studio-preview-video-fit-mode",
                composition_id,
                scope_id,
            ))
            .selected_text(if target_clip_ids.is_empty() {
                if compact { "—" } else { "Aucune vidéo" }
            } else {
                current_fit_mode.map_or("Mixte", MediaFitMode::label)
            })
            .width(if compact { 82.0 } else { 104.0 })
            .show_ui(ui, |ui| {
                for fit_mode in MediaFitMode::ALL {
                    let response =
                        ui.selectable_label(current_fit_mode == Some(fit_mode), fit_mode.label());
                    if response.clicked() {
                        selected_fit_mode = fit_mode;
                        fit_mode_selected = true;
                    }
                }
            });
        });
    });
    if target_clip_ids.is_empty() {
        enabled_response
            .response
            .on_hover_text("Ajoute une vidéo pour choisir son adaptation au cadre.");
    } else if !can_edit {
        enabled_response.response.on_hover_text(
            "Déverrouille les pistes vidéo ciblées et quitte le mode lecture seule pour modifier le cadrage.",
        );
    } else if selected_video.is_some() {
        enabled_response.response.on_hover_text(
            "Ajuster conserve toute l’image. Remplir couvre le cadre. Échelle et position restent réglables dans l’Inspecteur.",
        );
    } else {
        enabled_response.response.on_hover_text(
            "Ajuste toutes les vidéos de la composition. Sélectionne une vidéo pour changer son cadrage seul.",
        );
    }

    if fit_mode_selected
        && current_fit_mode != Some(selected_fit_mode)
        && !target_clip_ids.is_empty()
    {
        let edits = target_clip_ids
            .into_iter()
            .map(|clip_id| TimelineEdit::SetFitMode {
                clip_id,
                fit_mode: selected_fit_mode,
            })
            .collect::<Vec<_>>();
        workspace.composition.apply_edits(&edits);
    }
}

pub(super) const fn preview_header_width(compact: bool) -> f32 {
    if compact { 176.0 } else { 280.0 }
}
