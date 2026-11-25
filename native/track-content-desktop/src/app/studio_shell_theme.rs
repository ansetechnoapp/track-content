//! Jetons partagés de la coque Studio : capsule de la barre de titre et panneau latéral Codex.
//! Valeurs mesurées dans la maquette validée du 19 novembre 2026 — voir
//! design/native-desktop-mockups/studio-titlebar-sidebar-codex-2026-11-19/implementation-spec.md.

use super::egui;

macro_rules! shell_color {
    ($name:ident, $dark:expr, $light:expr) => {
        #[allow(non_snake_case)]
        pub(super) fn $name() -> egui::Color32 {
            if crate::ui_theme::is_dark_mode() { $dark } else { $light }
        }
    };
}

shell_color!(TITLEBAR_CAPSULE_BG, egui::Color32::from_rgb(40, 40, 46), egui::Color32::WHITE);
shell_color!(TITLEBAR_CAPSULE_STROKE, egui::Color32::from_rgb(54, 54, 62), egui::Color32::from_rgb(216, 220, 225));
#[allow(non_snake_case)]
pub(super) fn SIDEBAR_BG() -> egui::Color32 { crate::ui_theme::sidebar_bg() }
shell_color!(ROW_HOVER_BG, super::editing_studio_theme::HOVER(), egui::Color32::from_rgb(234, 238, 241));
shell_color!(ACTIVE_CAPSULE_BG, super::editing_studio_theme::ROW_SELECTED(), egui::Color32::from_rgb(216, 239, 243));
shell_color!(ACTIVE_CAPSULE_STROKE, super::editing_studio_theme::ACCENT(), egui::Color32::from_rgb(14, 116, 144));
shell_color!(PRIMARY_BUTTON_BG, super::editing_studio_theme::PANEL_RAISED(), egui::Color32::WHITE);
shell_color!(PRIMARY_BUTTON_STROKE, super::editing_studio_theme::SEPARATOR(), egui::Color32::from_rgb(216, 220, 225));
shell_color!(ACCENT, super::editing_studio_theme::ACCENT(), egui::Color32::from_rgb(14, 116, 144));
shell_color!(TEXT_PRIMARY, super::editing_studio_theme::TEXT(), egui::Color32::from_rgb(31, 35, 40));
shell_color!(TEXT_SECONDARY, super::editing_studio_theme::TEXT_MUTED(), egui::Color32::from_rgb(85, 93, 102));
shell_color!(TEXT_MUTED, super::editing_studio_theme::TEXT_MUTED(), egui::Color32::from_rgb(85, 93, 102));
shell_color!(SEPARATOR, super::editing_studio_theme::SEPARATOR(), egui::Color32::from_rgb(216, 220, 225));

pub(super) const CAPSULE_RADIUS: egui::CornerRadius = egui::CornerRadius::same(6);
pub(super) const PROJECT_ROW_HEIGHT: f32 = 28.0;
pub(super) const VIEW_ROW_HEIGHT: f32 = 31.0;
pub(super) const PRIMARY_BUTTON_HEIGHT: f32 = 30.0;
/// Hauteur de la ligne d'un titre de section de la sidebar ; sa droite est réservée à une action.
pub(super) const SECTION_LABEL_ROW_HEIGHT: f32 = 22.0;
/// Contrôle de visibilité posé à droite du titre « VUES DU STUDIO ».
pub(super) const SIDEBAR_VIEWS_CONTROL_SIZE: egui::Vec2 = egui::vec2(24.0, SECTION_LABEL_ROW_HEIGHT);
/// Contrôle de visibilité des vues hors sidebar (barre de titre et barre d'actions du Studio) :
/// dimensions de l'instance unique avant la duplication sur la ligne de titre.
pub(super) const HEADER_VIEWS_CONTROL_SIZE: egui::Vec2 = egui::vec2(28.0, 26.0);
/// Largeur réservée à droite de la barre de titre pour le bloc d'actions du Studio
/// (état d'enregistrement, compteur Copilote, menu des vues, export). Estimation
/// bornée par les libellés réels : « Copilote · 999 » est le plus long des quatre.
pub(super) const TITLEBAR_STUDIO_ACTIONS_WIDTH: f32 = 440.0;

/// Ligne de titre de section de la sidebar (VUES DU STUDIO) : le libellé est peint, donc il ne
/// vole aucun hit-test, et `action_width` est réservé à droite pour l'action de la section.
pub(super) fn sidebar_section_label(
    ui: &mut egui::Ui,
    text: &str,
    action_width: f32,
    action: impl FnOnce(&mut egui::Ui),
) {
    let label_width = (ui.available_width() - action_width).max(1.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(label_width, SECTION_LABEL_ROW_HEIGHT),
            egui::Sense::hover(),
        );
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            text,
            super::editing_studio_theme::ui_font(ui.ctx(), 10.0),
            TEXT_MUTED(),
        );
        action(ui);
    });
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
        ACTIVE_CAPSULE_BG(),
        ACTIVE_CAPSULE_STROKE(),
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
            ACCENT(),
        );
        ui.painter().circle_filled(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            3.0,
            ACCENT(),
        );
    } else if response.hovered() {
        ui.painter().rect_filled(rect, CAPSULE_RADIUS, ROW_HOVER_BG());
    }

    let text_color = if active { TEXT_PRIMARY() } else { TEXT_SECONDARY() };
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
            if active { ACCENT() } else { TEXT_SECONDARY() },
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
        egui::WidgetInfo::selected(
            egui::WidgetType::Button,
            ui.is_enabled(),
            active,
            text.to_owned(),
        )
    });
    response
}

