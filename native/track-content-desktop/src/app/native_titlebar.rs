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
pub(super) const BROWSER_ACTION_WIDTH: f32 = 32.0;
pub(super) const WORKSPACE_ACTION_WIDTH: f32 = 32.0 * 5.0;
pub(super) const WORKSPACE_ACTION_GAP: f32 = 4.0;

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
    let button_size = egui::vec2(32.0, 30.0);
    let active_color = egui::Color32::from_rgb(198, 237, 114);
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

pub(super) fn window_control_button(
    ui: &mut egui::Ui,
    control: WindowControl,
    maximized: bool,
) -> egui::Response {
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
        egui::Color32::from_rgb(55, 56, 59)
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
        egui::Color32::from_rgb(196, 199, 202)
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
