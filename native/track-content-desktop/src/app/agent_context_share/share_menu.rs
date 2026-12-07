use eframe::egui;

use super::{ContextSharePayload, ContextShareUiState, ContinuationAvailabilityKey, ShareSurface};
use crate::app::editing_studio_theme::{
    ACCENT, ACTIVE, HOVER, PANEL, RADIUS_PANEL, SEPARATOR, TEXT, TEXT_MUTED,
};

enum ShareChoice {
    Standard,
    ContinueCuts,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::app) fn share_mode_icon_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut ContextShareUiState,
    enabled: bool,
    continuation_availability_key: impl FnOnce() -> ContinuationAvailabilityKey,
    continuation_availability: impl FnOnce() -> Result<(usize, usize), String>,
    standard_payload: impl FnOnce() -> Result<ContextSharePayload, String>,
    continuation_payload: impl FnOnce() -> Result<ContextSharePayload, String>,
) {
    let busy = state.is_busy();
    let label = if busy {
        "Préparation du partage…"
    } else {
        "Partager l’instant ou continuer les découpes"
    };
    let button_size = egui::vec2(32.0, 28.0);
    let button_response = if busy {
        let response = ui.add_enabled(
            false,
            egui::Button::new("")
                .min_size(button_size)
                .corner_radius(egui::CornerRadius::same(4)),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, false, label));
        let spinner_rect = response.rect.shrink(5.0);
        let mut spinner_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("share-mode-spinner")
                .max_rect(spinner_rect)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        spinner_ui.add(egui::Spinner::new().size(16.0));
        response.on_hover_text(label)
    } else {
        crate::shell_icons::action_icon_button(
            ui,
            crate::shell_icons::Icon::Share,
            enabled,
            label,
            label,
            button_size,
        )
    };
    let popup_open =
        egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&button_response));
    let availability = state.continuation_availability(
        popup_open || button_response.clicked(),
        continuation_availability_key,
        continuation_availability,
    );
    let (continue_enabled, example_count, target_count, continue_status) = match availability {
        Some(Ok((example_count, target_count))) => {
            (true, example_count, target_count, String::new())
        }
        Some(Err(error)) => (false, 0, 0, error),
        None => (false, 0, 0, String::new()),
    };
    if popup_open {
        ui.painter().rect_stroke(
            button_response.rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, ACCENT()),
            egui::StrokeKind::Inside,
        );
    }

    let mut popup_style = ui.style().as_ref().clone();
    popup_style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT());
    popup_style.visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.5, ACCENT());
    popup_style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, SEPARATOR());
    popup_style.visuals.widgets.hovered.bg_fill = HOVER();
    popup_style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, TEXT());
    popup_style.visuals.widgets.active.bg_fill = ACTIVE();
    popup_style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5, TEXT());

    let mut choice = None;
    egui::Popup::menu(&button_response)
        .align(egui::RectAlign::BOTTOM_END)
        .width(328.0)
        .style(move |style: &mut egui::Style| *style = popup_style.clone())
        .frame(
            egui::Frame::new()
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|menu| {
            menu.set_min_width(328.0);
            menu.set_max_width(328.0);
            menu.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            menu.spacing_mut().interact_size.y = 28.0;
            menu.label(
                egui::RichText::new("Partager le contexte")
                    .size(14.0)
                    .strong()
                    .color(TEXT()),
            );
            menu.separator();

            let standard = menu.add_enabled(
                enabled && !busy,
                egui::Button::new(egui::RichText::new("Standard").color(TEXT())).frame(false),
            );
            menu.label(
                egui::RichText::new("Partage l’image de l’aperçu au curseur, comme avant.")
                    .small()
                    .color(TEXT_MUTED()),
            );
            if standard.clicked() {
                choice = Some(ShareChoice::Standard);
                menu.close();
            }

            menu.separator();
            let continuation = menu.add_enabled(
                enabled && continue_enabled && !busy,
                egui::Button::new(
                    egui::RichText::new("Continuer les découpes").color(if continue_enabled {
                        ACCENT()
                    } else {
                        TEXT_MUTED()
                    }),
                )
                .frame(false),
            );
            menu.label(
                egui::RichText::new(
                    "Les segments sélectionnés servent d’exemples; l’agent traite la suite.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            let status = if continue_enabled {
                let target_label = if target_count == 1 {
                    "clip à analyser"
                } else {
                    "clips à analyser"
                };
                format!("{example_count} exemples · {target_count} {target_label}")
            } else {
                continue_status.to_owned()
            };
            menu.label(
                egui::RichText::new(status)
                    .small()
                    .color(if continue_enabled { ACCENT() } else { TEXT_MUTED() }),
            );
            if continuation.clicked() {
                choice = Some(ShareChoice::ContinueCuts);
                menu.close();
            }
        });

    let payload = match choice {
        Some(ShareChoice::Standard) => Some(standard_payload()),
        Some(ShareChoice::ContinueCuts) => Some(continuation_payload()),
        None => None,
    };
    if let Some(payload) = payload
        && let Err(error) =
            payload.and_then(|payload| state.start(ShareSurface::CompositionShareMenu, payload))
    {
        state.report_error(ShareSurface::CompositionShareMenu, error);
    }
}
