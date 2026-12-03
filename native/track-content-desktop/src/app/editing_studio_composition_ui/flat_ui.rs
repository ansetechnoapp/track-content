//! Primitives visuelles « à plat » de l'inspecteur : aucune carte imbriquée,
//! sections séparées par un filet de 1 px, grille libellé / valeur pleine largeur.

use eframe::egui;

use super::super::editing_studio_theme::*;
use crate::editing_studio::{
    Composition, CompositionAspectRatio, CompositionEditorState,
};

pub(super) const ROW_HEIGHT: f32 = 26.0;
pub(super) const LABEL_COLUMN: f32 = 118.0;
#[allow(dead_code)]
pub(super) const SIDE_PADDING: f32 = 12.0;

/// Barre d'onglets plate : hauteur fixe, filet inférieur continu,
/// soulignement cyan sous l'onglet actif. Retourne l'onglet cliqué.
#[allow(dead_code)]
pub(super) fn flush_tab_bar(ui: &mut egui::Ui, tabs: &[&str], active: usize) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, PANEL_HEADER());
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let mut clicked = None;
    let mut x = rect.left() + SIDE_PADDING;
    for (index, tab) in tabs.iter().enumerate() {
        let is_active = index == active;
        let galley = painter.layout_no_wrap(
            (*tab).to_owned(),
            ui_font(ui.ctx(), TEXT_SMALL + 1.0),
            if is_active { TEXT() } else { TEXT_MUTED() },
        );
        let tab_rect = egui::Rect::from_min_size(
            egui::pos2(x, rect.top()),
            egui::vec2(galley.size().x, rect.height()),
        );
        let response = ui.interact(
            tab_rect.expand2(egui::vec2(6.0, 0.0)),
            ui.id().with(("flat-tab", index)),
            egui::Sense::click(),
        );
        let color = if is_active {
            TEXT()
        } else if response.hovered() {
            TEXT_ICON()
        } else {
            TEXT_MUTED()
        };
        painter.galley(
            egui::pos2(x, rect.center().y - galley.size().y * 0.5),
            galley.clone(),
            color,
        );
        if is_active {
            painter.line_segment(
                [
                    egui::pos2(tab_rect.left(), rect.bottom() - 1.0),
                    egui::pos2(tab_rect.right(), rect.bottom() - 1.0),
                ],
                egui::Stroke::new(2.0, ACCENT()),
            );
        }
        if response.clicked() {
            clicked = Some(index);
        }
        x += galley.size().x + 22.0;
    }
    clicked
}

/// Titre de section discret, précédé d'un filet si ce n'est pas la première section.
pub(super) fn section_header(ui: &mut egui::Ui, title: &str, first: bool) {
    if !first {
        ui.add_space(8.0);
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 1.0),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::ZERO,
            alpha(SEPARATOR(), 150),
        );
    }
    ui.add_space(if first { 10.0 } else { 8.0 });
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(TEXT_TINY)
            .strong()
            .color(TEXT_MUTED()),
    );
    ui.add_space(4.0);
}

/// Ligne libellé (colonne fixe, grisée) / valeur (pleine largeur restante).
pub(super) fn text_row(ui: &mut egui::Ui, label: &str, value: &str, value_color: egui::Color32) {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        ui_font(ui.ctx(), TEXT_SMALL),
        TEXT_MUTED(),
    );
    let value_left = rect.left() + LABEL_COLUMN;
    let galley = painter.layout(
        value.to_owned(),
        ui_font(ui.ctx(), TEXT_SMALL + 0.5),
        value_color,
        (rect.right() - value_left).max(10.0),
    );
    painter.galley(
        egui::pos2(value_left, rect.center().y - galley.size().y * 0.5),
        galley.clone(),
        value_color,
    );
    if galley.size().x > rect.right() - value_left {
        response.on_hover_text(value);
    }
}

