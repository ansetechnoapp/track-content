//! Settings dashboard, projects, and imports.

use super::{Database, ProjectCreationStep, TrackContentApp, egui, mpsc};
use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum SettingsDashboardTab {
    #[default]
    Overview,
    GoogleDrive,
    Appearance,
    System,
}

impl SettingsDashboardTab {
    const ALL: [Self; 4] = [
        Self::Overview,
        Self::GoogleDrive,
        Self::Appearance,
        Self::System,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Vue d’ensemble",
            Self::GoogleDrive => "Google Drive & Cloud",
            Self::Appearance => "Apparence & Espace",
            Self::System => "Stockage & Système",
        }
    }

    const fn subtitle(self) -> &'static str {
        match self {
            Self::Overview => "Synthèse rapide et réglages essentiels",
            Self::GoogleDrive => "Compte Google, synchro auto et périmètre",
            Self::Appearance => "Thème, densité, navigateur et panneaux",
            Self::System => "Projet actif, données locales et version",
        }
    }
}

const SETTINGS_TAB_ID: &str = "track-content-settings-dashboard-tab";

pub(super) fn active_settings_dashboard_tab(ctx: &egui::Context) -> SettingsDashboardTab {
    ctx.data(|data| data.get_temp::<SettingsDashboardTab>(egui::Id::new(SETTINGS_TAB_ID)))
        .unwrap_or_default()
}

pub(super) fn set_settings_dashboard_tab(ctx: &egui::Context, tab: SettingsDashboardTab) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_TAB_ID), tab));
}

// ---------------------------------------------------------------------------
// Shared modern Web-Dashboard UI primitives (used by Settings & Google Drive)
// ---------------------------------------------------------------------------

pub(super) fn dashboard_card_surface(ui: &egui::Ui) -> (egui::Color32, egui::Color32) {
    if ui.visuals().dark_mode {
        (
            egui::Color32::from_rgb(28, 29, 34),
            egui::Color32::from_rgb(46, 48, 56),
        )
    } else {
        (
            egui::Color32::WHITE,
            egui::Color32::from_rgb(218, 222, 228),
        )
    }
}

pub(super) fn dashboard_subsurface(ui: &egui::Ui) -> (egui::Color32, egui::Color32) {
    if ui.visuals().dark_mode {
        (
            egui::Color32::from_rgb(22, 23, 27),
            egui::Color32::from_rgb(40, 42, 49),
        )
    } else {
        (
            egui::Color32::from_rgb(245, 247, 250),
            egui::Color32::from_rgb(222, 226, 232),
        )
    }
}

pub(super) fn dashboard_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    dashboard_card_sized(ui, title, subtitle, 0.0, |_| {}, add_contents);
}

pub(super) fn dashboard_card_with_header_right(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    header_right: impl FnOnce(&mut egui::Ui),
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    dashboard_card_sized(ui, title, subtitle, 0.0, header_right, add_contents);
}

pub(super) fn dashboard_card_sized(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    min_height: f32,
    header_right: impl FnOnce(&mut egui::Ui),
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let (fill, stroke) = dashboard_card_surface(ui);
    let width = ui.available_width().max(0.0);
    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(18, 16));
    let inset_x = frame.inner_margin.sum().x + 2.0;
    let inset_y = frame.inner_margin.sum().y + 2.0;
    frame.show(ui, |ui| {
        ui.set_min_width((width - inset_x).max(0.0));
        if min_height > inset_y {
            ui.set_min_height(min_height - inset_y);
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(title).size(15.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), header_right);
        });
        if let Some(desc) = subtitle {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(desc)
                    .size(12.0)
                    .color(ui.visuals().weak_text_color()),
            );
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);
        add_contents(ui);
    });
}

/// Painted status pill so the colored dot always renders on the left,
/// even when placed inside a `Layout::right_to_left` header container.
pub(super) fn dashboard_status_badge(
    ui: &mut egui::Ui,
    label: &str,
    dot_color: egui::Color32,
) {
    let bg = dot_color.gamma_multiply(if ui.visuals().dark_mode { 0.14 } else { 0.12 });
    let border = dot_color.gamma_multiply(0.38);
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, dot_color);
    let height = 24.0;
    let width = galley.size().x + 30.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(12), bg);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(12),
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let dot_center = egui::pos2(rect.left() + 11.0, rect.center().y);
    painter.circle_filled(dot_center, 3.2, dot_color);
    let text_pos = egui::pos2(dot_center.x + 8.0, rect.center().y - galley.size().y * 0.5);
    painter.galley(text_pos, galley, dot_color);
}

pub(super) fn dashboard_toggle_switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let desired_size = egui::vec2(38.0, 21.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let how_on = ui.ctx().animate_bool(response.id, *on).clamp(0.0, 1.0);
    let radius = rect.height() * 0.5;
    let accent = crate::ui_theme::accent(ui);
    let off_fill = if ui.visuals().dark_mode {
        egui::Color32::from_rgb(56, 58, 68)
    } else {
        egui::Color32::from_rgb(203, 209, 218)
    };
    let lerp_u8 = |a: u8, b: u8| -> u8 {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * how_on)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let track_fill = egui::Color32::from_rgb(
        lerp_u8(off_fill.r(), accent.r()),
        lerp_u8(off_fill.g(), accent.g()),
        lerp_u8(off_fill.b(), accent.b()),
    );
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(radius as u8), track_fill);
    if response.hovered() {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(radius as u8),
            egui::Stroke::new(1.0, accent.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }
    let min_x = rect.left() + radius;
    let max_x = rect.right() - radius;
    let knob_x = min_x + (max_x - min_x) * how_on;
    let knob_center = egui::pos2(knob_x, rect.center().y);
    let knob_color = if *on && ui.visuals().dark_mode {
        crate::ui_theme::STUDIO_ON_ACCENT
    } else {
        egui::Color32::WHITE
    };
    ui.painter().circle_filled(knob_center, radius - 3.0, knob_color);
    response
}

pub(super) fn dashboard_primary_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let accent = crate::ui_theme::accent(ui);
    let text_color = if enabled {
        crate::ui_theme::accent_text(ui)
    } else {
        ui.visuals().weak_text_color()
    };
    let fill = if enabled {
        accent
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).size(12.5).strong().color(text_color))
            .min_size(egui::vec2(0.0, 32.0))
            .fill(fill)
            .stroke(egui::Stroke::NONE)
            .corner_radius(egui::CornerRadius::same(8)),
    )
}

pub(super) fn dashboard_secondary_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let (fill, stroke) = dashboard_subsurface(ui);
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).size(12.5))
            .min_size(egui::vec2(0.0, 30.0))
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(egui::CornerRadius::same(8)),
    )
}

pub(super) fn dashboard_danger_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let err = crate::ui_theme::error(ui);
    ui.add_enabled(
        enabled,
        egui::Button::new(egui::RichText::new(label).size(12.5).color(err))
            .min_size(egui::vec2(0.0, 30.0))
            .fill(err.gamma_multiply(0.10))
            .stroke(egui::Stroke::new(1.0, err.gamma_multiply(0.35)))
            .corner_radius(egui::CornerRadius::same(8)),
    )
}

pub(super) fn dashboard_segmented_option(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
) -> egui::Response {
    let accent = crate::ui_theme::accent(ui);
    let (fill, stroke, text_color) = if selected {
        (
            accent.gamma_multiply(if ui.visuals().dark_mode { 0.18 } else { 0.14 }),
            egui::Stroke::new(1.0, accent),
            accent,
        )
    } else {
        (
            egui::Color32::TRANSPARENT,
            egui::Stroke::NONE,
            ui.visuals().weak_text_color(),
        )
    };
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(12.0)
                .strong()
                .color(text_color),
        )
        .min_size(egui::vec2(0.0, 28.0))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(7)),
    )
}

pub(super) fn dashboard_segmented_track(
    ui: &mut egui::Ui,
    add_options: impl FnOnce(&mut egui::Ui),
) {
    let (fill, stroke) = dashboard_subsurface(ui);
    egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(egui::CornerRadius::same(9))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                add_options(ui);
            });
        });
}

pub(super) fn dashboard_setting_row(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    add_controls: impl FnOnce(&mut egui::Ui),
) {
    let available_width = ui.available_width();
    if available_width >= 600.0 {
        let label_width = (available_width * 0.37).clamp(210.0, 310.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(label_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(egui::RichText::new(title).size(13.0).strong());
                    ui.label(
                        egui::RichText::new(description)
                            .size(11.5)
                            .color(ui.visuals().weak_text_color()),
                    );
                },
            );
            ui.add_space(16.0);
            ui.vertical(add_controls);
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(egui::RichText::new(title).size(13.0).strong());
            ui.label(
                egui::RichText::new(description)
                    .size(11.5)
                    .color(ui.visuals().weak_text_color()),
            );
            ui.add_space(4.0);
            add_controls(ui);
        });
    }
}

