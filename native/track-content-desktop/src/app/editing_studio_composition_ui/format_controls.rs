use crate::editing_studio::{
    parse_color, CanvasBackgroundMode, CompositionAspectRatio, MediaFitMode, TimelineEdit,
    Workspace as StudioWorkspace,
};

use super::egui;

fn creation_format_key(project_id: &str) -> egui::Id {
    egui::Id::new(("studio-new-composition-aspect-ratio", project_id))
}

/// Le Hub Projets prépare le format choisi à la création du projet; le premier
/// montage de ce projet démarre dessus, puis le choix reste modifiable.
pub(crate) fn seed_creation_format(
    ctx: &egui::Context,
    project_id: &str,
    aspect_ratio: CompositionAspectRatio,
) {
    ctx.data_mut(|data| data.insert_temp(creation_format_key(project_id), aspect_ratio));
}

pub(super) fn creation_format_selector(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    project_id: &str,
) -> CompositionAspectRatio {
    let id = creation_format_key(project_id);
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
    let selected_visual = selected_clip_id.filter(|selected| {
        composition.video_clips.iter().any(|clip| clip.clip_id == *selected)
            || composition.image_clips.iter().any(|clip| clip.clip_id == *selected)
            || composition.quiz_clips.iter().any(|clip| clip.clip_id == *selected)
    });
    let target_clip_ids = if let Some(clip_id) = selected_visual {
        vec![clip_id.to_owned()]
    } else {
        composition
            .video_clips
            .iter()
            .map(|clip| clip.clip_id.clone())
            .chain(composition.image_clips.iter().map(|clip| clip.clip_id.clone()))
            .chain(composition.quiz_clips.iter().map(|clip| clip.clip_id.clone()))
            .collect::<Vec<_>>()
    };
    let mode_for = |clip_id: &str| match (
        composition.media_fit_mode(clip_id),
        composition.canvas_background_mode(clip_id),
    ) {
        (_, CanvasBackgroundMode::SolidColor) => Some(FramingChoice::SolidColor),
        (MediaFitMode::Cover, _) => Some(FramingChoice::Fill),
        (_, CanvasBackgroundMode::Blur) => Some(FramingChoice::Blur),
        (MediaFitMode::Contain, _) => Some(FramingChoice::Fit),
    };
    let mut modes = target_clip_ids.iter().filter_map(|clip_id| mode_for(clip_id));
    let current_mode = modes.next().filter(|first| modes.all(|mode| mode == *first));
    let any_target_track_locked = target_clip_ids.iter().any(|target| {
        composition
            .video_clips
            .iter()
            .find(|clip| &clip.clip_id == target)
            .map(|clip| &clip.track_id)
            .or_else(|| composition.image_clips.iter().find(|clip| &clip.clip_id == target).map(|clip| &clip.track_id))
            .or_else(|| composition.quiz_clips.iter().find(|clip| &clip.clip_id == target).map(|clip| &clip.track_id))
            .is_some_and(|track_id| composition.track_is_locked(track_id))
    });
    let can_edit = !target_clip_ids.is_empty()
        && !workspace.composition.read_only()
        && !any_target_track_locked;
    let composition_id = composition.composition_id.clone();
    let scope_id = selected_visual.unwrap_or("all-visuals");
    let mut selected_mode = current_mode.unwrap_or(FramingChoice::Fit);
    let mut mode_selected = false;
    let mut background_color_change = None;
    let enabled_response = ui.add_enabled_ui(can_edit, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            egui::ComboBox::from_id_salt((
                "studio-preview-visual-framing-mode",
                composition_id,
                scope_id,
            ))
            .selected_text(current_mode.map_or("Mixte", FramingChoice::label))
            .width(if compact { 105.0 } else { 156.0 })
            .show_ui(ui, |ui| {
                for mode in FramingChoice::ALL {
                    let response = ui.selectable_label(current_mode == Some(mode), mode.label());
                    if response.clicked() {
                        selected_mode = mode;
                        mode_selected = true;
                    }
                }
            });
            if let Some(clip_id) = selected_visual
                && current_mode == Some(FramingChoice::SolidColor)
            {
                let [red, green, blue] = parse_color(composition.canvas_background_color(clip_id))
                    .unwrap_or([11, 32, 48]);
                let mut color = egui::Color32::from_rgb(red, green, blue);
                if ui.color_edit_button_srgba(&mut color).changed() {
                    let color = format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b());
                    background_color_change = Some((clip_id.to_owned(), color));
                }
            }
        });
    });
    if target_clip_ids.is_empty() {
        enabled_response
            .response
            .on_hover_text("Ajoute une vidéo, une image ou un Quiz pour choisir son adaptation au cadre.");
    } else if !can_edit {
        enabled_response.response.on_hover_text(
            "Déverrouille les pistes vidéo ciblées et quitte le mode lecture seule pour modifier le cadrage.",
        );
    } else if selected_visual.is_some() {
        enabled_response.response.on_hover_text(
            "Ajuster conserve toute l’image. Remplir recadre uniformément. Flou remplit le cadre avec une copie floutée; Couleur unie utilise la couleur choisie.",
        );
    } else {
        enabled_response.response.on_hover_text(
            "Applique le cadrage à toutes les vidéos, images et clips Quiz. Sélectionne un élément pour ne modifier que celui-ci.",
        );
    }

    if let Some((clip_id, color)) = background_color_change {
        workspace.composition.apply_edit(TimelineEdit::SetCanvasBackgroundColor {
            clip_id,
            color,
        });
    }

    if mode_selected
        && current_mode != Some(selected_mode)
        && !target_clip_ids.is_empty()
    {
        let edits = target_clip_ids
            .into_iter()
            .map(|clip_id| TimelineEdit::SetFramingMode {
                clip_id,
                fit_mode: selected_mode.fit_mode(),
                background_mode: selected_mode.background_mode(),
            })
            .collect::<Vec<_>>();
        workspace.composition.apply_edits(&edits);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FramingChoice {
    Fit,
    Fill,
    Blur,
    SolidColor,
}

impl FramingChoice {
    const ALL: [Self; 4] = [Self::Fit, Self::Fill, Self::Blur, Self::SolidColor];

    const fn label(self) -> &'static str {
        match self {
            Self::Fit => "Ajuster",
            Self::Fill => "Remplir",
            Self::Blur => "Flou d’arrière-plan",
            Self::SolidColor => "Couleur unie",
        }
    }

    const fn fit_mode(self) -> MediaFitMode {
        match self {
            Self::Fill => MediaFitMode::Cover,
            Self::Fit | Self::Blur | Self::SolidColor => MediaFitMode::Contain,
        }
    }

    const fn background_mode(self) -> CanvasBackgroundMode {
        match self {
            Self::Blur => CanvasBackgroundMode::Blur,
            Self::SolidColor => CanvasBackgroundMode::SolidColor,
            Self::Fit | Self::Fill => CanvasBackgroundMode::None,
        }
    }
}

pub(super) const fn preview_header_width(compact: bool) -> f32 {
    if compact { 154.0 } else { 184.0 }
}
