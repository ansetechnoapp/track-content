//! Reusable controls for the custom Windows titlebar.

use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WindowControl {
    Minimize,
    Maximize,
    Close,
}

pub(super) const HEIGHT: f32 = 38.0;
pub(super) const CONTROL_WIDTH: f32 = 46.0;
pub(super) const BROWSER_ACTION_WIDTH: f32 = 28.0;
pub(super) const WORKSPACE_ACTION_WIDTH: f32 = 28.0 * 5.0 + 2.0 * 4.0;
pub(super) const WORKSPACE_ACTION_GAP: f32 = 8.0;
pub(super) const DRIVE_CHIP_SLOT_WIDTH: f32 = 136.0;

pub(super) struct ActionButtonState<'a> {
    pub(super) browser_selected: bool,
    pub(super) show_context_and_panels: bool,
    pub(super) context_selected: bool,
    pub(super) context_message_visible: bool,
    pub(super) context_message_error: bool,
    pub(super) right_panel_active: bool,
    pub(super) right_panel_enabled: bool,
    pub(super) right_panel_tooltip: &'a str,
    pub(super) bottom_panel_active: bool,
    pub(super) bottom_panel_enabled: bool,
    pub(super) bottom_panel_tooltip: &'a str,
}

#[derive(Default)]
pub(super) struct ActionButtonResponses {
    pub(super) browser_clicked: bool,
    pub(super) context_anchor: Option<egui::Rect>,
    pub(super) context_hovered: bool,
    pub(super) context_clicked: bool,
    pub(super) right_panel_clicked: bool,
    pub(super) bottom_panel_clicked: bool,
}

pub(super) fn workspace_action_buttons_ui(
    ui: &mut egui::Ui,
    state: ActionButtonState<'_>,
    add_menu: impl FnOnce(&mut egui::Ui),
) -> ActionButtonResponses {
    ui.spacing_mut().item_spacing.x = 2.0;
    let button_size = egui::vec2(28.0, 26.0);
    let active_color = crate::app::studio_shell_theme::ACCENT();
    let browser_response = crate::shell_icons::icon_button(
        ui,
        crate::shell_icons::Icon::Browser,
        state.browser_selected,
        true,
        if state.browser_selected {
            "Revenir à l’écran précédent"
        } else {
            "Ouvrir le navigateur intégré"
        },
        button_size,
        state.browser_selected.then_some(active_color),
    );
    let mut responses = ActionButtonResponses {
        browser_clicked: browser_response.clicked(),
        ..Default::default()
    };

    if state.show_context_and_panels {
        let context_tooltip = if state.context_message_error {
            "Messages du Studio — échec du rendu. Ouvrir Contexte actif."
        } else if state.context_message_visible {
            "Messages du Studio — ouvrir Contexte actif."
        } else {
            "Contexte actif"
        };
        let context_response = crate::shell_icons::icon_button(
            ui,
            crate::shell_icons::Icon::Context,
            state.context_selected,
            true,
            context_tooltip,
            button_size,
            state.context_selected.then_some(active_color),
        );
        if state.context_message_visible {
            let badge_center = egui::pos2(
                context_response.rect.right() - 5.5,
                context_response.rect.top() + 6.0,
            );
            if state.context_message_error {
                ui.painter()
                    .circle_filled(badge_center, 5.5, egui::Color32::from_rgb(174, 48, 44));
                ui.painter().text(
                    badge_center,
                    egui::Align2::CENTER_CENTER,
                    "!",
                    egui::FontId::proportional(8.0),
                    egui::Color32::WHITE,
                );
            } else {
                ui.painter()
                    .circle_filled(badge_center, 4.5, crate::ui_theme::accent(ui));
            }
        }
        responses.context_anchor = Some(context_response.rect);
        responses.context_hovered = context_response.hovered();
        responses.context_clicked = context_response.clicked();

        add_menu(ui);

        responses.right_panel_clicked = crate::shell_icons::icon_button(
            ui,
            crate::shell_icons::Icon::RightPanel,
            state.right_panel_active,
            state.right_panel_enabled,
            state.right_panel_tooltip,
            button_size,
            state.right_panel_active.then_some(active_color),
        )
        .clicked();
        responses.bottom_panel_clicked = crate::shell_icons::icon_button(
            ui,
            crate::shell_icons::Icon::BottomPanel,
            state.bottom_panel_active,
            state.bottom_panel_enabled,
            state.bottom_panel_tooltip,
            button_size,
            state.bottom_panel_active.then_some(active_color),
        )
        .clicked();
    }

    responses
}