/// Vue « Détails » affichée quand aucun clip n'est sélectionné.
pub(super) fn project_details(
    ui: &mut egui::Ui,
    editor: &mut CompositionEditorState,
    title: &str,
) {
    let Some(composition) = editor.active.as_ref() else {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Aucun montage actif")
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );
        });
        return;
    };
    let (current_aspect, display_width, display_height) = project_format_display(composition);
    let mut selected_aspect = current_aspect;
    let fps = composition.fps_num as f32 / composition.fps_den.max(1) as f32;
    let total_clips = composition.video_clips.len()
        + composition.image_clips.len()
        + composition.text_clips.len()
        + composition.audio_clips.len()
        + composition.quiz_clips.len();
    let media_count = composition
        .video_clips
        .iter()
        .map(|c| c.asset_id.as_str())
        .chain(composition.image_clips.iter().map(|c| c.asset_id.as_str()))
        .chain(composition.audio_clips.iter().map(|c| c.asset_id.as_str()))
        .collect::<std::collections::HashSet<_>>()
        .len();

    section_header(ui, "Spécifications", true);
    text_row(ui, "Nom", title, TEXT());
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(LABEL_COLUMN, ROW_HEIGHT),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new("Format & Ratio")
                        .size(TEXT_SMALL)
                        .color(TEXT_MUTED()),
                );
            },
        );
        ui.add_enabled_ui(!editor.read_only() && !editor.media_import_pending(), |ui| {
            ui.selectable_value(
                &mut selected_aspect,
                Some(CompositionAspectRatio::Landscape16x9),
                "16:9 Paysage",
            );
            ui.selectable_value(
                &mut selected_aspect,
                Some(CompositionAspectRatio::Portrait9x16),
                "9:16 Vertical",
            );
            if current_aspect.is_none() {
                ui.small("Format personnalisé conservé").on_hover_text(
                    "Le ratio et la résolution existants sont conservés jusqu’au choix d’un format pris en charge.",
                );
            }
        });
    });
    text_row(
        ui,
        "Résolution",
        &format!("{display_width} × {display_height} px"),
        TEXT(),
    );
    text_row(ui, "Cadence", &format!("{fps:.2} i/s"), TEXT());
    text_row(ui, "Espace couleur", "Rec. 709 SDR", TEXT());

    section_header(ui, "Ressources & Structure", false);
    text_row(
        ui,
        "Pistes configurées",
        &format!("{} pistes", composition.tracks.len()),
        TEXT(),
    );
    text_row(
        ui,
        "Éléments timeline",
        &format!("{total_clips} éléments"),
        TEXT(),
    );
    text_row(
        ui,
        "Rushs & Médias",
        &format!("{media_count} utilisés"),
        TEXT(),
    );
    let duration_sec = composition.duration_us() as f64 / 1_000_000.0;
    let mins = (duration_sec / 60.0).floor() as u32;
    let secs = duration_sec % 60.0;
    text_row(ui, "Durée totale", &format!("{mins:02}:{secs:06.3}"), TEXT());
    text_row(ui, "Moteur de rendu", "HyperFrames (WebGL 2)", TEXT());

    apply_selected_aspect_ratio(editor, current_aspect, selected_aspect);
}

fn apply_selected_aspect_ratio(
    editor: &mut CompositionEditorState,
    current_aspect: Option<CompositionAspectRatio>,
    selected_aspect: Option<CompositionAspectRatio>,
) -> bool {
    if selected_aspect != current_aspect
        && let Some(aspect_ratio) = selected_aspect
    {
        editor.set_aspect_ratio_and_relayout_templates(aspect_ratio)
    } else {
        false
    }
}

fn project_format_display(
    composition: &Composition,
) -> (Option<CompositionAspectRatio>, u32, u32) {
    let aspect = composition
        .aspect_ratio
        .or_else(|| CompositionAspectRatio::from_dimensions(composition.width, composition.height));
    let (width, height) = aspect.map_or(
        (composition.width, composition.height),
        |aspect| aspect.dimensions_for(composition.width, composition.height),
    );
    (aspect, width, height)
}

#[cfg(test)]
mod project_format_display_tests {
    use super::*;
    use serde_json::Map;

    #[test]
    fn unsupported_existing_ratio_keeps_its_resolution_and_has_no_supported_selection() {
        let mut composition = Composition::blank("project", "Ratio personnalisé");
        composition.width = 1440;
        composition.height = 1080;
        composition.aspect_ratio = None;

        assert_eq!(project_format_display(&composition), (None, 1440, 1080));
    }

    #[test]
    fn details_panel_format_switch_relayouts_templates_and_supports_undo() {
        let composition = Composition::blank_with_aspect_ratio(
            "details-format-test",
            "Format Détails",
            CompositionAspectRatio::Landscape16x9,
        );
        let mut editor = CompositionEditorState::default();
        editor.project_id = "details-format-test".to_owned();
        editor.active = Some(composition);
        assert!(editor.drop_motion_template_on_timeline(
            "quiz-scoreboard-express",
            None,
            0,
            &Map::new(),
        ));
        let question_id = editor.active.as_ref().unwrap().template_instances[0]
            .role_clip_ids["question_text"][0]
            .clone();
        let question_x = |editor: &CompositionEditorState| {
            editor
                .active
                .as_ref()
                .unwrap()
                .text_clips
                .iter()
                .find(|clip| clip.clip_id == question_id)
                .unwrap()
                .x_percent
        };
        assert_eq!(question_x(&editor), 74.0);

        assert!(!apply_selected_aspect_ratio(
            &mut editor,
            Some(CompositionAspectRatio::Landscape16x9),
            Some(CompositionAspectRatio::Landscape16x9),
        ));
        assert!(apply_selected_aspect_ratio(
            &mut editor,
            Some(CompositionAspectRatio::Landscape16x9),
            Some(CompositionAspectRatio::Portrait9x16),
        ));
        assert_eq!(question_x(&editor), 50.0);

        editor.undo();
        assert_eq!(question_x(&editor), 74.0);
    }
}
