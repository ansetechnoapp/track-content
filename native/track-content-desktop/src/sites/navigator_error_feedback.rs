//! Error feedback footer shared by the docked and fullscreen Navigator surfaces.
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntegratedBrowserErrorSource {
    Tools,
    HyperframesStudio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum BrowserErrorSource {
    Navigator,
    Flow,
    Tools,
    HyperframesStudio,
}

impl BrowserErrorSource {
    fn label(self) -> &'static str {
        match self {
            Self::Navigator => "Navigateur",
            Self::Flow => "Flow",
            Self::Tools => "Outils web",
            Self::HyperframesStudio => "HyperFrames Studio",
        }
    }
}

impl From<IntegratedBrowserErrorSource> for BrowserErrorSource {
    fn from(source: IntegratedBrowserErrorSource) -> Self {
        match source {
            IntegratedBrowserErrorSource::Tools => Self::Tools,
            IntegratedBrowserErrorSource::HyperframesStudio => Self::HyperframesStudio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BrowserErrorPersistence {
    Event,
    Active,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BrowserErrorMessage {
    pub(super) source: BrowserErrorSource,
    pub(super) key: String,
    pub(super) message: String,
    pub(super) persistence: BrowserErrorPersistence,
}

impl BrowserErrorMessage {
    pub(super) fn display_text(&self) -> String {
        format!("{} · {}", self.source.label(), self.message)
    }
}

pub(super) fn append_browser_error(
    messages: &mut Vec<BrowserErrorMessage>,
    source: BrowserErrorSource,
    key: impl Into<String>,
    message: &str,
    persistence: BrowserErrorPersistence,
) {
    let message = message.trim();
    if message.is_empty()
        || messages
            .iter()
            .any(|existing| existing.source == source && existing.message == message)
    {
        return;
    }
    messages.push(BrowserErrorMessage {
        source,
        key: key.into(),
        message: message.to_owned(),
        persistence,
    });
}

pub(super) fn should_show_browser_retry(
    can_retry_open: bool,
    retry_errors: &[String],
    visible: &[BrowserErrorMessage],
) -> bool {
    can_retry_open
        && visible.iter().any(|message| {
            message.source == BrowserErrorSource::Flow
                && retry_errors
                    .iter()
                    .any(|retry_error| retry_error == &message.message)
        })
}

pub(super) fn footer_height(width: f32, messages: &[String], show_retry: bool) -> f32 {
    if messages.is_empty() {
        return 0.0;
    }
    let action_width = if show_retry { 156.0 } else { 88.0 };
    let text_width = (width - action_width - 54.0).max(96.0);
    let characters_per_line = (text_width / 7.0).floor().max(12.0) as usize;
    let line_count = messages
        .iter()
        .map(|message| message.chars().count().div_ceil(characters_per_line))
        .sum::<usize>()
        .max(1);
    (line_count as f32 * 15.0 + 12.0).clamp(36.0, 90.0)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    bounds: egui::Rect,
    messages: &[String],
    show_retry: bool,
) -> (bool, bool) {
    let painter = ui.painter_at(bounds);
    painter.rect_filled(
        bounds,
        egui::CornerRadius::ZERO,
        egui::Color32::from_rgb(255, 244, 230),
    );
    painter.line_segment(
        [bounds.left_top(), bounds.right_top()],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(232, 213, 188)),
    );
    let badge = egui::Rect::from_center_size(
        egui::pos2(bounds.left() + 22.0, bounds.center().y),
        egui::vec2(20.0, 20.0),
    );
    painter.circle_filled(badge.center(), 10.0, egui::Color32::from_rgb(245, 226, 198));
    painter.text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        "!",
        egui::FontId::proportional(12.0),
        egui::Color32::from_rgb(165, 106, 42),
    );

    let action_width = if show_retry { 156.0 } else { 88.0 };
    let inner = bounds.shrink2(egui::vec2(10.0, 4.0));
    let messages_rect = egui::Rect::from_min_max(
        egui::pos2(inner.left() + 32.0, inner.top()),
        egui::pos2(
            (inner.right() - action_width).max(inner.left() + 80.0),
            inner.bottom(),
        ),
    );
    let mut messages_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(messages_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    messages_ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .id_salt("navigator-dock-error-feedback-messages")
        .auto_shrink([false, false])
        .max_height(80.0)
        .show(&mut messages_ui, |list| {
            for message in messages {
                list.colored_label(egui::Color32::from_rgb(144, 83, 29), message);
            }
        });

    let actions_rect = egui::Rect::from_min_max(
        egui::pos2(
            (bounds.right() - action_width - 8.0).max(bounds.left()),
            inner.top(),
        ),
        egui::pos2(bounds.right() - 10.0, inner.bottom()),
    );
    let mut actions_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(actions_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let dismiss = actions_ui
        .add(
            egui::Button::new("Fermer")
                .min_size(egui::vec2(68.0, 28.0))
                .fill(egui::Color32::WHITE)
                .stroke(egui::Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(229, 212, 190),
                ))
                .corner_radius(egui::CornerRadius::same(6)),
        )
        .on_hover_text(
            "Fermer les notifications et masquer les erreurs actives jusqu’à leur résolution.",
        )
        .clicked();
    let retry = if show_retry {
        actions_ui.add_space(6.0);
        actions_ui
            .add(
                egui::Button::new("Réessayer")
                    .min_size(egui::vec2(78.0, 28.0))
                    .fill(egui::Color32::WHITE)
                    .stroke(egui::Stroke::new(
                        1.0,
                        egui::Color32::from_rgb(229, 212, 190),
                    ))
                    .corner_radius(egui::CornerRadius::same(6)),
            )
            .on_hover_text("Réessayer l’ouverture de la page Flow dans Navigateur.")
            .clicked()
    } else {
        false
    };
    (dismiss, retry)
}
