//! Jetons partagés de la coque Studio : capsule de la barre de titre et panneau latéral Codex.
//! Valeurs mesurées dans la maquette validée du 19 novembre 2026 — voir
//! design/native-desktop-mockups/studio-titlebar-sidebar-codex-2026-11-19/implementation-spec.md.

use super::egui;

pub(super) const TITLEBAR_CAPSULE_BG: egui::Color32 = egui::Color32::from_rgb(40, 40, 46);
pub(super) const TITLEBAR_CAPSULE_STROKE: egui::Color32 = egui::Color32::from_rgb(54, 54, 62);

pub(super) const SIDEBAR_BG: egui::Color32 = egui::Color32::from_rgb(23, 25, 28);
pub(super) const ROW_HOVER_BG: egui::Color32 = egui::Color32::from_rgb(42, 47, 53);
pub(super) const ACTIVE_CAPSULE_BG: egui::Color32 = egui::Color32::from_rgb(20, 57, 61);
pub(super) const ACTIVE_CAPSULE_STROKE: egui::Color32 = egui::Color32::from_rgb(8, 110, 119);
pub(super) const PROJECT_ROW_BG: egui::Color32 = egui::Color32::from_rgb(35, 39, 44);
pub(super) const PROJECT_ROW_STROKE: egui::Color32 = egui::Color32::from_rgb(54, 60, 67);
pub(super) const PRIMARY_BUTTON_BG: egui::Color32 = egui::Color32::from_rgb(35, 39, 44);
pub(super) const PRIMARY_BUTTON_STROKE: egui::Color32 = egui::Color32::from_rgb(54, 60, 67);

pub(super) const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 193, 205);
pub(super) const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(240, 240, 245);
pub(super) const TEXT_SECONDARY: egui::Color32 = egui::Color32::from_rgb(160, 169, 178);
pub(super) const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(145, 153, 161);
pub(super) const SEPARATOR: egui::Color32 = egui::Color32::from_rgb(54, 60, 67);

pub(super) const CAPSULE_RADIUS: egui::CornerRadius = egui::CornerRadius::same(6);
pub(super) const VIEW_ROW_HEIGHT: f32 = 31.0;
pub(super) const PROJECT_ROW_HEIGHT: f32 = 28.0;
pub(super) const PRIMARY_BUTTON_HEIGHT: f32 = 32.0;
/// Largeur réservée à droite de la barre de titre pour le bloc d'actions du Studio
/// (état d'enregistrement, compteur Copilote, menu des vues, export). Estimation
/// bornée par les libellés réels : « Copilote · 999 » est le plus long des quatre.
pub(super) const TITLEBAR_STUDIO_ACTIONS_WIDTH: f32 = 440.0;

/// Libellé de section peint (VUES DU STUDIO, PROJETS) : aucun widget, donc aucun vol de hit-test.
pub(super) fn sidebar_section_label(ui: &mut egui::Ui, text: &str) {
    let width = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 18.0), egui::Sense::hover());
    ui.painter().text(
        rect.left_top(),
        egui::Align2::LEFT_TOP,
        text,
        super::editing_studio_theme::ui_font(ui.ctx(), 10.0),
        TEXT_MUTED,
    );
}

/// Ligne cliquable pleine largeur de la sidebar : capsule active à liseré cyan, icône peinte
/// et libellé tronqué. Les enfants sont peints, jamais ajoutés comme widgets, pour que le
/// hit-test reste sur la rect allouée (dernier rect enregistré gagne sous egui).
pub(super) fn sidebar_row_ui(
    ui: &mut egui::Ui,
    icon: Option<crate::shell_icons::Icon>,
    text: &str,
    active: bool,
    height: f32,
) -> egui::Response {
    sidebar_row_ui_with_fill(
        ui,
        icon,
        text,
        active,
        height,
        ACTIVE_CAPSULE_BG,
        ACTIVE_CAPSULE_STROKE,
    )
}