/// Zone vide de la barre de titre : conserve le glisser-déplacement et le double-clic
/// maximiser/restaure autour des widgets ajoutés au centre.
pub(super) fn titlebar_drag_zone(ui: &mut egui::Ui, width: f32, maximized: bool) {
    if width <= 0.0 {
        return;
    }
    let (_, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click_and_drag());
    if response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if response.double_clicked() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
}

/// Capsule centrale affichant le projet actif, avec chevron de sélection rapide.
/// Tout le contenu est peint dans une seule zone cliquable : un `Label` ajouté après
/// l'allocation détournerait le hit-test du clic.
pub(super) fn project_capsule_ui(ui: &mut egui::Ui, width: f32, title: &str) -> egui::Response {
    use crate::app::studio_shell_theme as tokens;

    let title = title.trim();
    let title = if title.is_empty() {
        "Aucun projet actif"
    } else {
        title
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click());
    let frame = rect.shrink(4.0);
    let fill = if response.hovered() {
        tokens::ROW_HOVER_BG()
    } else {
        tokens::TITLEBAR_CAPSULE_BG()
    };
    ui.painter().rect_filled(frame, tokens::CAPSULE_RADIUS, fill);
    ui.painter().rect_stroke(
        frame,
        tokens::CAPSULE_RADIUS,
        egui::Stroke::new(1.0, tokens::TITLEBAR_CAPSULE_STROKE()),
        egui::StrokeKind::Inside,
    );

    let icon_size = 15.0;
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(frame.left() + 7.0, frame.center().y - icon_size / 2.0),
        egui::vec2(icon_size, icon_size),
    );
    crate::shell_icons::paint(
        ui.painter(),
        icon_rect,
        crate::shell_icons::Icon::Projects,
        tokens::TEXT_SECONDARY(),
    );

    let chevron_size = 11.0;
    let chevron_rect = egui::Rect::from_min_size(
        egui::pos2(
            frame.right() - chevron_size - 7.0,
            frame.center().y - chevron_size / 2.0,
        ),
        egui::vec2(chevron_size, chevron_size),
    );
    crate::shell_icons::paint(
        ui.painter(),
        chevron_rect,
        crate::shell_icons::Icon::ChevronDown,
        tokens::TEXT_SECONDARY(),
    );

    let text_x = icon_rect.right() + 7.0;
    let max_text_width = (chevron_rect.left() - 6.0 - text_x).max(1.0);
    let galley = truncate_single_line(
        ui.painter(),
        title,
        super::editing_studio_theme::bold_font(ui.ctx(), 12.0),
        tokens::TEXT_PRIMARY(),
        max_text_width,
    );
    ui.painter().galley(
        egui::pos2(text_x, frame.center().y - galley.size().y / 2.0),
        galley,
        tokens::TEXT_PRIMARY(),
    );

    response.on_hover_text(title)
}

/// Tronque une ligne sur sa largeur disponible avec un point de suspension. egui 0.33 ne
/// fournit pas de troncation sur un `Galley` peint : les widgets `Label` sont écartés ici
/// parce qu'ils détourneraient le hit-test du clic sur la capsule.
pub(super) fn truncate_single_line(
    painter: &egui::Painter,
    text: &str,
    font_id: egui::FontId,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let full = painter.layout_no_wrap(text.to_owned(), font_id.clone(), color);
    if full.size().x <= max_width {
        return full;
    }
    let chars = text.chars().count();
    for keep in (1..chars).rev() {
        let candidate: String = text.chars().take(keep).collect::<String>() + "…";
        let galley = painter.layout_no_wrap(candidate, font_id.clone(), color);
        if galley.size().x <= max_width {
            return galley;
        }
    }
    painter.layout_no_wrap("…".to_owned(), font_id, color)
}

/// Séparateur vertical fin et discret pour structurer les groupes d'actions de la barre de titre.
pub(super) fn titlebar_vertical_divider(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(1.0, HEIGHT), egui::Sense::hover());
    let divider_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(1.0, 18.0));
    ui.painter().rect_filled(
        divider_rect,
        egui::CornerRadius::ZERO,
        super::editing_studio_theme::SEPARATOR(),
    );
}