pub(super) fn dashboard_row_divider(ui: &mut egui::Ui) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(10.0);
}

fn dashboard_kpi_card(
    ui: &mut egui::Ui,
    width: f32,
    dot_color: egui::Color32,
    eyebrow: &str,
    value: &str,
    detail: &str,
    selected: bool,
) -> egui::Response {
    let (base_fill, base_stroke) = dashboard_card_surface(ui);
    let accent = crate::ui_theme::accent(ui);
    let height = 84.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let hovered = response.hovered();
    let fill = if hovered {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        base_fill
    };
    let stroke = if selected {
        egui::Stroke::new(1.5, accent)
    } else if hovered {
        egui::Stroke::new(1.0, accent.gamma_multiply(0.55))
    } else {
        egui::Stroke::new(1.0, base_stroke)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(12), fill);
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(12),
        stroke,
        egui::StrokeKind::Inside,
    );

    let pad_x = 14.0;
    let eyebrow_y = rect.top() + 18.0;
    painter.circle_filled(egui::pos2(rect.left() + pad_x + 3.5, eyebrow_y), 3.5, dot_color);
    painter.circle_stroke(
        egui::pos2(rect.left() + pad_x + 3.5, eyebrow_y),
        5.5,
        egui::Stroke::new(1.0, dot_color.gamma_multiply(0.22)),
    );
    let max_text_w = (rect.width() - pad_x * 2.0).max(40.0);
    let eyebrow_galley = super::native_titlebar::truncate_single_line(
        painter,
        eyebrow,
        egui::FontId::proportional(10.5),
        ui.visuals().weak_text_color(),
        (max_text_w - 14.0).max(20.0),
    );
    painter.galley(
        egui::pos2(rect.left() + pad_x + 13.0, eyebrow_y - eyebrow_galley.size().y * 0.5),
        eyebrow_galley,
        ui.visuals().weak_text_color(),
    );

    let value_galley = super::native_titlebar::truncate_single_line(
        painter,
        value,
        egui::FontId::proportional(15.5),
        ui.visuals().text_color(),
        max_text_w,
    );
    painter.galley(
        egui::pos2(rect.left() + pad_x, rect.top() + 34.0),
        value_galley,
        ui.visuals().text_color(),
    );

    let detail_galley = super::native_titlebar::truncate_single_line(
        painter,
        detail,
        egui::FontId::proportional(11.5),
        ui.visuals().weak_text_color(),
        max_text_w,
    );
    painter.galley(
        egui::pos2(rect.left() + pad_x, rect.bottom() - 23.0),
        detail_galley,
        ui.visuals().weak_text_color(),
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn theme_preview_card(
    ui: &mut egui::Ui,
    appearance: crate::ui_theme::Appearance,
    label: &str,
    caption: &str,
    selected: bool,
    width: f32,
) -> egui::Response {
    let (card_fill, card_stroke) = dashboard_subsurface(ui);
    let accent = crate::ui_theme::accent(ui);
    let height = 108.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(10),
        if selected {
            accent.gamma_multiply(if ui.visuals().dark_mode { 0.12 } else { 0.08 })
        } else if hovered {
            ui.visuals().widgets.hovered.bg_fill
        } else {
            card_fill
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(10),
        if selected {
            egui::Stroke::new(1.5, accent)
        } else {
            egui::Stroke::new(1.0, card_stroke)
        },
        egui::StrokeKind::Inside,
    );

    let preview = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
        egui::pos2(rect.right() - 10.0, rect.top() + 60.0),
    );
    let dark_bg = egui::Color32::from_rgb(20, 21, 25);
    let dark_panel = egui::Color32::from_rgb(33, 35, 42);
    let light_bg = egui::Color32::from_rgb(242, 244, 248);
    let light_panel = egui::Color32::WHITE;
    let preview_border = egui::Color32::from_rgb(80, 84, 96).gamma_multiply(0.45);

    match appearance {
        crate::ui_theme::Appearance::Dark => {
            painter.rect_filled(preview, egui::CornerRadius::same(6), dark_bg);
            let side = egui::Rect::from_min_max(
                preview.left_top() + egui::vec2(4.0, 5.0),
                egui::pos2(preview.left() + 26.0, preview.bottom() - 5.0),
            );
            painter.rect_filled(side, egui::CornerRadius::same(3), dark_panel);
            let bar = egui::Rect::from_min_size(
                egui::pos2(preview.left() + 32.0, preview.top() + 8.0),
                egui::vec2((preview.width() - 40.0).max(16.0), 8.0),
            );
            painter.rect_filled(bar, egui::CornerRadius::same(3), accent);
            let line = egui::Rect::from_min_size(
                egui::pos2(preview.left() + 32.0, preview.top() + 22.0),
                egui::vec2((preview.width() - 54.0).max(12.0), 6.0),
            );
            painter.rect_filled(line, egui::CornerRadius::same(2), dark_panel);
        }
        crate::ui_theme::Appearance::Light => {
            painter.rect_filled(preview, egui::CornerRadius::same(6), light_bg);
            let side = egui::Rect::from_min_max(
                preview.left_top() + egui::vec2(4.0, 5.0),
                egui::pos2(preview.left() + 26.0, preview.bottom() - 5.0),
            );
            painter.rect_filled(side, egui::CornerRadius::same(3), light_panel);
            let bar = egui::Rect::from_min_size(
                egui::pos2(preview.left() + 32.0, preview.top() + 8.0),
                egui::vec2((preview.width() - 40.0).max(16.0), 8.0),
            );
            painter.rect_filled(bar, egui::CornerRadius::same(3), accent);
            let line = egui::Rect::from_min_size(
                egui::pos2(preview.left() + 32.0, preview.top() + 22.0),
                egui::vec2((preview.width() - 54.0).max(12.0), 6.0),
            );
            painter.rect_filled(line, egui::CornerRadius::same(2), light_panel);
        }
        crate::ui_theme::Appearance::Auto => {
            let mid_x = preview.center().x;
            let left_half = egui::Rect::from_min_max(preview.left_top(), egui::pos2(mid_x, preview.bottom()));
            let right_half = egui::Rect::from_min_max(egui::pos2(mid_x, preview.top()), preview.right_bottom());
            painter.rect_filled(
                left_half,
                egui::CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 },
                light_bg,
            );
            painter.rect_filled(
                right_half,
                egui::CornerRadius { nw: 0, sw: 0, ne: 6, se: 6 },
                dark_bg,
            );
            painter.rect_filled(
                egui::Rect::from_center_size(preview.center(), egui::vec2(26.0, 7.0)),
                egui::CornerRadius::same(3),
                accent,
            );
        }
    }
    painter.rect_stroke(
        preview,
        egui::CornerRadius::same(6),
        egui::Stroke::new(1.0, preview_border),
        egui::StrokeKind::Inside,
    );

    let title_y = preview.bottom() + 14.0;
    painter.text(
        egui::pos2(rect.left() + 12.0, title_y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected { accent } else { ui.visuals().text_color() },
    );
    let radio_center = egui::pos2(rect.right() - 16.0, title_y);
    painter.circle_stroke(
        radio_center,
        6.0,
        egui::Stroke::new(1.2, if selected { accent } else { ui.visuals().weak_text_color() }),
    );
    if selected {
        painter.circle_filled(radio_center, 3.3, accent);
    }

    let cap_galley = super::native_titlebar::truncate_single_line(
        painter,
        caption,
        egui::FontId::proportional(10.5),
        ui.visuals().weak_text_color(),
        (rect.width() - 24.0).max(20.0),
    );
    painter.galley(
        egui::pos2(rect.left() + 12.0, rect.bottom() - 18.0),
        cap_galley,
        ui.visuals().weak_text_color(),
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Default)]
pub(super) struct SettingsIoState {
    active: Option<(SettingsIoAction, Receiver<Result<(), String>>)>,
}

#[derive(Clone)]
enum SettingsIoAction {
    Density(crate::ui_theme::Density),
    Appearance {
        selected: crate::ui_theme::Appearance,
        previous: crate::ui_theme::Appearance,
    },
    RestoreBrowserTabs(bool),
    RollbackBrowserTabs {
        previous: bool,
        cause: String,
    },
    OpenDataDirectory(std::path::PathBuf),
}

