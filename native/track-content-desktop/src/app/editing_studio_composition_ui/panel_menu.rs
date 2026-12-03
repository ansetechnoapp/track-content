use eframe::egui;

use super::super::app_state::{
    EditingStudioCompositionPanel, EditingStudioTimelineSidebar, EditingStudioUiState,
};
use super::super::editing_studio_theme::{PANEL, RADIUS_PANEL, SEPARATOR, TEXT};

#[derive(Clone, Copy)]
enum PanelChoice {
    Media,
    Text,
    Sequences,
    Skills,
    Template,
    Inspector,
    Library,
}

pub(super) fn timeline_panel_menu_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    size: egui::Vec2,
) {
    let media_selected = editor_ui.timeline_workspace_panel_open
        && editor_ui.timeline_composition_panel == EditingStudioCompositionPanel::Media;
    let text_selected = editor_ui.timeline_workspace_panel_open
        && editor_ui.timeline_composition_panel == EditingStudioCompositionPanel::Text;
    let sequences_selected = editor_ui.timeline_workspace_panel_open
        && editor_ui.timeline_composition_panel == EditingStudioCompositionPanel::Sequences;
    let skills_selected = editor_ui.timeline_workspace_panel_open
        && editor_ui.timeline_composition_panel == EditingStudioCompositionPanel::Skills;
    let template_selected = editor_ui.timeline_workspace_panel_open
        && editor_ui.timeline_composition_panel == EditingStudioCompositionPanel::Template;
    let inspector_selected = editor_ui.timeline_inspector_panel_open;
    let library_selected = editor_ui.library_drawer_open;

    let button_response = ui
        .push_id("timeline-panel-menu", |ui| {
            crate::shell_icons::action_icon_button(
                ui,
                crate::shell_icons::Icon::PanelLayout,
                true,
                "Choisir les panneaux du montage",
                "Panneaux du montage",
                size,
            )
        })
        .inner;
    let popup_open =
        egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&button_response));
    if popup_open {
        ui.painter().rect_stroke(
            button_response.rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, super::super::editing_studio_theme::ACCENT()),
            egui::StrokeKind::Inside,
        );
    }

    let mut action = None;
    egui::Popup::menu(&button_response)
        .align(egui::RectAlign::TOP_END)
        .width(196.0)
        .frame(
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|menu| {
            menu.set_min_width(196.0);
            menu.set_max_width(196.0);
            menu.spacing_mut().item_spacing.y = 4.0;
            menu.spacing_mut().interact_size.y = 30.0;
            menu.label(
                egui::RichText::new("Panneaux")
                    .size(13.0)
                    .strong()
                    .color(TEXT()),
            );
            menu.separator();
            if menu
                .selectable_label(media_selected, egui::RichText::new("Médias").color(TEXT()))
                .on_hover_text("Afficher ou masquer les médias de la composition")
                .clicked()
            {
                action = Some(PanelChoice::Media);
                menu.close();
            }
            if menu
                .selectable_label(text_selected, egui::RichText::new("Texte").color(TEXT()))
                .on_hover_text("Afficher ou masquer les textes de la composition")
                .clicked()
            {
                action = Some(PanelChoice::Text);
                menu.close();
            }
            if menu
                .selectable_label(
                    sequences_selected,
                    egui::RichText::new("Calques").color(TEXT()),
                )
                .on_hover_text("Afficher ou masquer les calques et leur ordre narratif")
                .clicked()
            {
                action = Some(PanelChoice::Sequences);
                menu.close();
            }
            if menu
                .selectable_label(skills_selected, egui::RichText::new("Skills").color(TEXT()))
                .on_hover_text("Afficher ou masquer le catalogue des skills motion design")
                .clicked()
            {
                action = Some(PanelChoice::Skills);
                menu.close();
            }
            if menu
                .selectable_label(template_selected, egui::RichText::new("Templates").color(TEXT()))
                .on_hover_text("Afficher ou masquer les gabarits motion, titres, quiz et leurs briques")
                .clicked()
            {
                action = Some(PanelChoice::Template);
                menu.close();
            }
            if menu
                .selectable_label(
                    inspector_selected,
                    egui::RichText::new("Inspecteur").color(TEXT()),
                )
                .on_hover_text("Afficher ou masquer les propriétés de l’élément sélectionné")
                .clicked()
            {
                action = Some(PanelChoice::Inspector);
                menu.close();
            }
            if menu
                .selectable_label(
                    library_selected,
                    egui::RichText::new("Bibliothèque").color(TEXT()),
                )
                .on_hover_text(if library_selected {
                    "Fermer la bibliothèque du projet"
                } else {
                    "Ouvrir la bibliothèque du projet"
                })
                .clicked()
            {
                action = Some(PanelChoice::Library);
                menu.close();
            }
        });

    match action {
        Some(PanelChoice::Media) => {
            toggle_workspace_panel(editor_ui, EditingStudioCompositionPanel::Media)
        }
        Some(PanelChoice::Text) => {
            toggle_workspace_panel(editor_ui, EditingStudioCompositionPanel::Text)
        }
        Some(PanelChoice::Sequences) => {
            toggle_workspace_panel(editor_ui, EditingStudioCompositionPanel::Sequences)
        }
        Some(PanelChoice::Skills) => {
            toggle_workspace_panel(editor_ui, EditingStudioCompositionPanel::Skills)
        }
        Some(PanelChoice::Template) => {
            toggle_workspace_panel(editor_ui, EditingStudioCompositionPanel::Template)
        }
        Some(PanelChoice::Inspector) => toggle_inspector_panel(editor_ui),
        Some(PanelChoice::Library) => {
            editor_ui.library_drawer_open = !editor_ui.library_drawer_open;
        }
        None => {}
    }
}

fn toggle_workspace_panel(
    editor_ui: &mut EditingStudioUiState,
    panel: EditingStudioCompositionPanel,
) {
    let selected =
        editor_ui.timeline_workspace_panel_open && editor_ui.timeline_composition_panel == panel;
    if selected {
        editor_ui.timeline_workspace_panel_open = false;
        editor_ui.timeline_last_open_sidebar = editor_ui
            .timeline_inspector_panel_open
            .then_some(EditingStudioTimelineSidebar::Inspector);
    } else {
        editor_ui.timeline_workspace_panel_open = true;
        editor_ui.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Workspace);
        editor_ui.timeline_composition_panel = panel;
    }
}

fn toggle_inspector_panel(editor_ui: &mut EditingStudioUiState) {
    if editor_ui.timeline_inspector_panel_open {
        editor_ui.timeline_inspector_panel_open = false;
        editor_ui.timeline_last_open_sidebar = editor_ui
            .timeline_workspace_panel_open
            .then_some(EditingStudioTimelineSidebar::Workspace);
    } else {
        editor_ui.timeline_inspector_panel_open = true;
        editor_ui.timeline_last_open_sidebar = Some(EditingStudioTimelineSidebar::Inspector);
    }
}