/// Pastille d'état générique de la barre de titre (montage, Copilote, Google Drive).
pub(super) fn titlebar_status_pill_ui(
    ui: &mut egui::Ui,
    label: &str,
    color: egui::Color32,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        super::editing_studio_theme::ui_font(ui.ctx(), 11.0),
        color,
    );
    let chip_height = 24.0;
    let width = galley.size().x + 24.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click());
    let chip_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(width, chip_height));
    let bg_fill = if active || response.hovered() {
        super::editing_studio_theme::HOVER()
    } else {
        super::editing_studio_theme::PANEL_RAISED()
    };
    let border_color = if active {
        crate::app::studio_shell_theme::ACCENT()
    } else {
        super::editing_studio_theme::SEPARATOR()
    };
    ui.painter().rect_filled(chip_rect, egui::CornerRadius::same(12), bg_fill);
    ui.painter().rect_stroke(
        chip_rect,
        egui::CornerRadius::same(12),
        egui::Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );
    let dot = egui::pos2(chip_rect.left() + 9.0, chip_rect.center().y);
    ui.painter().circle_filled(dot, 3.0, color);
    ui.painter().circle_stroke(dot, 4.5, egui::Stroke::new(1.0, color.gamma_multiply(0.25)));
    let text_pos = egui::pos2(dot.x + 7.0, chip_rect.center().y - galley.size().y / 2.0);
    let text_color = if active || response.hovered() {
        super::editing_studio_theme::TEXT()
    } else {
        super::editing_studio_theme::TEXT_MUTED()
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        super::editing_studio_theme::ui_font(ui.ctx(), 11.0),
        text_color,
    );
    ui.painter().galley(text_pos, galley, text_color);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip)
}

/// Pastille d'état d'enregistrement du montage, sous forme de pilule élégante et raffinée.
pub(super) fn studio_status_chip_ui(
    ui: &mut egui::Ui,
    label: &str,
    color: egui::Color32,
) -> egui::Response {
    titlebar_status_pill_ui(ui, label, color, false, &format!("État du montage : {label}"))
}

pub(super) fn window_control_button(
    ui: &mut egui::Ui,
    control: WindowControl,
    maximized: bool,
) -> egui::Response {
    use crate::app::studio_shell_theme as tokens;
    let (accessible_name, hover_fill) = match control {
        WindowControl::Minimize => ("Réduire la fenêtre", None),
        WindowControl::Maximize if maximized => ("Restaurer la fenêtre", None),
        WindowControl::Maximize => ("Agrandir la fenêtre", None),
        WindowControl::Close => (
            "Fermer la fenêtre",
            Some(egui::Color32::from_rgb(196, 43, 28)),
        ),
    };
    let response = ui
        .add_sized(
            egui::vec2(CONTROL_WIDTH, HEIGHT),
            egui::Button::new(
                egui::RichText::new(accessible_name)
                    .size(1.0)
                    .color(egui::Color32::TRANSPARENT),
            )
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::NONE),
        )
        .on_hover_text(accessible_name);
    let rect = response.rect;
    let close_hovered = control == WindowControl::Close && response.hovered();
    let fill = if close_hovered {
        hover_fill.unwrap_or(egui::Color32::TRANSPARENT)
    } else if response.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.0),
            egui::CornerRadius::same(1),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(37, 99, 235)),
            egui::StrokeKind::Inside,
        );
    }

    let color = if close_hovered {
        egui::Color32::WHITE
    } else {
        tokens::TEXT_SECONDARY()
    };
    let center = rect.center();
    let stroke = egui::Stroke::new(1.2, color);
    match control {
        WindowControl::Minimize => {
            ui.painter().line_segment(
                [
                    center + egui::vec2(-6.0, 4.0),
                    center + egui::vec2(6.0, 4.0),
                ],
                stroke,
            );
        }
        WindowControl::Maximize if maximized => {
            let front =
                egui::Rect::from_center_size(center + egui::vec2(1.0, 1.0), egui::vec2(11.0, 10.0));
            let back = front.translate(egui::vec2(-3.0, -3.0));
            ui.painter().rect_stroke(
                back,
                egui::CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Inside,
            );
            ui.painter()
                .rect_filled(front, egui::CornerRadius::ZERO, fill);
            ui.painter().rect_stroke(
                front,
                egui::CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowControl::Maximize => {
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(12.0, 12.0)),
                egui::CornerRadius::ZERO,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowControl::Close => {
            ui.painter().line_segment(
                [
                    center + egui::vec2(-5.0, -5.0),
                    center + egui::vec2(5.0, 5.0),
                ],
                stroke,
            );
            ui.painter().line_segment(
                [
                    center + egui::vec2(5.0, -5.0),
                    center + egui::vec2(-5.0, 5.0),
                ],
                stroke,
            );
        }
    }
    response
}