impl TrackContentApp {
    pub(super) fn browser_screen(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        let (horizontal, vertical) = browser_screen_insets(ui.available_size());
        let mut browser_rect = None;
        let mut return_to_previous = false;
        let mut selected_surface = None;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(horizontal, vertical))
            .show(ui, |ui| {
                (browser_rect, return_to_previous, selected_surface) =
                    self.workspaces.sites_workspace.navigator_browser_ui(
                        ui,
                        &mut self.workspaces.webview_host,
                        None,
                        self.shell.browser_surface,
                    );
            });
        if let Some(surface) =
            selected_surface.filter(|surface| *surface != self.shell.browser_surface)
        {
            self.open_or_focus_tab(super::WorkspaceTab::browser(surface));
        }
        if return_to_previous {
            self.toggle_browser_screen();
            None
        } else {
            browser_rect
        }
    }

    /// True while the settings worker owns the single profile-preference write.
    pub(super) fn settings_write_in_flight(&self) -> bool {
        self.shell.settings_io.active.is_some()
    }

    pub(super) fn save_ui_density(&mut self, density: crate::ui_theme::Density) {
        let _ = self.try_save_ui_density(density);
    }

    pub(super) fn try_save_ui_density(
        &mut self,
        density: crate::ui_theme::Density,
    ) -> Result<(), String> {
        if density == self.shell.ui_density {
            return Ok(());
        }
        self.try_start_settings_io(SettingsIoAction::Density(density))
    }

    pub(super) fn save_ui_appearance(
        &mut self,
        appearance: crate::ui_theme::Appearance,
        ctx: &egui::Context,
    ) {
        let _ = self.try_save_ui_appearance(appearance, ctx);
    }

    pub(super) fn try_save_ui_appearance(
        &mut self,
        appearance: crate::ui_theme::Appearance,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if appearance == self.shell.ui_appearance {
            return Ok(());
        }
        if self.shell.settings_io.active.is_some() {
            return Err("Une autre préférence est en cours d’enregistrement.".into());
        }
        let previous = self.shell.ui_appearance;
        self.shell.ui_appearance = appearance;
        appearance.apply(ctx);
        crate::ui_theme::configure(ctx, self.shell.ui_density);
        let result = self.try_start_settings_io(SettingsIoAction::Appearance {
            selected: appearance,
            previous,
        });
        if result.is_err() {
            self.shell.ui_appearance = previous;
            previous.apply(ctx);
            crate::ui_theme::configure(ctx, self.shell.ui_density);
        }
        ctx.request_repaint();
        result
    }

    pub(super) fn save_browser_restore_tabs(&mut self, enabled: bool) {
        let _ = self.try_save_browser_restore_tabs(enabled);
    }

    pub(super) fn try_save_browser_restore_tabs(&mut self, enabled: bool) -> Result<(), String> {
        if enabled == self.shell.browser_restore_tabs {
            return Ok(());
        }
        self.try_start_settings_io(SettingsIoAction::RestoreBrowserTabs(enabled))
    }

    fn try_start_settings_io(&mut self, action: SettingsIoAction) -> Result<(), String> {
        if self.shell.settings_io.active.is_some() {
            return Err("Une autre préférence est en cours d’enregistrement.".into());
        }
        let (sender, receiver) = mpsc::channel();
        let worker_action = action.clone();
        let spawn = std::thread::Builder::new()
            .name("track-content-settings-io".to_owned())
            .spawn(move || {
                let result = match worker_action {
                    SettingsIoAction::Density(density) => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_text("ui_density", density.setting_value())
                        })
                    }
                    SettingsIoAction::Appearance { selected, .. } => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_text("ui_appearance", selected.setting_value())
                        })
                    }
                    SettingsIoAction::RestoreBrowserTabs(enabled) => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_value(
                                "sites_browser_restore_tabs_v1",
                                &serde_json::json!(enabled),
                            )
                        })
                    }
                    SettingsIoAction::RollbackBrowserTabs { previous, .. } => Database::open()
                        .and_then(|mut database| {
                            database.set_setting_value(
                                "sites_browser_restore_tabs_v1",
                                &serde_json::json!(previous),
                            )
                        }),
                    SettingsIoAction::OpenDataDirectory(path) => {
                        std::process::Command::new("explorer.exe")
                            .arg(&path)
                            .spawn()
                            .map(|_| ())
                            .map_err(|error| {
                                format!("Impossible d’ouvrir le dossier local : {error}")
                            })
                    }
                };
                let _ = sender.send(result);
            });
        match spawn {
            Ok(_) => {
                self.shell.settings_io.active = Some((action, receiver));
                self.shell.settings_feedback = Some(
                    match self
                        .shell
                        .settings_io
                        .active
                        .as_ref()
                        .map(|(action, _)| action)
                    {
                        Some(SettingsIoAction::RollbackBrowserTabs { .. }) => {
                            "Restauration de la préférence précédente du Navigateur…".to_owned()
                        }
                        Some(SettingsIoAction::OpenDataDirectory(_)) => {
                            "Ouverture du dossier local…".to_owned()
                        }
                        _ => "Enregistrement de la préférence sur ce profil Desktop…".to_owned(),
                    },
                );
                Ok(())
            }
            Err(error) => {
                let message = match &action {
                    SettingsIoAction::RollbackBrowserTabs { cause, .. } => format!(
                        "Le réglage du Navigateur n’a pas été appliqué ({cause}); la restauration de la préférence précédente n’a pas pu démarrer : {error}"
                    ),
                    SettingsIoAction::Appearance { previous, .. } => {
                        self.shell.ui_appearance = *previous;
                        format!(
                            "La bascule de thème n’a pas pu démarrer; l’apparence précédente est rétablie : {error}"
                        )
                    }
                    SettingsIoAction::OpenDataDirectory(_) => {
                        format!("Impossible de démarrer l’ouverture du dossier local : {error}")
                    }
                    _ => format!(
                        "L’enregistrement de la préférence n’a pas pu démarrer; le réglage précédent reste actif : {error}"
                    ),
                };
                self.shell.settings_feedback = Some(message.clone());
                Err(message)
            }
        }
    }

    pub(super) fn poll_settings_io(&mut self, ctx: &egui::Context) {
        let completed = match self.shell.settings_io.active.as_ref() {
            Some((action, receiver)) => match receiver.try_recv() {
                Ok(result) => Some((action.clone(), result)),
                Err(mpsc::TryRecvError::Disconnected) => Some((
                    action.clone(),
                    Err("Le worker d’enregistrement s’est interrompu.".to_owned()),
                )),
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                    None
                }
            },
            None => None,
        };
        let Some((action, result)) = completed else {
            return;
        };
        self.shell.settings_io.active = None;
        match (action, result) {
            (SettingsIoAction::Density(density), Ok(())) => {
                self.shell.ui_density = density;
                self.shell.settings_feedback = Some(match density {
                    crate::ui_theme::Density::Compact => {
                        "Densité compacte enregistrée sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Density::Standard => {
                        "Densité standard enregistrée sur ce profil Desktop.".to_owned()
                    }
                });
            }
            (
                SettingsIoAction::Appearance {
                    selected: appearance,
                    ..
                },
                Ok(()),
            ) => {
                self.shell.settings_feedback = Some(match appearance {
                    crate::ui_theme::Appearance::Light => {
                        "Thème clair enregistré sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Appearance::Dark => {
                        "Thème sombre enregistré sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Appearance::Auto => {
                        "Thème automatique enregistré; l’application suit Windows.".to_owned()
                    }
                });
            }
            (SettingsIoAction::RestoreBrowserTabs(enabled), Ok(())) => {
                match self
                    .workspaces
                    .sites_workspace
                    .set_restore_browser_tabs_enabled(enabled)
                {
                    Ok(()) => {
                        self.shell.browser_restore_tabs = enabled;
                        self.shell.settings_feedback = Some(if enabled {
                            "Les adresses du Navigateur seront restaurées à sa prochaine ouverture."
                                .to_owned()
                        } else {
                            "La sauvegarde des onglets du Navigateur a été effacée.".to_owned()
                        });
                    }
                    Err(error) => {
                        if let Err(rollback_error) = self.try_start_settings_io(
                            SettingsIoAction::RollbackBrowserTabs {
                                previous: self.shell.browser_restore_tabs,
                                cause: error.clone(),
                            },
                        ) {
                            self.shell.settings_feedback = Some(format!(
                                "Le réglage du Navigateur est resté inchangé; sa mise à jour a échoué ({error}) et la restauration de la préférence précédente n’a pas pu démarrer : {rollback_error}"
                            ));
                        }
                    }
                }
            }
            (SettingsIoAction::RollbackBrowserTabs { cause, .. }, Ok(())) => {
                self.shell.settings_feedback = Some(format!(
                    "Le réglage du Navigateur est resté inchangé; sa mise à jour a échoué : {cause}"
                ));
            }
            (SettingsIoAction::RollbackBrowserTabs { cause, .. }, Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "Le réglage du Navigateur n’a pas été appliqué ({cause}) et la restauration de la préférence précédente a échoué : {error}"
                ));
            }
            (SettingsIoAction::Appearance { previous, .. }, Err(error)) => {
                self.shell.ui_appearance = previous;
                previous.apply(ctx);
                crate::ui_theme::configure(ctx, self.shell.ui_density);
                ctx.request_repaint();
                self.shell.settings_feedback = Some(format!(
                    "La préférence de thème n’a pas pu être enregistrée; l’apparence précédente est rétablie : {error}"
                ));
            }
            (SettingsIoAction::Density(_), Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "La préférence n’a pas été enregistrée; le réglage précédent reste actif : {error}"
                ));
            }
            (SettingsIoAction::RestoreBrowserTabs(_), Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "La préférence du Navigateur n’a pas été enregistrée; l’état précédent reste actif : {error}"
                ));
            }
            (SettingsIoAction::OpenDataDirectory(_), Ok(())) => {
                self.shell.settings_feedback = Some("Dossier local ouvert.".to_owned());
            }
            (SettingsIoAction::OpenDataDirectory(_), Err(error)) => {
                self.shell.settings_feedback = Some(error);
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn settings_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut active_tab = active_settings_dashboard_tab(&ctx);

        let outer_size = ui.available_size();
        let content_width = outer_size.x.min(1180.0).max(320.0);
        let side_pad = ((outer_size.x - content_width) * 0.5).max(8.0);
        let inner_width = (content_width - 16.0).max(300.0);
        let fixed_shell = inner_width >= 860.0 && outer_size.y >= 460.0;

        if fixed_shell {
            ui.horizontal_top(|ui| {
                ui.add_space(side_pad);
                ui.allocate_ui_with_layout(
                    egui::vec2(inner_width, outer_size.y),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.add_space(6.0);
                        self.settings_dashboard_header(ui);
                        ui.add_space(14.0);
                        self.settings_dashboard_kpi_strip(ui, &mut active_tab);
                        ui.add_space(16.0);

                        let body_height = (ui.available_height() - 4.0).max(200.0);
                        let nav_width = if inner_width >= 1080.0 {
                            224.0
                        } else {
                            198.0
                        };
                        let gap = 16.0;
                        let main_width = (inner_width - nav_width - gap).max(360.0);

                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(nav_width, body_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    self.settings_dashboard_nav_rail(ui, &mut active_tab);
                                },
                            );
                            ui.add_space(gap);
                            ui.allocate_ui_with_layout(
                                egui::vec2(main_width, body_height),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt(("settings-dashboard-body-scroll", active_tab))
                                        .max_height(body_height)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            let scroll_inner_w = (main_width - 14.0).max(320.0);
                                            ui.allocate_ui_with_layout(
                                                egui::vec2(scroll_inner_w, ui.available_height()),
                                                egui::Layout::top_down(egui::Align::Min),
                                                |ui| {
                                                    self.settings_dashboard_body(
                                                        ui,
                                                        &mut active_tab,
                                                    );
                                                    ui.add_space(20.0);
                                                },
                                            );
                                        });
                                },
                            );
                        });
                    },
                );
            });
        } else {
            egui::ScrollArea::vertical()
                .id_salt("settings-dashboard-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let avail_w = ui.available_width();
                    let w = avail_w.min(1180.0).max(320.0);
                    let pad = ((avail_w - w) * 0.5).max(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.allocate_ui_with_layout(
                            egui::vec2(w - 16.0, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.add_space(6.0);
                                self.settings_dashboard_header(ui);
                                ui.add_space(14.0);
                                self.settings_dashboard_kpi_strip(ui, &mut active_tab);
                                ui.add_space(14.0);
                                dashboard_segmented_track(ui, |ui| {
                                    for tab in SettingsDashboardTab::ALL {
                                        if dashboard_segmented_option(
                                            ui,
                                            active_tab == tab,
                                            tab.label(),
                                        )
                                        .clicked()
                                        {
                                            active_tab = tab;
                                        }
                                    }
                                });
                                ui.add_space(12.0);
                                self.settings_dashboard_body(ui, &mut active_tab);
                                ui.add_space(24.0);
                            },
                        );
                    });
                });
        }

        set_settings_dashboard_tab(&ctx, active_tab);
    }

    fn settings_dashboard_header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    egui::RichText::new("CENTRE DE CONTRÔLE")
                        .size(10.5)
                        .strong()
                        .color(crate::ui_theme::accent(ui)),
                );
                ui.label(
                    egui::RichText::new("Paramètres de l’espace de travail")
                        .size(24.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Préférences du profil Desktop, synchronisation Google Drive et informations système.",
                    )
                    .size(12.5)
                    .color(ui.visuals().weak_text_color()),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version_label = format!("Desktop v{}", env!("CARGO_PKG_VERSION"));
                dashboard_status_badge(ui, &version_label, crate::ui_theme::accent(ui));
            });
        });
    }

    fn settings_dashboard_kpi_strip(
        &self,
        ui: &mut egui::Ui,
        active_tab: &mut SettingsDashboardTab,
    ) {
        let drive_kpi = self.google_drive_dashboard_kpi(ui);
        let auto_sync_kpi = self.google_drive_auto_sync_kpi(ui);

        let appearance_label = match self.shell.ui_appearance {
            crate::ui_theme::Appearance::Dark => "Sombre",
            crate::ui_theme::Appearance::Light => "Clair",
            crate::ui_theme::Appearance::Auto => "Automatique",
        };
        let density_label = match self.shell.ui_density {
            crate::ui_theme::Density::Standard => "Standard",
            crate::ui_theme::Density::Compact => "Compact",
        };
        let panel_detail = format!(
            "Panneau {} · {}",
            match self.shell.layout_preferences.panel_dock {
                crate::layout::DockPosition::Right => "à droite",
                crate::layout::DockPosition::Bottom => "en bas",
            },
            if self.shell.layout_preferences.panel_visible {
                "visible"
            } else {
                "masqué"
            }
        );

        let project_active = !self.shell.project_id.is_empty();
        let project_title = if project_active && !self.shell.project_title.trim().is_empty() {
            self.shell.project_title.trim().to_owned()
        } else if project_active {
            self.shell.project_id.clone()
        } else {
            "Aucun projet".to_owned()
        };
        let project_detail = if !self.shell.draft_id.trim().is_empty() {
            "Liaison CapCut active"
        } else if project_active {
            "Projet local ouvert"
        } else {
            "Ouvre un projet dans Projets"
        };
        let project_dot = if project_active {
            crate::ui_theme::success(ui)
        } else {
            ui.visuals().weak_text_color()
        };

        let avail = ui.available_width();
        let gap = 12.0;
        let cols = if avail >= 820.0 {
            4
        } else if avail >= 480.0 {
            2
        } else {
            1
        };
        let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32).floor().max(160.0);

        let ui_value = format!("{appearance_label} · {density_label}");

        if cols == 4 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    drive_kpi.0,
                    "GOOGLE DRIVE",
                    &drive_kpi.1,
                    &drive_kpi.2,
                    *active_tab == SettingsDashboardTab::GoogleDrive,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::GoogleDrive;
                }
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    auto_sync_kpi.0,
                    "SYNCHRONISATION",
                    &auto_sync_kpi.1,
                    &auto_sync_kpi.2,
                    *active_tab == SettingsDashboardTab::GoogleDrive,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::GoogleDrive;
                }
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    crate::ui_theme::accent(ui),
                    "INTERFACE",
                    &ui_value,
                    &panel_detail,
                    *active_tab == SettingsDashboardTab::Appearance,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::Appearance;
                }
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    project_dot,
                    "PROJET ACTIF",
                    &project_title,
                    project_detail,
                    *active_tab == SettingsDashboardTab::System,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::System;
                }
            });
        } else if cols == 2 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    drive_kpi.0,
                    "GOOGLE DRIVE",
                    &drive_kpi.1,
                    &drive_kpi.2,
                    *active_tab == SettingsDashboardTab::GoogleDrive,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::GoogleDrive;
                }
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    auto_sync_kpi.0,
                    "SYNCHRONISATION",
                    &auto_sync_kpi.1,
                    &auto_sync_kpi.2,
                    *active_tab == SettingsDashboardTab::GoogleDrive,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::GoogleDrive;
                }
            });
            ui.add_space(gap);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    crate::ui_theme::accent(ui),
                    "INTERFACE",
                    &ui_value,
                    &panel_detail,
                    *active_tab == SettingsDashboardTab::Appearance,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::Appearance;
                }
                if dashboard_kpi_card(
                    ui,
                    card_w,
                    project_dot,
                    "PROJET ACTIF",
                    &project_title,
                    project_detail,
                    *active_tab == SettingsDashboardTab::System,
                )
                .clicked()
                {
                    *active_tab = SettingsDashboardTab::System;
                }
            });
        } else {
            for (dot, eye, val, det, target) in [
                (
                    drive_kpi.0,
                    "GOOGLE DRIVE",
                    drive_kpi.1,
                    drive_kpi.2,
                    SettingsDashboardTab::GoogleDrive,
                ),
                (
                    auto_sync_kpi.0,
                    "SYNCHRONISATION",
                    auto_sync_kpi.1,
                    auto_sync_kpi.2,
                    SettingsDashboardTab::GoogleDrive,
                ),
                (
                    crate::ui_theme::accent(ui),
                    "INTERFACE",
                    ui_value,
                    panel_detail,
                    SettingsDashboardTab::Appearance,
                ),
                (
                    project_dot,
                    "PROJET ACTIF",
                    project_title,
                    project_detail.to_owned(),
                    SettingsDashboardTab::System,
                ),
            ] {
                if dashboard_kpi_card(ui, card_w, dot, eye, &val, &det, *active_tab == target)
                    .clicked()
                {
                    *active_tab = target;
                }
                ui.add_space(8.0);
            }
        }
    }

    fn settings_dashboard_nav_rail(
        &self,
        ui: &mut egui::Ui,
        active_tab: &mut SettingsDashboardTab,
    ) {
        let (fill, stroke) = dashboard_card_surface(ui);
        let accent = crate::ui_theme::accent(ui);
        let drive_dot = self.google_drive_dashboard_kpi(ui).0;

        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width().max(150.0));
                ui.label(
                    egui::RichText::new("SECTIONS")
                        .size(10.0)
                        .strong()
                        .color(ui.visuals().weak_text_color()),
                );
                ui.add_space(6.0);

                for tab in SettingsDashboardTab::ALL {
                    let selected = *active_tab == tab;
                    let width = ui.available_width().max(120.0);
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(width, 46.0), egui::Sense::click());
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(
                            rect,
                            egui::CornerRadius::same(8),
                            accent.gamma_multiply(if ui.visuals().dark_mode { 0.16 } else { 0.12 }),
                        );
                        painter.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(rect.left() + 2.0, rect.top() + 8.0),
                                egui::pos2(rect.left() + 5.0, rect.bottom() - 8.0),
                            ),
                            egui::CornerRadius::same(2),
                            accent,
                        );
                    } else if response.hovered() {
                        painter.rect_filled(
                            rect,
                            egui::CornerRadius::same(8),
                            ui.visuals().widgets.hovered.bg_fill,
                        );
                    }

                    let title_color = if selected {
                        accent
                    } else {
                        ui.visuals().text_color()
                    };
                    painter.text(
                        egui::pos2(rect.left() + 14.0, rect.top() + 15.0),
                        egui::Align2::LEFT_CENTER,
                        tab.label(),
                        egui::FontId::proportional(13.0),
                        title_color,
                    );
                    let sub_galley = super::native_titlebar::truncate_single_line(
                        painter,
                        tab.subtitle(),
                        egui::FontId::proportional(10.5),
                        ui.visuals().weak_text_color(),
                        (rect.width() - 28.0).max(40.0),
                    );
                    painter.galley(
                        egui::pos2(rect.left() + 14.0, rect.bottom() - 16.0),
                        sub_galley,
                        ui.visuals().weak_text_color(),
                    );

                    if tab == SettingsDashboardTab::GoogleDrive {
                        painter.circle_filled(
                            egui::pos2(rect.right() - 12.0, rect.top() + 15.0),
                            3.5,
                            drive_dot,
                        );
                    }

                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        *active_tab = tab;
                    }
                    ui.add_space(4.0);
                }
            });

        if self.shell.settings_feedback.is_some() || self.shell.layout_feedback.is_some() {
            ui.add_space(10.0);
            let (sub_fill, sub_stroke) = dashboard_subsurface(ui);
            egui::Frame::new()
                .fill(sub_fill)
                .stroke(egui::Stroke::new(1.0, sub_stroke))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("ACTIVITÉ")
                            .size(9.5)
                            .strong()
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(4.0);
                    if let Some(message) = &self.shell.settings_feedback {
                        ui.label(egui::RichText::new(message).size(11.5));
                    }
                    if let Some(result) = &self.shell.layout_feedback {
                        match result {
                            Ok(msg) => {
                                ui.colored_label(
                                    crate::ui_theme::success(ui),
                                    egui::RichText::new(msg).size(11.5),
                                );
                            }
                            Err(msg) => {
                                ui.colored_label(
                                    crate::ui_theme::error(ui),
                                    egui::RichText::new(msg).size(11.5),
                                );
                            }
                        }
                    }
                });
        }
    }

    fn settings_dashboard_body(
        &mut self,
        ui: &mut egui::Ui,
        active_tab: &mut SettingsDashboardTab,
    ) {
        match *active_tab {
            SettingsDashboardTab::Overview => {
                self.settings_overview_tab(ui, active_tab);
            }
            SettingsDashboardTab::GoogleDrive => {
                self.settings_google_drive_section(ui);
            }
            SettingsDashboardTab::Appearance => {
                self.settings_preferences_column(ui);
            }
            SettingsDashboardTab::System => {
                self.settings_information_column(ui);
            }
        }
    }

    fn settings_overview_tab(
        &mut self,
        ui: &mut egui::Ui,
        active_tab: &mut SettingsDashboardTab,
    ) {
        let mut go_drive = false;
        let mut go_appearance = false;

        let wide = ui.available_width() >= 680.0;
        if wide {
            let gap = 14.0;
            let col_w = ((ui.available_width() - gap) * 0.5).floor();
            let row_min_h = 316.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        go_drive = self.settings_google_drive_overview_card(ui, row_min_h);
                    },
                );
                ui.add_space(gap);
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        go_appearance = self.settings_appearance_overview_card(ui, row_min_h);
                    },
                );
            });
        } else {
            go_drive = self.settings_google_drive_overview_card(ui, 0.0);
            ui.add_space(12.0);
            go_appearance = self.settings_appearance_overview_card(ui, 0.0);
        }

        ui.add_space(14.0);
        let go_system = self.settings_system_overview_card(ui);

        if go_drive {
            *active_tab = SettingsDashboardTab::GoogleDrive;
        } else if go_appearance {
            *active_tab = SettingsDashboardTab::Appearance;
        } else if go_system {
            *active_tab = SettingsDashboardTab::System;
        }
    }

    fn settings_appearance_overview_card(&mut self, ui: &mut egui::Ui, min_height: f32) -> bool {
        let settings_busy = self.shell.settings_io.active.is_some();
        let mut selected_appearance = None;
        let mut selected_density = None;
        let mut panel_visible = self.shell.layout_preferences.panel_visible;
        let mut open_full = false;

        dashboard_card_sized(
            ui,
            "Apparence & interface",
            Some("Thème visuel, densité et panneau latéral."),
            min_height,
            |_| {},
            |ui| {
                ui.add_enabled_ui(!settings_busy, |ui| {
                    ui.label(
                        egui::RichText::new("Thème")
                            .size(12.0)
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(3.0);
                    dashboard_segmented_track(ui, |ui| {
                        for (appearance, label) in [
                            (crate::ui_theme::Appearance::Light, "Clair"),
                            (crate::ui_theme::Appearance::Dark, "Sombre"),
                            (crate::ui_theme::Appearance::Auto, "Auto"),
                        ] {
                            if dashboard_segmented_option(
                                ui,
                                self.shell.ui_appearance == appearance,
                                label,
                            )
                            .clicked()
                            {
                                selected_appearance = Some(appearance);
                            }
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Densité")
                            .size(12.0)
                            .color(ui.visuals().weak_text_color()),
                    );
                    ui.add_space(3.0);
                    dashboard_segmented_track(ui, |ui| {
                        for (density, label) in [
                            (crate::ui_theme::Density::Standard, "Standard"),
                            (crate::ui_theme::Density::Compact, "Compact"),
                        ] {
                            if dashboard_segmented_option(
                                ui,
                                self.shell.ui_density == density,
                                label,
                            )
                            .clicked()
                            {
                                selected_density = Some(density);
                            }
                        }
                    });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    dashboard_toggle_switch(ui, &mut panel_visible);
                    ui.label(egui::RichText::new("Afficher le panneau commun").size(12.5));
                });

                ui.add_space(12.0);
                if dashboard_secondary_button(ui, true, "Tous les réglages d’interface").clicked() {
                    open_full = true;
                }
            },
        );

        if let Some(appearance) = selected_appearance {
            self.save_ui_appearance(appearance, ui.ctx());
        }
        if let Some(density) = selected_density {
            self.save_ui_density(density);
        }
        if panel_visible != self.shell.layout_preferences.panel_visible {
            self.shell.layout_preferences.panel_visible = panel_visible;
            self.workspaces.panel.set_visible(panel_visible);
            self.mark_layout_preferences_dirty();
        }
        open_full
    }

    fn settings_system_overview_card(&mut self, ui: &mut egui::Ui) -> bool {
        let mut open_full = false;
        dashboard_card_with_header_right(
            ui,
            "Projet actif & environnement local",
            Some("Contexte utilisé par les modules, agents et la synchronisation Drive."),
            |ui| {
                if dashboard_secondary_button(ui, true, "Détails système").clicked() {
                    open_full = true;
                }
            },
            |ui| {
                if self.shell.project_id.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Aucun projet actif sélectionné. Ouvre un projet depuis la barre Projets.",
                        )
                        .color(ui.visuals().weak_text_color()),
                    );
                } else {
                    let title = self.shell.project_title.trim();
                    if !title.is_empty() {
                        ui.label(egui::RichText::new(title).size(14.5).strong());
                        ui.add_space(6.0);
                    }
                    let project_id = self.shell.project_id.clone();
                    let draft_id = self.shell.draft_id.clone();
                    if ui.available_width() >= 820.0 && !draft_id.trim().is_empty() {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            self.settings_copy_pill(ui, "projectId", &project_id);
                            self.settings_copy_pill(ui, "draftId", &draft_id);
                        });
                    } else {
                        self.settings_copy_pill(ui, "projectId", &project_id);
                        if !draft_id.trim().is_empty() {
                            ui.add_space(6.0);
                            self.settings_copy_pill(ui, "draftId", &draft_id);
                        }
                    }
                }

                if let Some(local_app_data) =
                    crate::desktop_data::local_root_os().map(std::path::PathBuf::from)
                {
                    let data_directory = local_app_data.join("TrackContent").join("Desktop");
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("Données locales :")
                                .size(12.0)
                                .color(ui.visuals().weak_text_color()),
                        );
                        ui.monospace(data_directory.display().to_string());
                        if dashboard_secondary_button(
                            ui,
                            self.shell.settings_io.active.is_none(),
                            "Ouvrir le dossier",
                        )
                        .clicked()
                            && let Err(error) = self.try_start_settings_io(
                                SettingsIoAction::OpenDataDirectory(data_directory),
                            )
                        {
                            self.shell.settings_feedback = Some(error);
                        }
                    });
                }
            },
        );
        open_full
    }

    fn settings_copy_pill(&mut self, ui: &mut egui::Ui, key: &str, value: &str) {
        let (fill, stroke) = dashboard_subsurface(ui);
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        egui::RichText::new(key)
                            .size(11.0)
                            .strong()
                            .color(crate::ui_theme::accent(ui)),
                    );
                    ui.add(
                        egui::Label::new(egui::RichText::new(value).monospace()).truncate(),
                    )
                    .on_hover_text(value);
                    if ui.small_button("Copier").clicked() {
                        ui.ctx().copy_text(value.to_owned());
                        self.shell.settings_feedback = Some(format!("{key} copié."));
                    }
                });
            });
    }

    fn settings_preferences_column(&mut self, ui: &mut egui::Ui) {
        let settings_busy = self.shell.settings_io.active.is_some();
        let mut selected_appearance = None;
        let mut selected_density = None;
        let mut restore_browser_tabs = self.shell.browser_restore_tabs;
        let mut panel_visible = self.shell.layout_preferences.panel_visible;
        let mut panel_dock = self.shell.layout_preferences.panel_dock;
        let mut reset_layout = false;

        dashboard_card(
            ui,
            "Thème visuel",
            Some("Choisis l’apparence générale de l’application sur ce profil Windows."),
            |ui| {
                let avail = ui.available_width();
                let gap = 12.0;
                let cols = if avail >= 520.0 { 3 } else { 1 };
                let card_w = ((avail - gap * (cols - 1) as f32) / cols as f32)
                    .floor()
                    .max(150.0);

                ui.add_enabled_ui(!settings_busy, |ui| {
                    let options = [
                        (
                            crate::ui_theme::Appearance::Light,
                            "Clair",
                            "Surface claire haute lisibilité",
                        ),
                        (
                            crate::ui_theme::Appearance::Dark,
                            "Sombre",
                            "Palette studio confortable",
                        ),
                        (
                            crate::ui_theme::Appearance::Auto,
                            "Automatique",
                            "Suit le thème Windows",
                        ),
                    ];
                    if cols == 3 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for (appearance, label, caption) in options {
                                if theme_preview_card(
                                    ui,
                                    appearance,
                                    label,
                                    caption,
                                    self.shell.ui_appearance == appearance,
                                    card_w,
                                )
                                .clicked()
                                {
                                    selected_appearance = Some(appearance);
                                }
                            }
                        });
                    } else {
                        for (appearance, label, caption) in options {
                            if theme_preview_card(
                                ui,
                                appearance,
                                label,
                                caption,
                                self.shell.ui_appearance == appearance,
                                card_w,
                            )
                            .clicked()
                            {
                                selected_appearance = Some(appearance);
                            }
                            ui.add_space(8.0);
                        }
                    }
                });

                let system_theme = ui.ctx().input(|input| input.raw.system_theme);
                let status_text = match self.shell.ui_appearance {
                    crate::ui_theme::Appearance::Auto => match system_theme {
                        Some(egui::Theme::Dark) => {
                            "Mode automatique : thème Windows détecté (sombre)."
                        }
                        Some(egui::Theme::Light) => {
                            "Mode automatique : thème Windows détecté (clair)."
                        }
                        None => "Mode automatique : thème Windows en attente de détection.",
                    },
                    crate::ui_theme::Appearance::Light => "Thème clair actif sur ce profil.",
                    crate::ui_theme::Appearance::Dark => "Thème sombre actif sur ce profil.",
                };
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(status_text)
                        .size(11.5)
                        .color(ui.visuals().weak_text_color()),
                );
            },
        );

        ui.add_space(14.0);
        dashboard_card(
            ui,
            "Densité, navigateur & panneaux",
            Some("Ajuste l’espacement des contrôles et la disposition de l’espace partagé."),
            |ui| {
                dashboard_setting_row(
                    ui,
                    "Densité de l’interface",
                    "Compact resserre les marges pour afficher plus de données. Standard garde la présentation équilibrée.",
                    |controls| {
                        controls.add_enabled_ui(!settings_busy, |ui| {
                            dashboard_segmented_track(ui, |ui| {
                                for (density, label) in [
                                    (crate::ui_theme::Density::Standard, "Standard"),
                                    (crate::ui_theme::Density::Compact, "Compact"),
                                ] {
                                    if dashboard_segmented_option(
                                        ui,
                                        self.shell.ui_density == density,
                                        label,
                                    )
                                    .clicked()
                                    {
                                        selected_density = Some(density);
                                    }
                                }
                            });
                        });
                    },
                );
                dashboard_row_divider(ui);
                dashboard_setting_row(
                    ui,
                    "Navigateur intégré",
                    "Restaure les adresses ouvertes et l’onglet actif au redémarrage (hors historique arrière/avant).",
                    |controls| {
                        controls.add_enabled_ui(!settings_busy, |ui| {
                            ui.horizontal(|ui| {
                                dashboard_toggle_switch(ui, &mut restore_browser_tabs);
                                ui.label("Restaurer les onglets du Navigateur");
                            });
                        });
                    },
                );
                dashboard_row_divider(ui);
                dashboard_setting_row(
                    ui,
                    "Disposition des panneaux",
                    "Masquer le panneau commun conserve toutes ses sessions ouvertes en arrière-plan.",
                    |controls| {
                        controls.vertical(|ui| {
                            ui.horizontal(|ui| {
                                dashboard_toggle_switch(ui, &mut panel_visible);
                                ui.label("Panneau commun visible");
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                dashboard_segmented_track(ui, |ui| {
                                    if dashboard_segmented_option(
                                        ui,
                                        panel_dock == crate::layout::DockPosition::Right,
                                        "À droite",
                                    )
                                    .clicked()
                                    {
                                        panel_dock = crate::layout::DockPosition::Right;
                                    }
                                    if dashboard_segmented_option(
                                        ui,
                                        panel_dock == crate::layout::DockPosition::Bottom,
                                        "En bas",
                                    )
                                    .clicked()
                                    {
                                        panel_dock = crate::layout::DockPosition::Bottom;
                                    }
                                });
                                ui.add_space(6.0);
                                if dashboard_secondary_button(
                                    ui,
                                    true,
                                    "Réinitialiser la disposition",
                                )
                                .clicked()
                                {
                                    reset_layout = true;
                                }
                            });
                        });
                    },
                );
            },
        );

        if let Some(appearance) = selected_appearance {
            self.save_ui_appearance(appearance, ui.ctx());
        }
        if let Some(density) = selected_density {
            self.save_ui_density(density);
        }
        if restore_browser_tabs != self.shell.browser_restore_tabs {
            self.save_browser_restore_tabs(restore_browser_tabs);
        }
        if reset_layout {
            self.reset_layout_preferences(ui.ctx());
        } else if panel_visible != self.shell.layout_preferences.panel_visible
            || panel_dock != self.shell.layout_preferences.panel_dock
        {
            self.shell.layout_preferences.panel_visible = panel_visible;
            self.workspaces
                .panel
                .set_dock(&mut self.shell.layout_preferences, panel_dock);
            self.workspaces.panel.set_visible(panel_visible);
            self.mark_layout_preferences_dirty();
        }
    }

    fn settings_information_column(&mut self, ui: &mut egui::Ui) {
        dashboard_card(
            ui,
            "Projet actif",
            Some("Identifiants utilisés par les modules du Studio, les scripts agents et CapCut."),
            |ui| {
                if self.shell.project_id.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Aucun projet sélectionné. Choisis un projet dans la barre Projets.",
                        )
                        .color(ui.visuals().weak_text_color()),
                    );
                } else {
                    let project_title = self.shell.project_title.trim();
                    if !project_title.is_empty() {
                        ui.label(egui::RichText::new(project_title).size(15.0).strong());
                        ui.add_space(8.0);
                    }
                    let project_id = self.shell.project_id.clone();
                    let draft_id = self.shell.draft_id.clone();
                    self.settings_copy_pill(ui, "projectId", &project_id);
                    if !draft_id.is_empty() {
                        ui.add_space(6.0);
                        self.settings_copy_pill(ui, "draftId CapCut", &draft_id);
                    }
                }
            },
        );

        ui.add_space(14.0);
        dashboard_card(
            ui,
            "Stockage local & à propos",
            Some("Emplacement des bases SQLite, réglages et artefacts conservés sur ce PC."),
            |ui| {
                dashboard_setting_row(
                    ui,
                    "Dossier des données locales",
                    "Les projets et artefacts restent conservés sur le disque même après désinstallation.",
                    |ui| match crate::desktop_data::local_root_os().map(std::path::PathBuf::from) {
                        Some(local_app_data) => {
                            let data_directory =
                                local_app_data.join("TrackContent").join("Desktop");
                            let (fill, stroke) = dashboard_subsurface(ui);
                            egui::Frame::new()
                                .fill(fill)
                                .stroke(egui::Stroke::new(1.0, stroke))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.monospace(data_directory.display().to_string());
                                });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                if dashboard_secondary_button(ui, true, "Copier le chemin")
                                    .clicked()
                                {
                                    ui.ctx().copy_text(data_directory.display().to_string());
                                    self.shell.settings_feedback =
                                        Some("Chemin du dossier local copié.".to_owned());
                                }
                                if dashboard_primary_button(
                                    ui,
                                    self.shell.settings_io.active.is_none(),
                                    "Ouvrir dans l’Explorateur",
                                )
                                .clicked()
                                    && let Err(error) = self.try_start_settings_io(
                                        SettingsIoAction::OpenDataDirectory(data_directory),
                                    )
                                {
                                    self.shell.settings_feedback = Some(error);
                                }
                            });
                        }
                        None => {
                            ui.colored_label(
                                crate::ui_theme::error(ui),
                                "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR).",
                            );
                        }
                    },
                );
                dashboard_row_divider(ui);
                dashboard_setting_row(
                    ui,
                    "Version de l’application",
                    "Application desktop native Rust (eframe/egui + SQLite).",
                    |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Track Content Desktop · v{}",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .strong(),
                            );
                        });
                    },
                );
            },
        );
    }

    /// Modale de création en deux temps : format et profil d'abord, titre ensuite,
    /// pour que la saisie du titre déclenche seule l'aperçu du gestionnaire de dossiers.
    pub(super) fn projects_creation_modal_ui(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("projects-creation-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    ctx.content_rect().size().max(egui::vec2(1.0, 1.0)),
                    egui::Sense::drag(),
                );
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(150),
                );
            });
        let step = self.project_catalog.creation_step;
        let busy = self.project_catalog.creation_rx.is_some();
        let mut cancel = false;
        egui::Window::new("Nouveau projet vidéo")
            .id(egui::Id::new("projects-creation-modal"))
            .order(egui::Order::Middle)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(560.0);
                match step {
                    ProjectCreationStep::Format => self.projects_creation_format_step_ui(ui),
                    ProjectCreationStep::Details => self.projects_creation_details_step_ui(ui),
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if step == ProjectCreationStep::Details
                        && ui.add_enabled(!busy, egui::Button::new("Retour")).clicked()
                    {
                        self.project_catalog.creation_step = ProjectCreationStep::Format;
                        self.project_catalog.creation_preview = None;
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("Annuler"))
                        .clicked()
                    {
                        cancel = true;
                    }
                    if busy {
                        ui.spinner();
                        ui.small("Vérification des services et du registre commun…");
                    }
                });
            });
        // Échapper ferme la modale, mais jamais pendant la création : le gestionnaire
        // de dossiers est déjà lancé et son reçu ouvrira le Studio de toute façon.
        if cancel || (!busy && ctx.input(|input| input.key_pressed(egui::Key::Escape))) {
            self.close_project_creation();
        }
    }

    fn projects_creation_format_step_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("FORMAT DE SORTIE").small().strong());
        ui.small("Le premier montage du projet démarrera sur ce canevas.");
        let format = self.project_catalog.creation_format;
        let mut chosen_format = None;
        ui.horizontal_wrapped(|ui| {
            for ratio in crate::editing_studio::CompositionAspectRatio::ALL {
                if ui
                    .selectable_label(format == ratio, ratio.label())
                    .clicked()
                {
                    chosen_format = Some(ratio);
                }
            }
        });
        if let Some(ratio) = chosen_format {
            self.project_catalog.creation_format = ratio;
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new("PROFIL DE PRODUCTION").small().strong());
        ui.small("Sert à préparer le plan de production; modifiable ensuite.");
        let recipes = self.shell.recipes.clone();
        let selected_recipe = self.project_catalog.creation_recipe;
        let mut chosen_recipe = None;
        egui::ScrollArea::vertical()
            .max_height(210.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, recipe) in recipes.iter().enumerate() {
                    let is_selected = selected_recipe == Some(index);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(is_selected, format!("{:02}", index + 1))
                            .clicked()
                        {
                            chosen_recipe = Some(index);
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(&recipe.title).strong())
                                    .frame(false)
                                    .selected(is_selected),
                            )
                            .clicked()
                        {
                            chosen_recipe = Some(index);
                        }
                        ui.small(recipe.content_family.as_str());
                    });
                }
            });
        if let Some(index) = chosen_recipe {
            self.project_catalog.creation_recipe = Some(index);
        }

        ui.add_space(10.0);
        if recipes.is_empty() {
            ui.small("Aucun profil chargé: la création reste possible sans plan de production.");
        }
        let proceed = egui::Button::new(
            egui::RichText::new("Continuer vers le titre")
                .strong()
                .color(crate::ui_theme::accent_text(ui)),
        )
        .fill(crate::ui_theme::accent(ui))
        .corner_radius(egui::CornerRadius::same(6));
        let ready = !recipes.is_empty() && self.project_catalog.creation_recipe.is_some();
        if ui.add_enabled(ready, proceed).clicked() {
            self.project_catalog.creation_step = ProjectCreationStep::Details;
            self.project_catalog.creation_preview = None;
        }
    }

    fn projects_creation_details_step_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(index) = self.project_catalog.creation_recipe
            && let Some(recipe) = self.shell.recipes.get(index)
        {
            ui.horizontal_wrapped(|ui| {
                ui.small(format!(
                    "Profil retenu : {:02} · {} · {}",
                    index + 1,
                    recipe.title,
                    recipe.content_family
                ));
                if ui.small_button("Changer").clicked() {
                    self.project_catalog.creation_step = ProjectCreationStep::Format;
                    self.project_catalog.creation_preview = None;
                }
            });
        }
        ui.label(format!(
            "Format du premier montage : {}",
            self.project_catalog.creation_format.label()
        ));
        ui.label("Titre exact du nouveau projet");
        if ui
            .text_edit_singleline(&mut self.project_catalog.creation_title)
            .changed()
        {
            self.project_catalog.creation_preview = None;
        }
        let busy = self.project_catalog.creation_rx.is_some();
        let title_is_empty = self.project_catalog.creation_title.is_empty();
        let preview_current = self
            .project_catalog
            .creation_preview
            .as_ref()
            .is_some_and(|value| {
                value["title"].as_str() == Some(self.project_catalog.creation_title.as_str())
            });
        let mut requested_preview = false;
        let mut requested_create = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !busy && !title_is_empty,
                    egui::Button::new("Vérifier le projet"),
                )
                .clicked()
            {
                requested_preview = true;
            }
            let create = egui::Button::new(
                egui::RichText::new("Créer et ouvrir le Studio")
                    .strong()
                    .color(crate::ui_theme::accent_text(ui)),
            )
            .fill(crate::ui_theme::accent(ui))
            .corner_radius(egui::CornerRadius::same(6));
            if ui.add_enabled(!busy && preview_current, create).clicked() {
                requested_create = true;
            }
        });
        if let Some(value) = &self.project_catalog.creation_preview {
            ui.label(format!(
                "Dossier prévu : {}",
                value["localId"].as_str().unwrap_or_default()
            ));
            ui.label(value["action"].as_str().unwrap_or_default());
        } else if !title_is_empty {
            ui.small("Aperçu obligatoire avant toute écriture dans le registre commun.");
        }
        if requested_preview || requested_create {
            let title = self.project_catalog.creation_title.clone();
            let preview = requested_preview && !requested_create;
            let (sender, receiver) = mpsc::channel();
            self.project_catalog.creation_rx = Some(receiver);
            self.shell.error = None;
            std::thread::spawn(move || {
                let _ = sender.send(crate::project_coordinator::run(&title, preview));
            });
        }
    }

    pub(super) fn close_project_creation(&mut self) {
        self.project_catalog.creation_open = false;
        self.project_catalog.creation_step = ProjectCreationStep::default();
        self.project_catalog.creation_recipe = None;
        self.project_catalog.creation_preview = None;
        self.project_catalog.creation_title.clear();
    }

    pub(super) fn import_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Prévisualiser l’import de la base D1");
        ui.label("La source est ouverte en lecture seule. Rien n’est copié dans Desktop avant ta confirmation dans cette fenêtre.");
        let project_import_busy = self.project_catalog.import_io.active.is_some()
            || self.project_catalog.active_project_save.active.is_some()
            || self
                .project_catalog
                .active_project_save
                .pending_project_id
                .is_some();
        if self.project_catalog.import_io.active.is_some() {
            ui.label("Un précontrôle ou import est en cours dans un worker; les commandes d’import sont suspendues jusqu’à son résultat.");
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Fichier SQLite");
            let response = ui.add_enabled(
                !project_import_busy,
                egui::TextEdit::singleline(&mut self.project_catalog.d1_source_path)
                    .desired_width(ui.available_width() - 155.0)
                    .hint_text("Chemin vers la base locale Wrangler · *.sqlite"),
            );
            if response.changed() {
                self.project_catalog.d1_preview = None;
                self.project_catalog.d1_report = None;
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Prévisualiser"))
                .clicked()
            {
                self.preview_d1_import();
            }
        });
        ui.small("La confirmation relit l’empreinte affichée et s’arrête si la source a changé depuis cet aperçu.");
        if let Some(preview) = self.project_catalog.d1_preview.clone() {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} projets", preview.project_count));
                ui.label(format!("{} nouveaux", preview.new_projects));
                ui.label(format!("{} identiques", preview.unchanged_projects));
                ui.label(format!(
                    "{} nouvelles révisions D1 courantes",
                    preview.new_d1_revisions
                ));
                ui.label(format!(
                    "{} checkpoints historiques",
                    preview.history_revisions_found
                ));
                ui.label(format!(
                    "{} conflits locaux conservés",
                    preview.local_conflicts
                ));
                ui.label(format!("{} liaisons sûres", preview.safe_links));
                ui.label(format!("{} liaisons bloquées", preview.blocked_links));
            });
            ui.small(format!("Source : {}", preview.source));
            ui.monospace(format!("Empreinte : {}", preview.source_fingerprint));
            egui::Grid::new("native-d1-import-preview")
                .striped(true)
                .num_columns(5)
                .show(ui, |ui| {
                    ui.strong("projectId");
                    ui.strong("Titre");
                    ui.strong("Import");
                    ui.strong("Liaison CapCut");
                    ui.strong("Détail");
                    ui.end_row();
                    for project in &preview.projects {
                        ui.label(&project.project_id);
                        ui.label(&project.title);
                        ui.label(&project.import_action);
                        ui.label(&project.link_status);
                        ui.label(project.issue.as_deref().unwrap_or("—"));
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            let label = if preview.local_conflicts > 0 || preview.blocked_links > 0 {
                "Importer en gardant visibles les conflits et liaisons bloquées"
            } else {
                "Confirmer l’import dans Desktop"
            };
            if ui
                .add_enabled(!project_import_busy, egui::Button::new(label))
                .clicked()
            {
                self.apply_d1_import();
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Effacer l’aperçu"))
                .clicked()
            {
                self.project_catalog.d1_preview = None;
            }
        }
        if let Some(report) = &self.project_catalog.d1_report {
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Reçu d’import");
                ui.label(format!("{} projets · {} révisions au total dont {} checkpoints historiques · {} liaisons · {} conflits conservés · {} liaisons bloquées", report.projects_imported, report.revisions_added, report.history_revisions_added, report.links_added, report.conflicts_preserved, report.blocked_links));
                if report.idempotent_replay {
                    ui.label(
                        "Cette source avait déjà été importée; aucune donnée n’a été réécrite.",
                    );
                }
                if ui.button("Copier le reçu JSON").clicked()
                    && let Ok(json) = serde_json::to_string_pretty(report)
                {
                    ui.ctx().copy_text(json);
                }
            });
        }
        ui.add_space(18.0);
        ui.separator();
        ui.heading("Importer l’export localStorage / IndexedDB");
        ui.label("Dans l’ancien /tools, utilise « Exporter les données locales pour Desktop », puis sélectionne le JSON téléchargé. Les clés et enregistrements sont conservés dans SQLite; les blobs sont écrits sur disque avec leur empreinte.");
        ui.horizontal(|ui| {
            ui.label("Export JSON");
            let response = ui.add_enabled(
                !project_import_busy,
                egui::TextEdit::singleline(&mut self.project_catalog.browser_export_path)
                    .desired_width(ui.available_width() - 150.0)
                    .hint_text("track-content-browser-export-….json"),
            );
            if response.changed() {
                self.project_catalog.browser_preview = None;
                self.project_catalog.browser_report = None;
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Prévisualiser"))
                .clicked()
            {
                self.preview_browser_import();
            }
        });
        ui.small("Limite actuelle de l’archive importable : 512 Mio. La copie navigateur source n’est jamais supprimée; l’empreinte doit être identique au moment de la confirmation.");
        if let Some(preview) = self.project_catalog.browser_preview.clone() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu de l’archive navigateur");
                ui.label(format!("{} clés localStorage · {} bases IndexedDB · {} magasins IndexedDB · {} enregistrements · {} exécutions historiques · {} versions de projet · {:.1} Mio de données binaires · {} conflits locaux · {} liaisons bloquées",
                    preview.local_storage_key_count, preview.indexed_database_count, preview.indexed_store_count, preview.indexed_record_count, preview.tool_runs_found, preview.project_versions_found,
                    preview.embedded_binary_bytes as f64 / 1_048_576.0, preview.local_conflicts, preview.blocked_links));
                ui.small(format!("Empreinte : {}", preview.source_fingerprint));
                if ui
                    .add_enabled(
                        !project_import_busy,
                        egui::Button::new("Confirmer l’import navigateur"),
                    )
                    .clicked()
                {
                    self.apply_browser_import();
                }
                if ui
                    .add_enabled(
                        !project_import_busy,
                        egui::Button::new("Effacer cet aperçu"),
                    )
                    .clicked()
                {
                    self.project_catalog.browser_preview = None;
                }
            });
        }
        if let Some(report) = &self.project_catalog.browser_report {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Reçu d’import navigateur");
                ui.label(format!("{} entrées de stockage navigateur · {} bases IndexedDB · {} magasins IndexedDB · {} exécutions intégrées · {} rejeux idempotents · {} versions d’exécution en conflit conservées · {} exécutions à vérifier · {} projets · {} révisions · {} conflits conservés · {} liaisons · {} fichiers · {} octets{}",
                    report.storage_entries_imported, report.indexed_databases_imported, report.indexed_stores_imported, report.tool_runs_imported, report.tool_runs_replayed, report.tool_run_conflicts_preserved,
                    report.blocked_tool_runs, report.projects_imported, report.project_revisions_added, report.conflicts_preserved,
                    report.links_added, report.binary_files_imported, report.binary_bytes_imported,
                    if report.idempotent_replay { " · déjà importé" } else { "" }));
                if ui.button("Copier le reçu navigateur JSON").clicked()
                    && let Ok(json) = serde_json::to_string_pretty(report)
                {
                    ui.ctx().copy_text(json);
                }
            });
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}

fn browser_screen_insets(_size: egui::Vec2) -> (i8, i8) {
    // The browser screen owns the full content canvas. Its rail, toolbar, and
    // framed CEF surface provide their own deliberate insets.
    (0, 0)
}
