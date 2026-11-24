//! Messages de rendu visibles depuis le popover Contexte actif du Studio.

use super::editing_studio_theme::{ACCENT, ERROR, PANEL, SEPARATOR, TEXT, TEXT_MUTED};
use eframe::egui;

pub(super) fn composition_render_messages_ui(
    ui: &mut egui::Ui,
    workspace: &crate::editing_studio::Workspace,
) {
    ui.label(
        egui::RichText::new("MESSAGES DU STUDIO")
            .size(10.5)
            .strong()
            .color(crate::ui_theme::accent(ui)),
    );
    ui.add_space(6.0);

    let Some(status) = workspace
        .composition_render
        .status_for_project(&workspace.project_id)
    else {
        if workspace
            .composition_render
            .running_for_other_project(&workspace.project_id)
        {
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(7))
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new("RENDU D’UN AUTRE PROJET")
                                .size(10.0)
                                .strong()
                                .color(ACCENT()),
                        );
                    });
                    ui.add_space(3.0);
                    ui.label(
                        "Un rendu d’un autre projet est encore actif. Attends sa fin avant d’en lancer un nouveau.",
                    );
                });
            return;
        }
        ui.label(egui::RichText::new("Aucun message récent.").color(TEXT_MUTED()));
        return;
    };

    let render_is_active = workspace.composition_render.running();
    let (title, title_color) = if status.error.is_some() {
        ("ÉCHEC DU RENDU", ERROR())
    } else if render_is_active {
        ("RENDU EN COURS", ACCENT())
    } else if status.completed_version.is_some() {
        ("RENDU TERMINÉ", ACCENT())
    } else if status.message.to_lowercase().contains("annulé") {
        ("RENDU ANNULÉ", TEXT_MUTED())
    } else if status.message.to_lowercase().contains("aperçu") {
        ("APERÇU PRÊT", ACCENT())
    } else {
        ("ÉTAT DU RENDU", TEXT_MUTED())
    };

    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if render_is_active {
                    ui.spinner();
                }
                ui.label(egui::RichText::new(title).size(10.0).strong().color(title_color));
            });
            ui.add_space(3.0);
            ui.label(egui::RichText::new(&status.message).color(TEXT()));

            if render_is_active {
                ui.add(
                    egui::ProgressBar::new(status.progress.clamp(0.0, 1.0))
                        .show_percentage(),
                );
            }
            if let Some(error) = &status.error {
                ui.add_space(3.0);
                ui.colored_label(ERROR(), error);
            }
            if let Some(version) = &status.completed_version {
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(format!("Version {}", version.version_number))
                        .small()
                        .color(ACCENT()),
                );
                ui.small("Le fichier vidéo et son reçu restent enregistrés dans le dossier du montage. La version est aussi disponible dans Bibliothèque → Rendus.");
            }
        });
}