/// Variante de `sidebar_row_ui` avec capsule d'état actif personnalisée (fond et liseré).
pub(super) fn sidebar_row_ui_with_fill(
    ui: &mut egui::Ui,
    icon: Option<crate::shell_icons::Icon>,
    text: &str,
    active: bool,
    height: f32,
    active_fill: egui::Color32,
    active_stroke: egui::Color32,
) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if active {
        ui.painter().rect_filled(rect, CAPSULE_RADIUS, active_fill);
        ui.painter().rect_stroke(
            rect,
            CAPSULE_RADIUS,
            egui::Stroke::new(1.0, active_stroke),
            egui::StrokeKind::Inside,
        );
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                rect.left_top(),
                egui::pos2(rect.left() + 3.0, rect.bottom()),
            ),
            egui::CornerRadius {
                nw: 6,
                sw: 6,
                ..Default::default()
            },
            ACCENT,
        );
        ui.painter().circle_filled(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            3.0,
            ACCENT,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(rect, CAPSULE_RADIUS, ROW_HOVER_BG);
    }

    let text_color = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
    let icon_left = rect.left() + (if active { 9.0 } else { 12.0 });
    let icon_size = 15.0;
    if let Some(icon) = icon {
        crate::shell_icons::paint(
            ui.painter(),
            egui::Rect::from_min_size(
                egui::pos2(icon_left, rect.center().y - icon_size / 2.0),
                egui::vec2(icon_size, icon_size),
            ),
            icon,
            if active { ACCENT } else { TEXT_SECONDARY },
        );
    }
    let text_x = icon.map_or(rect.left() + 12.0, |_| icon_left + icon_size + 8.0);
    let right_reserve = if active { 20.0 } else { 8.0 };
    let galley = super::native_titlebar::truncate_single_line(
        ui.painter(),
        text,
        if active {
            super::editing_studio_theme::bold_font(ui.ctx(), 12.5)
        } else {
            super::editing_studio_theme::ui_font(ui.ctx(), 12.5)
        },
        text_color,
        (rect.right() - text_x - right_reserve).max(1.0),
    );
    ui.painter().galley(
        egui::pos2(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        text_color,
    );

    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, active, text.to_owned())
    });
    response
}

/// Bouton peint de la sidebar : `text` nul donne un bouton carré réservé aux icônes.
pub(super) fn sidebar_button_ui(
    ui: &mut egui::Ui,
    icon: crate::shell_icons::Icon,
    text: Option<&str>,
    size: egui::Vec2,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        ACTIVE_CAPSULE_BG
    } else {
        PRIMARY_BUTTON_BG
    };
    ui.painter().rect_filled(rect, CAPSULE_RADIUS, fill);
    ui.painter().rect_stroke(
        rect,
        CAPSULE_RADIUS,
        egui::Stroke::new(1.0, PRIMARY_BUTTON_STROKE),
        egui::StrokeKind::Inside,
    );

    let icon_size = 15.0;
    match text {
        Some(label) => {
            crate::shell_icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 10.0, rect.center().y - icon_size / 2.0),
                    egui::vec2(icon_size, icon_size),
                ),
                icon,
                ACCENT,
            );
            let galley = super::native_titlebar::truncate_single_line(
                ui.painter(),
                label,
                super::editing_studio_theme::bold_font(ui.ctx(), 11.0),
                TEXT_PRIMARY,
                (rect.right() - rect.left() - icon_size - 26.0).max(1.0),
            );
            ui.painter().galley(
                egui::pos2(
                    rect.left() + 10.0 + icon_size + 8.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                TEXT_PRIMARY,
            );
        }
        None => {
            let color = if response.hovered() {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            };
            crate::shell_icons::paint(
                ui.painter(),
                egui::Rect::from_min_size(
                    egui::pos2(
                        rect.center().x - icon_size / 2.0,
                        rect.center().y - icon_size / 2.0,
                    ),
                    egui::vec2(icon_size, icon_size),
                ),
                icon,
                color,
            );
        }
    }
    response
}
