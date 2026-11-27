//! Barre d'onglets unifiée des panneaux gauches de l'atelier Studio.
//!
//! Le modèle visuel vient de Montage vidéo : fond `PANEL_HEADER()`, pleine
//! largeur, 38 pt de haut, libellé actif en `ACCENT()` souligné de 2 pt, puis
//! séparateur `SEPARATOR()` de 1 pt. Quand le panneau est trop étroit, la barre
//! défile horizontalement au lieu de revenir à la ligne.

use super::{editing_studio_theme as theme, egui};

pub(super) const TAB_BAR_HEIGHT: f32 = 38.0;

pub(super) struct StudioTabItem<'a, T: Copy + Eq> {
    pub value: T,
    pub label: &'a str,
    pub tooltip: Option<&'a str>,
}

fn tab_button_width(ui: &egui::Ui, label: &str, share: f32, font_id: egui::FontId) -> f32 {
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, theme::TEXT())
        .size()
        .x;
    share.max(text_width + ui.spacing().button_padding.x * 2.0 + 8.0)
}

/// Barre d'onglets unifiée d'en-tête de panneau gauche (pleine largeur, 38 pt,
/// soulignement actif + séparateur).
/// Retourne `(onglet_cliqué, hauteur_barre)`.
pub(super) fn studio_panel_tab_bar<T: Copy + Eq>(
    ui: &mut egui::Ui,
    id_salt: &str,
    items: &[StudioTabItem<'_, T>],
    active: Option<T>,
) -> (Option<T>, f32) {
    let inner_width = ui.available_width().max(0.0);
    let mut clicked: Option<T> = None;

    let tab_bar = egui::Frame::new().fill(theme::PANEL_HEADER()).show(ui, |ui| {
        ui.set_width(inner_width);
        ui.set_max_width(inner_width);
        egui::ScrollArea::horizontal()
            .id_salt(id_salt)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.set_min_width(inner_width);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let count = items.len().max(1) as f32;
                    let tab_share = (inner_width / count).max(0.0);
                    let font_id = egui::TextStyle::Small.resolve(ui.style());

                    for item in items {
                        let selected = active == Some(item.value);
                        let button_width =
                            tab_button_width(ui, item.label, tab_share, font_id.clone());
                        let mut rich = egui::RichText::new(item.label).small();
                        rich = if selected {
                            rich.strong().color(theme::ACCENT())
                        } else {
                            rich.color(theme::TEXT())
                        };

                        let mut response = ui.add_sized(
                            egui::vec2(button_width, TAB_BAR_HEIGHT),
                            egui::Button::new(rich).frame(false),
                        );
                        if let Some(tip) = item.tooltip {
                            response = response.on_hover_text(tip);
                        }
                        if response.clicked() {
                            clicked = Some(item.value);
                        }
                        if selected {
                            ui.painter().line_segment(
                                [
                                    response.rect.left_bottom() - egui::vec2(0.0, 1.0),
                                    response.rect.right_bottom() - egui::vec2(0.0, 1.0),
                                ],
                                egui::Stroke::new(2.0, theme::ACCENT()),
                            );
                        }
                    }
                });
            });
    });

    let divider_y = tab_bar.response.rect.bottom();
    ui.painter().line_segment(
        [
            egui::pos2(tab_bar.response.rect.left(), divider_y),
            egui::pos2(tab_bar.response.rect.right(), divider_y),
        ],
        egui::Stroke::new(1.0, theme::SEPARATOR()),
    );

    (clicked, tab_bar.response.rect.height())
}

/// Enveloppe standard du contenu sous la barre d'onglets quand le panneau
/// externe a `inner_margin(0)`.
pub(super) fn studio_panel_body(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 6,
            bottom: 8,
        })
        .show(ui, add_contents);
}