/// Ligne de projet compacte avec statut CapCut et action contextuelle séparée.
pub(super) fn sidebar_project_row_ui(
    ui: &mut egui::Ui,
    project: &crate::storage::ProjectRegistryProjection,
    active: bool,
) -> (egui::Response, egui::Response) {
    let (rect, row_response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(1.0), PROJECT_ROW_HEIGHT),
        egui::Sense::click(),
    );
    if active {
        ui.painter()
            .rect_filled(rect, CAPSULE_RADIUS, ACTIVE_CAPSULE_BG());
        ui.painter().rect_stroke(
            rect,
            CAPSULE_RADIUS,
            egui::Stroke::new(1.0, ACTIVE_CAPSULE_STROKE()),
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
            ACCENT(),
        );
    } else if row_response.hovered() {
        ui.painter().rect_filled(rect, CAPSULE_RADIUS, ROW_HOVER_BG());
    }

    let status_color = if project.archived || project.draft_id.is_none() {
        TEXT_MUTED()
    } else if project.link_status == "verified" {
        ACCENT()
    } else {
        egui::Color32::from_rgb(229, 169, 60)
    };
    ui.painter().circle_filled(
        egui::pos2(rect.left() + 11.0, rect.center().y),
        2.5,
        status_color,
    );

    let folder_color = TEXT_MUTED();
    ui.painter().text(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &project.folder_id,
        egui::FontId::monospace(11.0),
        folder_color,
    );

    let title_left = rect.left() + 75.0;
    let kebab_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 13.0, rect.center().y),
        egui::vec2(22.0, 22.0),
    );
    let kebab_id = ui.make_persistent_id(("project-row-kebab", project.project_id.as_str()));
    let kebab_response = ui.interact(kebab_rect, kebab_id, egui::Sense::click());
    let popup_open =
        egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&kebab_response));
    let show_kebab = active || row_response.hovered() || kebab_response.hovered() || popup_open;

    let title_right = rect.right() - 30.0;
    let title_galley = super::native_titlebar::truncate_single_line(
        ui.painter(),
        &project.title,
        if active {
            super::editing_studio_theme::bold_font(ui.ctx(), 12.0)
        } else {
            super::editing_studio_theme::ui_font(ui.ctx(), 12.0)
        },
        if active { TEXT_PRIMARY() } else { TEXT_SECONDARY() },
        (title_right - title_left).max(1.0),
    );
    ui.painter().galley(
        egui::pos2(title_left, rect.center().y - title_galley.size().y / 2.0),
        title_galley,
        if active { TEXT_PRIMARY() } else { TEXT_SECONDARY() },
    );

    if show_kebab {
        let color = if kebab_response.hovered() || popup_open {
            TEXT_PRIMARY()
        } else {
            TEXT_SECONDARY()
        };
        for offset_y in [-4.0, 0.0, 4.0] {
            ui.painter().circle_filled(
                egui::pos2(kebab_rect.center().x, kebab_rect.center().y + offset_y),
                1.25,
                color,
            );
        }
    }

    row_response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            active,
            format!("{} {}", project.folder_id, project.title),
        )
    });
    kebab_response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            popup_open,
            format!("Actions du projet {}", project.title),
        )
    });
    (row_response, kebab_response)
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
        ACTIVE_CAPSULE_BG()
    } else {
        PRIMARY_BUTTON_BG()
    };
    ui.painter().rect_filled(rect, CAPSULE_RADIUS, fill);
    ui.painter().rect_stroke(
        rect,
        CAPSULE_RADIUS,
        egui::Stroke::new(1.0, PRIMARY_BUTTON_STROKE()),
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
                ACCENT(),
            );
            let galley = super::native_titlebar::truncate_single_line(
                ui.painter(),
                label,
                super::editing_studio_theme::bold_font(ui.ctx(), 11.0),
                TEXT_PRIMARY(),
                (rect.right() - rect.left() - icon_size - 26.0).max(1.0),
            );
            ui.painter().galley(
                egui::pos2(
                    rect.left() + 10.0 + icon_size + 8.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                TEXT_PRIMARY(),
            );
        }
        None => {
            let color = if response.hovered() {
                TEXT_PRIMARY()
            } else {
                TEXT_SECONDARY()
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
