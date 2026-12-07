use crate::storage::{ArtifactRecord, Database, OperationRecord};
use crate::project_media_paths::{ProjectMediaCategory, ProjectMediaPaths};
use crate::webview_host::{EmbeddedWebViewHost, Surface};
use eframe::egui;
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[cfg(windows)]
use wry::WebViewBuilderExtWindows;

#[path = "sites/agent_control.rs"]
mod agent_control;
#[path = "sites/bookmarks.rs"]
mod bookmarks;
#[cfg(windows)]
#[path = "sites/browser_sessions.rs"]
mod browser_sessions;
#[cfg(windows)]
#[path = "sites/browser_tab_rail.rs"]
mod browser_tab_rail;
#[cfg(windows)]
#[path = "sites/browser_tabs.rs"]
mod browser_tabs;
#[cfg(test)]
#[path = "sites/dock_ui_tests.rs"]
mod dock_ui_tests;
#[path = "sites/favorites_panel.rs"]
mod favorites_panel;
#[path = "sites/jobs_poll.rs"]
mod jobs_poll;
#[path = "sites/navigator_error_feedback.rs"]
mod navigator_error_feedback;
pub use navigator_error_feedback::IntegratedBrowserErrorSource;
use navigator_error_feedback::{
    BrowserErrorMessage, BrowserErrorPersistence, BrowserErrorSource, append_browser_error,
    should_show_browser_retry,
};
use bookmarks::normalize_navigation_url;
#[cfg(windows)]
#[path = "sites/flow_browser.rs"]
mod flow_browser;
#[cfg(windows)]
pub(crate) use flow_browser::embed::protocol::{
    Event as CefSurfaceEvent, SurfacePolicy as CefSurfacePolicy,
};
#[cfg(windows)]
pub(crate) use flow_browser::CefLocalSurface;

const MAX_REQUEST_BYTES: u64 = 1024 * 1024;
const MAX_DOWNLOAD_BYTES: u64 = 1024 * 1024 * 1024;
pub(crate) const MEDIA_SEARCH_QUERY_MAX_BYTES: usize = 200;
const BROWSER_TABS_WIDE_WIDTH: f32 = 560.0;
const BROWSER_TABS_COMPACT_RAIL_WIDTH: f32 = 44.0;
#[cfg(any(not(windows), test))]
const BROWSER_TABS_WIDE_LIST_WIDTH: f32 = 176.0;
const BROWSER_TABS_MAX_LIST_WIDTH: f32 = 220.0;
const BROWSER_TABS_MIN_VIEWPORT_WIDTH: f32 = 250.0;
const NAVIGATOR_STONE: egui::Color32 = egui::Color32::from_rgb(239, 235, 228);
const NAVIGATOR_RAIL: egui::Color32 = egui::Color32::from_rgb(246, 242, 236);
const NAVIGATOR_PLUM: egui::Color32 = egui::Color32::from_rgb(48, 34, 53);
const NAVIGATOR_PLUM_EDGE: egui::Color32 = egui::Color32::from_rgb(102, 84, 109);
const NAVIGATOR_PLUM_PILL: egui::Color32 = egui::Color32::from_rgb(69, 53, 75);
const NAVIGATOR_CORAL: egui::Color32 = egui::Color32::from_rgb(239, 127, 112);
const NAVIGATOR_TEXT: egui::Color32 = egui::Color32::from_rgb(49, 39, 53);
const NAVIGATOR_MUTED: egui::Color32 = egui::Color32::from_rgb(112, 101, 114);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrowserSurface {
    #[default]
    Navigator,
    HyperframesStudio,
}

pub(crate) fn browser_workspace_surface_picker(
    ui: &mut egui::Ui,
    active_surface: BrowserSurface,
) -> Option<BrowserSurface> {
    let items = [
        (
            BrowserSurface::Navigator,
            crate::shell_icons::Icon::Browser,
            "Navigateur",
            "Web et sessions",
            "Profils, onglets, favoris et navigation web.",
        ),
        (
            BrowserSurface::HyperframesStudio,
            crate::shell_icons::Icon::Play,
            "HyperFrames Studio",
            "Composition vidéo",
            "Studio de composition du projet actif.",
        ),
    ];
    let label = items
        .iter()
        .find(|(surface, ..)| *surface == active_surface)
        .map(|(_, _, label, ..)| *label)
        .unwrap_or("Navigateur");
    let trigger_width = ui.available_width().max(0.0);
    let compact_trigger = trigger_width < 110.0;
    let (trigger_rect, trigger_response) =
        ui.allocate_exact_size(egui::vec2(trigger_width, 42.0), egui::Sense::click());
    let trigger_response = trigger_response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Choisir un écran — {label}"));
    trigger_response.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(
            egui::WidgetType::ComboBox,
            ui.is_enabled(),
            "Sélecteur d’écran",
        );
        info.current_text_value = Some(label.to_owned());
        info
    });
    let hovered = trigger_response.hovered();
    let keyboard_focused = trigger_response.has_focus();
    let selected_fill = ui.visuals().selection.bg_fill;
    let selected_stroke = ui.visuals().selection.stroke;
    let text_color = ui.visuals().text_color();
    let weak_text_color = ui.visuals().weak_text_color();
    let relative_luminance = |color: egui::Color32| {
        let channel = |value: u8| {
            let srgb = f32::from(value) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    };
    let fill_luminance = relative_luminance(selected_fill);
    let stroke_luminance = relative_luminance(selected_stroke.color);
    let selected_text_color = if (stroke_luminance.max(fill_luminance) + 0.05)
        / (stroke_luminance.min(fill_luminance) + 0.05)
        >= 4.5
    {
        selected_stroke.color
    } else if fill_luminance < 0.5 {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    let trigger_fill = if hovered {
        ui.visuals().widgets.hovered.bg_fill
    } else if keyboard_focused {
        ui.visuals().widgets.active.bg_fill
    } else {
        egui::Color32::TRANSPARENT
    };
    let trigger_stroke = if hovered || keyboard_focused {
        selected_stroke
    } else {
        ui.visuals().widgets.noninteractive.bg_stroke
    };
    let painter = ui.painter();
    painter.rect_filled(trigger_rect, egui::CornerRadius::same(7), trigger_fill);
    painter.rect_stroke(
        trigger_rect,
        egui::CornerRadius::same(7),
        trigger_stroke,
        egui::StrokeKind::Inside,
    );

    let icon_rect = if compact_trigger {
        egui::Rect::from_center_size(
            egui::pos2(trigger_rect.center().x, trigger_rect.top() + 16.0),
            egui::vec2(22.0, 22.0),
        )
    } else {
        egui::Rect::from_min_size(
            egui::pos2(trigger_rect.left() + 6.0, trigger_rect.center().y - 13.0),
            egui::vec2(26.0, 26.0),
        )
    };
    painter.rect_filled(
        icon_rect,
        egui::CornerRadius::same(7),
        egui::Color32::from_rgb(83, 119, 70),
    );
    if let Some((_, icon, ..)) = items
        .iter()
        .find(|(surface, ..)| *surface == active_surface)
    {
        crate::shell_icons::paint(
            painter,
            icon_rect.shrink(if compact_trigger { 4.0 } else { 5.0 }),
            *icon,
            egui::Color32::WHITE,
        );
    }
    if !compact_trigger {
        let title_rect = egui::Rect::from_min_max(
            egui::pos2(icon_rect.right() + 7.0, trigger_rect.top()),
            egui::pos2(trigger_rect.right() - 26.0, trigger_rect.bottom()),
        );
        let font_id = egui::FontId::proportional(11.8);
        let labels: &[&str] = match active_surface {
            BrowserSurface::Navigator => &["Navigateur", "Nav."],
            BrowserSurface::HyperframesStudio => {
                &["HyperFrames Studio", "HyperFrames", "HF Studio", "HF"]
            }
        };
        let display_label = labels.iter().find(|candidate| {
            painter
                .layout_no_wrap(candidate.to_string(), font_id.clone(), text_color)
                .size()
                .x
                <= title_rect.width()
        });
        if let Some(display_label) = display_label {
            painter.with_clip_rect(title_rect).text(
                title_rect.left_center(),
                egui::Align2::LEFT_CENTER,
                *display_label,
                font_id,
                text_color,
            );
        }
    }
    let chevron_rect = if compact_trigger {
        egui::Rect::from_center_size(
            egui::pos2(trigger_rect.center().x, trigger_rect.bottom() - 6.0),
            egui::vec2(10.0, 8.0),
        )
    } else {
        egui::Rect::from_center_size(
            egui::pos2(trigger_rect.right() - 14.0, trigger_rect.center().y),
            egui::vec2(13.0, 13.0),
        )
    };
    crate::shell_icons::paint(
        painter,
        chevron_rect,
        crate::shell_icons::Icon::ChevronDown,
        ui.visuals().weak_text_color(),
    );

    let ctx = ui.ctx().clone();
    let popup_rect_id = egui::Id::new("browser-workspace-surface-picker-popup-rect");
    let keyboard_open_id = egui::Id::new("browser-workspace-surface-picker-keyboard-open");
    let dismissed_id = egui::Id::new("browser-workspace-surface-picker-dismissed");
    let previous_popup_rect = ctx.data(|data| data.get_temp::<egui::Rect>(popup_rect_id));
    let pointer_inside_menu = ctx
        .pointer_hover_pos()
        .is_some_and(|position| previous_popup_rect.is_some_and(|rect| rect.contains(position)));
    let mut dismissed = ctx
        .data(|data| data.get_temp::<bool>(dismissed_id))
        .unwrap_or(false);
    if !hovered && !pointer_inside_menu {
        dismissed = false;
    }
    let mut keyboard_open = ctx
        .data(|data| data.get_temp::<bool>(keyboard_open_id))
        .unwrap_or(false);
    if keyboard_focused
        && ctx.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        })
    {
        keyboard_open = !keyboard_open;
    }
    let escape_pressed = ctx.input(|input| input.key_pressed(egui::Key::Escape));
    if escape_pressed {
        keyboard_open = false;
        dismissed = true;
    }
    if trigger_response.clicked() {
        dismissed = false;
    }
    let menu_open = !dismissed
        && (hovered || pointer_inside_menu || trigger_response.clicked() || keyboard_open);
    if !menu_open {
        ctx.data_mut(|data| {
            data.remove::<egui::Rect>(popup_rect_id);
            data.insert_temp(keyboard_open_id, false);
            data.insert_temp(dismissed_id, dismissed);
        });
        return None;
    }

    let menu_width = if compact_trigger {
        trigger_rect.width()
    } else {
        trigger_rect.width() + 10.0
    };
    let mut requested = None;
    let mut menu_has_focus = false;
    let popup = egui::Area::new(egui::Id::new("browser-workspace-surface-picker-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(trigger_rect.left_bottom())
        .movable(false)
        .interactable(true)
        .constrain(true)
        .default_width(menu_width)
        .show(&ctx, |menu| {
            egui::Frame::popup(menu.style())
                .inner_margin(egui::Margin::same(5))
                .show(menu, |options| {
                    options.set_min_width((menu_width - 10.0).max(0.0));
                    options.set_max_width((menu_width - 10.0).max(0.0));
                    options.spacing_mut().item_spacing = egui::vec2(0.0, 3.0);
                    for (surface, icon, label, subtitle, description) in items {
                        let row_width = options.available_width().max(0.0);
                        let (row_rect, response) = options
                            .allocate_exact_size(egui::vec2(row_width, 42.0), egui::Sense::click());
                        let response = response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(format!("{label} — {subtitle}\n{description}"));
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                options.is_enabled(),
                                active_surface == surface,
                                label,
                            )
                        });
                        menu_has_focus |= response.has_focus();
                        let selected = active_surface == surface;
                        let fill = if selected {
                            selected_fill
                        } else if response.hovered() || response.has_focus() {
                            options.visuals().widgets.hovered.bg_fill
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        if fill != egui::Color32::TRANSPARENT {
                            options.painter().rect_filled(
                                row_rect,
                                egui::CornerRadius::same(5),
                                fill,
                            );
                        }
                        if selected {
                            options.painter().rect_stroke(
                                row_rect,
                                egui::CornerRadius::same(5),
                                selected_stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        let color = if selected {
                            selected_text_color
                        } else {
                            text_color
                        };
                        let item_icon_rect = egui::Rect::from_center_size(
                            if compact_trigger {
                                row_rect.center()
                            } else {
                                egui::pos2(row_rect.left() + 16.0, row_rect.center().y)
                            },
                            egui::vec2(18.0, 18.0),
                        );
                        crate::shell_icons::paint(options.painter(), item_icon_rect, icon, color);
                        let text_left = item_icon_rect.right() + 7.0;
                        let title_color = color;
                        let subtitle_color = if selected {
                            color.gamma_multiply(0.78)
                        } else {
                            weak_text_color
                        };
                        if !compact_trigger {
                            options.painter().text(
                                egui::pos2(text_left, row_rect.top() + 13.0),
                                egui::Align2::LEFT_CENTER,
                                label,
                                egui::FontId::proportional(11.5),
                                title_color,
                            );
                            options.painter().text(
                                egui::pos2(text_left, row_rect.top() + 29.0),
                                egui::Align2::LEFT_CENTER,
                                subtitle,
                                egui::FontId::proportional(9.5),
                                subtitle_color,
                            );
                        }
                        if response.clicked() {
                            requested = Some(surface);
                        }
                    }
                });
        });
    keyboard_open = !escape_pressed
        && requested.is_none()
        && ((keyboard_open && trigger_response.has_focus()) || menu_has_focus);
    ctx.data_mut(|data| {
        data.insert_temp(popup_rect_id, popup.response.rect);
        data.insert_temp(keyboard_open_id, keyboard_open);
        data.insert_temp(dismissed_id, dismissed);
    });
    requested
}

pub(crate) const BROWSER_WORKSPACE_COLLAPSED_RAIL_WIDTH: f32 = 40.0;
#[cfg(windows)]
const BROWSER_FLOW_CONTEXT_INLINE_WIDTH: f32 = 1200.0;
const BROWSER_HEADER_ACTIONS_WITH_FLOW_WIDTH: f32 = 490.0;
const BROWSER_RETURN_BUTTON_WIDTH: f32 = 32.0;
const BROWSER_RETURN_BUTTON_HEIGHT: f32 = 30.0;
const BROWSER_RETURN_BUTTON_RIGHT_PADDING: f32 = 12.0;
#[cfg(windows)]
const BROWSER_FLOW_TOOLBAR_ACTIONS_WIDTH: f32 = 164.0;
#[cfg(windows)]
const BROWSER_FLOW_TOOLBAR_ACTIONS_GAP: f32 = 8.0;
#[cfg(windows)]
const BROWSER_FLOW_TOOLBAR_STACK_BREAKPOINT: f32 = 422.0;
#[cfg(windows)]
const BROWSER_FLOW_TOOLBAR_SINGLE_ROW_HEIGHT: f32 = 66.0;
#[cfg(windows)]
const BROWSER_FLOW_TOOLBAR_STACKED_HEIGHT: f32 = 96.0;

fn bookmark_operation_error(error: String) -> String {
    match error.as_str() {
        "manager_not_open" => "Le gestionnaire Chromium n’est plus ouvert; réessaie.".into(),
        "bookmark_api_unavailable" => {
            "L’API Chromium des favoris est indisponible dans ce gestionnaire.".into()
        }
        "other_root_missing" => "La racine « Autres favoris » est introuvable.".into(),
        "invalid_request" => "La demande d’ajout de favori est invalide.".into(),
        "api_error" => "Chromium n’a pas confirmé cette opération; réessaie.".into(),
        _ => error,
    }
}

#[cfg(windows)]
const BROWSER_HOME_URL: &str = flow_browser::BROWSER_HOME_URL;
#[cfg(not(windows))]
const BROWSER_HOME_URL: &str = "https://www.google.com/";
const TOOL_ID: &str = "sites";
const KEYRING_SERVICE: &str = "TrackContentDesktop";

#[cfg(test)]
fn flow_media_controls_inline(flow_mode: bool, available_width: f32) -> bool {
    flow_mode && available_width >= 520.0
}

fn navigation_controls_enabled(navigation_locked: bool) -> bool {
    !navigation_locked
}

fn configure_navigator_visuals(ui: &mut egui::Ui) {
    let visuals = ui.visuals_mut();
    visuals.dark_mode = false;
    visuals.window_fill = NAVIGATOR_STONE;
    visuals.panel_fill = NAVIGATOR_RAIL;
    visuals.faint_bg_color = egui::Color32::from_rgb(235, 230, 223);
    visuals.extreme_bg_color = egui::Color32::WHITE;
    visuals.override_text_color = Some(NAVIGATOR_TEXT);
    visuals.hyperlink_color = NAVIGATOR_CORAL;
    visuals.selection.bg_fill = NAVIGATOR_PLUM;
    visuals.selection.stroke = egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE);
    visuals.widgets.noninteractive.bg_fill = NAVIGATOR_RAIL;
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(218, 211, 203));
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, NAVIGATOR_MUTED);
    visuals.widgets.inactive.bg_fill = egui::Color32::WHITE;
    visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(218, 211, 203));
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, NAVIGATOR_TEXT);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(236, 232, 226);
    visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(204, 194, 205));
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, NAVIGATOR_TEXT);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(229, 224, 217);
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, NAVIGATOR_TEXT);
}

#[cfg(windows)]
fn configure_navigator_toolbar_visuals(ui: &mut egui::Ui) {
    let visuals = ui.visuals_mut();
    visuals.override_text_color = Some(egui::Color32::from_rgb(244, 237, 247));
    visuals.hyperlink_color = egui::Color32::from_rgb(249, 243, 250);
    visuals.widgets.noninteractive.bg_fill = NAVIGATOR_PLUM;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE);
    visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(244, 237, 247));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(55, 42, 60);
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, NAVIGATOR_PLUM_EDGE);
    visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(231, 222, 235));
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(75, 59, 81);
    visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(131, 111, 139));
    visuals.widgets.hovered.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 250, 255));
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(83, 66, 90);
    visuals.widgets.active.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(150, 126, 158));
    visuals.widgets.active.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 250, 255));
    visuals.disabled_alpha = 1.0;
}

#[cfg(any(not(windows), test))]
fn browser_tabs_layout(rect: egui::Rect) -> (bool, egui::Rect, egui::Rect) {
    browser_tabs_layout_for_width(rect, BROWSER_TABS_WIDE_LIST_WIDTH)
}

fn browser_tabs_layout_for_width(
    rect: egui::Rect,
    preferred_width: f32,
) -> (bool, egui::Rect, egui::Rect) {
    let wide = rect.width() >= BROWSER_TABS_WIDE_WIDTH;
    let strip_width = if wide {
        let max_width = (rect.width() - BROWSER_TABS_MIN_VIEWPORT_WIDTH)
            .max(BROWSER_TABS_COMPACT_RAIL_WIDTH)
            .min(BROWSER_TABS_MAX_LIST_WIDTH);
        preferred_width.clamp(BROWSER_TABS_COMPACT_RAIL_WIDTH, max_width)
    } else {
        BROWSER_TABS_COMPACT_RAIL_WIDTH
    }
    .min(rect.width());
    let tabs = egui::Rect::from_min_max(
        rect.min,
        egui::pos2((rect.left() + strip_width).min(rect.right()), rect.bottom()),
    );
    let viewport = egui::Rect::from_min_max(egui::pos2(tabs.right(), rect.top()), rect.max);
    (wide, tabs, viewport)
}

fn browser_workspace_layout_for_width(
    rect: egui::Rect,
    preferred_width: f32,
    workspace_rail_collapsed: bool,
) -> (bool, egui::Rect, egui::Rect) {
    if !workspace_rail_collapsed {
        return browser_tabs_layout_for_width(rect, preferred_width);
    }

    let rail_width = rect.width().min(BROWSER_WORKSPACE_COLLAPSED_RAIL_WIDTH);
    let rail_rect = egui::Rect::from_min_max(
        rect.min,
        egui::pos2(rect.left() + rail_width, rect.bottom()),
    );
    let viewport_rect = egui::Rect::from_min_max(rail_rect.right_top(), rect.max);
    (true, rail_rect, viewport_rect)
}

#[cfg(windows)]
fn browser_empty_state_ui(ui: &egui::Ui, rect: egui::Rect) {
    let visuals = ui.visuals();
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let badge_center = egui::pos2(center.x, center.y - 62.0);
    let badge = egui::Rect::from_center_size(badge_center, egui::vec2(68.0, 68.0));
    painter.circle_stroke(
        badge_center,
        38.0,
        egui::Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color),
    );
    painter.rect_filled(badge, egui::CornerRadius::same(20), visuals.panel_fill);
    painter.rect_stroke(
        badge,
        egui::CornerRadius::same(20),
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    crate::shell_icons::paint(
        &painter,
        badge.shrink(23.0),
        crate::shell_icons::Icon::Sites,
        crate::ui_theme::accent(ui),
    );
    painter.text(
        egui::pos2(center.x, center.y - 12.0),
        egui::Align2::CENTER_CENTER,
        "NAVIGATEUR",
        egui::FontId::proportional(10.0),
        crate::ui_theme::warning(ui),
    );
    painter.text(
        egui::pos2(center.x, center.y + 12.0),
        egui::Align2::CENTER_CENTER,
        "Ouverture de la page d’accueil…",
        egui::FontId::proportional(17.0),
        visuals.text_color(),
    );
    painter.text(
        egui::pos2(center.x, center.y + 40.0),
        egui::Align2::CENTER_CENTER,
        "Le navigateur intégré se prépare.",
        egui::FontId::proportional(12.0),
        visuals.weak_text_color(),
    );
    painter.text(
        egui::pos2(center.x, center.y + 59.0),
        egui::Align2::CENTER_CENTER,
        "La page d’accueil apparaîtra ici.",
        egui::FontId::proportional(12.0),
        visuals.weak_text_color(),
    );
}

fn reserve_browser_resize_grip(
    mut viewport: egui::Rect,
    dock: crate::layout::DockPosition,
    inset: f32,
) -> egui::Rect {
    match dock {
        crate::layout::DockPosition::Right => {
            viewport.min.x = (viewport.min.x + inset).min(viewport.max.x);
        }
        crate::layout::DockPosition::Bottom => {
            viewport.min.y = (viewport.min.y + inset).min(viewport.max.y);
        }
    }
    viewport
}

fn combine_secondary_error(primary: &str, context: &str, secondary: &str) -> String {
    format!("{primary} {context} : {secondary}")
}

fn cleanup_after_failure(primary: String, context: &str, cleanup: std::io::Result<()>) -> String {
    match cleanup {
        Ok(()) => primary,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => primary,
        Err(error) => combine_secondary_error(&primary, context, &error.to_string()),
    }
}

fn reset_jobs_for_project_change<T>(
    jobs: &mut Vec<T>,
    cached_project_id: &mut String,
    requested_project_id: &str,
) -> bool {
    if cached_project_id == requested_project_id {
        return false;
    }
    jobs.clear();
    *cached_project_id = requested_project_id.to_owned();
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SiteJobFailureCode {
    QuotaExhausted,
    CredentialInvalid,
    ProviderError,
    UnavailableAdapterNotVerified,
    DownloadInterrupted,
    DownloadFailed,
    GenerationFailed,
}

impl SiteJobFailureCode {
    const fn as_str(self) -> &'static str {
        match self {
            Self::QuotaExhausted => "quota_exhausted",
            Self::CredentialInvalid => "credential_invalid",
            Self::ProviderError => "provider_error",
            Self::UnavailableAdapterNotVerified => "unavailable_adapter_not_verified",
            Self::DownloadInterrupted => "download_interrupted",
            Self::DownloadFailed => "download_failed",
            Self::GenerationFailed => "generation_failed",
        }
    }

    fn from_error_message(error: &str) -> Self {
        let Some((prefix, _)) = error.split_once(':') else {
            return Self::GenerationFailed;
        };

        match prefix {
            "quota_exhausted" => Self::QuotaExhausted,
            "credential_invalid" => Self::CredentialInvalid,
            "provider_error" => Self::ProviderError,
            "unavailable_adapter_not_verified" => Self::UnavailableAdapterNotVerified,
            "download_interrupted" => Self::DownloadInterrupted,
            "download_failed" => Self::DownloadFailed,
            _ => Self::GenerationFailed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    pub capabilities: &'static [&'static str],
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "meta-ai",
        title: "Meta AI",
        url: "https://www.meta.ai/",
        capabilities: &["images.generate"],
    },
    Provider {
        id: "google-flow",
        title: "Google Flow",
        url: "https://flow.google.com/",
        capabilities: &["videos.generate"],
    },
    Provider {
        id: "google-vids",
        title: "Google Vids",
        url: "https://docs.google.com/videos/",
        capabilities: &["videos.prepare-export"],
    },
    Provider {
        id: "pexels",
        title: "Pexels",
        url: "https://www.pexels.com/videos/",
        capabilities: &["media.search", "media.download"],
    },
    Provider {
        id: "pixabay",
        title: "Pixabay",
        url: "https://pixabay.com/fr/",
        capabilities: &["media.search", "media.download"],
    },
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SiteRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub project_id: String,
    pub provider: String,
    pub action: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct SiteJob {
    pub job_id: String,
    pub request_id: String,
    pub project_id: String,
    pub provider: String,
    pub action: String,
    pub status: String,
    pub status_message: String,
    pub failure_code: Option<String>,
    pub outputs: Option<Value>,
    pub submission_uncertain: bool,
    pub created_at_ms: i64,
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
}

struct SitesPollData {
    open_request: Result<Option<String>, String>,
    claimed_job: Option<Result<Option<SiteJob>, String>>,
    jobs: Option<Result<Vec<SiteJob>, String>>,
}

struct SitesJobRunResult {
    failure: Option<String>,
    failure_persist_result: Option<Result<SupervisorFailurePersist, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SupervisorFailurePersist {
    Recorded,
    AlreadyRecorded,
    AlreadyTransitioned(String),
    Missing,
}

struct SitesPollResult {
    project_id: String,
    generation: u64,
    data: Result<SitesPollData, String>,
}

fn sites_poll_matches_project(result: &SitesPollResult, project_id: &str, generation: u64) -> bool {
    result.project_id == project_id && result.generation == generation
}

fn clear_recovered_flow_poll_error(last_error: &mut Option<String>, recovered: Option<String>) {
    if let Some(recovered) = recovered
        && last_error.as_deref() == Some(recovered.as_str())
    {
        *last_error = None;
    }
}

fn sites_job_claim_allowed(
    runner_active: bool,
    failure_pending: bool,
    failure_worker_active: bool,
) -> bool {
    !runner_active && !failure_pending && !failure_worker_active
}

fn poll_sites_database(
    project_id: String,
    generation: u64,
    should_claim_job: bool,
    should_refresh_jobs: bool,
) -> SitesPollResult {
    let data = Database::open().map(|mut database| SitesPollData {
        open_request: take_open_request(&mut database),
        claimed_job: should_claim_job.then(|| claim_next_job(&mut database)),
        jobs: should_refresh_jobs.then(|| list_project_jobs(&database, &project_id, 30)),
    });
    SitesPollResult {
        project_id,
        generation,
        data,
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchParams {
    media_type: String,
    query: String,
    #[serde(default)]
    per_page: Option<u8>,
    #[serde(default)]
    page: Option<u16>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadParams {
    source_request_id: String,
    media_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PromptParams {
    prompt: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BriefParams {
    brief: String,
}

#[derive(Clone, Debug)]
enum ValidatedAction {
    Search(SearchParams),
    Download(DownloadParams),
    Unsupported,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default()
}

pub fn chrome_browser_status() -> Value {
    #[cfg(windows)]
    {
        flow_browser::cdp_status()
    }
    #[cfg(not(windows))]
    {
        json!({"id":"chrome_sites","connection_status":"unsupported_platform","endpoint":Value::Null})
    }
}

pub fn catalog() -> Value {
    json!({
        "schema_version": 1,
        "module": {"id": "sites", "title": "Sites et médias", "historical_module_count": 18},
        "browser": {"embedded": true, "engine": "CEF Chrome style", "window_mode":"cef_set_as_child", "embedding_live_verified":false, "embedding_diagnostic":"browser cdp: chrome_sites.embedding.verified", "profile": "Track Content Desktop separate persistent CEF profile", "browser_extension_required": false, "browser_extensions":"chrome_runtime_support_unverified", "user_navigation": {"schemes": ["http", "https"], "host_restriction": "none", "page_automation": "cdp_in_media_mode"}, "media": {"selection":"click_multiple_displayed_media", "project_import":true,"site_download_capture":true,"zip_media_import":true,"live_verified":false}, "cdp_access": crate::browser_cdp::catalog(), "google_flow": {"manual_sign_in_mode":"no_cdp", "media_mode":"cdp", "google_sign_in_verified": false}, "bookmarks":{"owner":"cef","manager_url":"chrome://bookmarks/","synchronization":"read_persisted_profile_in_background","folder":"other/site content","native_add":"chrome.bookmarks_api","legacy_folder_migration":"Track Content -> other/site content","migration":"sites_favorites_v1_once"}},
        "providers": PROVIDERS.iter().map(|provider| {
            let actions = provider.capabilities.iter().map(|action| {
                let ready = matches!((provider.id, *action),
                    ("pexels", "media.search" | "media.download") |
                    ("pixabay", "media.search" | "media.download"));
                json!({"id": action, "ready": ready, "status": if ready {"available_with_api_key"} else {"unavailable_adapter_not_verified"}})
            }).collect::<Vec<_>>();
            json!({"id": provider.id, "title": provider.title, "url": provider.url,
                   "authentication": match provider.id { "pexels" | "pixabay" => "windows_credential_manager_api_key", "google-flow" | "google-vids" => "user_google_sign_in_cef_manual_mode_live_unverified", _ => "user_sign_in_cef_component" },
                   "actions": actions})
        }).collect::<Vec<_>>(),
        "commands": ["browser cdp", "sites catalog", "sites runtime", "sites open <provider>", "sites preflight <request.json>", "sites submit <request.json>", "sites task <request_id>", "sites pause <request_id>", "sites resume <request_id>", "sites cancel <request_id>"],
        "request": {"schema_version": 1, "required": ["schema_version", "request_id", "project_id", "provider", "action", "params"]},
        "constraints": ["Sites JSON requests retain their verified media adapters. Native Sites uses the installed browser; media mode is controlled through CDP without an extension.", "Manual Google sign-in uses the same dedicated profile without CDP. Live sign-in, window placement and imports still require qualification.", "Direct selection imports displayed HTTP(S) sources and readable same-origin blob:/data: streams in bounded chunks; use the site's own download for non-readable temporary sources or segmented videos.", "Generation adapters remain unavailable until their signed-in workflows are verified.", "No quota purchase or paid tier is initiated."]
    })
}

#[cfg(windows)]
fn check_webview_runtime() -> Result<String, String> {
    wry::webview_version().map_err(|error| {
        format!("Runtime Microsoft Edge WebView2 absent ou indisponible : {error}. Installe le runtime séparément; Track Content ne le télécharge pas automatiquement.")
    })
}

#[cfg(not(windows))]
fn check_webview_runtime() -> Result<String, String> {
    Err(
        "La vue intégrée WebView2 n’est disponible que dans la cible Windows du logiciel."
            .to_owned(),
    )
}

pub fn runtime_status() -> Value {
    let mut status = match check_webview_runtime() {
        Ok(version) => {
            json!({"schema_version":1,"available":true,"version":version,"automatic_download":false})
        }
        Err(message) => {
            json!({"schema_version":1,"available":false,"message":message,"automatic_download":false})
        }
    };
    #[cfg(windows)]
    {
        status["sites_browser"] = flow_browser::runtime_status();
    }
    status
}

pub fn provider(provider_id: &str) -> Result<&'static Provider, String> {
    PROVIDERS
        .iter()
        .find(|provider| provider.id == provider_id)
        .ok_or_else(|| format!("Fournisseur Sites inconnu : {provider_id}."))
}

fn blocked_navigation_message(url: &str) -> String {
    format!("Navigation bloquée vers {url} : seules les adresses web HTTP et HTTPS sont acceptées.")
}

fn parse_request(path: &str) -> Result<SiteRequest, String> {
    let path = Path::new(path);
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire la demande Sites {} : {error}",
            path.display()
        )
    })?;
    if !metadata.is_file() || metadata.len() > MAX_REQUEST_BYTES {
        return Err(
            "La demande Sites doit être un fichier JSON standard de 1 Mio maximum.".to_owned(),
        );
    }
    let bytes =
        fs::read(path).map_err(|error| format!("Impossible de lire la demande Sites : {error}"))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Demande Sites JSON invalide : {error}"))
}

fn validate_id(value: &str, label: &str, max_chars: usize) -> Result<(), String> {
    let valid = !value.is_empty()
        && value.len() <= max_chars
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte));
    if !valid {
        return Err(format!(
            "{label} doit contenir de 1 à {max_chars} caractères ASCII alphanumériques, point, tiret ou deux-points."
        ));
    }
    Ok(())
}

fn validate_action(request: &SiteRequest) -> Result<ValidatedAction, String> {
    if request.schema_version != 1 {
        return Err(format!(
            "schema_version Sites non pris en charge : {}.",
            request.schema_version
        ));
    }
    validate_id(&request.request_id, "request_id", 128)?;
    validate_id(&request.project_id, "project_id", 160)?;
    let provider = provider(&request.provider)?;
    if !provider.capabilities.contains(&request.action.as_str()) {
        return Err(format!(
            "L’action {} n’appartient pas au catalogue du fournisseur {}.",
            request.action, provider.id
        ));
    }
    match (request.provider.as_str(), request.action.as_str()) {
        ("pexels" | "pixabay", "media.search") => {
            let params: SearchParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres de recherche Sites invalides : {error}"))?;
            if !matches!(params.media_type.as_str(), "photos" | "videos") {
                return Err("media_type doit valoir photos ou videos.".to_owned());
            }
            if params.query.trim().is_empty()
                || params.query.len() > MEDIA_SEARCH_QUERY_MAX_BYTES
                || params.query.chars().any(char::is_control)
            {
                return Err(
                    "query doit contenir de 1 à 200 octets UTF-8 sans caractères de contrôle."
                        .to_owned(),
                );
            }
            if params
                .per_page
                .is_some_and(|count| !(1..=20).contains(&count))
            {
                return Err("per_page doit être compris entre 1 et 20.".to_owned());
            }
            if params.page.is_some_and(|page| !(1..=1000).contains(&page)) {
                return Err("page doit être comprise entre 1 et 1000.".to_owned());
            }
            Ok(ValidatedAction::Search(params))
        }
        ("pexels" | "pixabay", "media.download") => {
            let params: DownloadParams =
                serde_json::from_value(request.params.clone()).map_err(|error| {
                    format!("Paramètres de téléchargement Sites invalides : {error}")
                })?;
            validate_id(&params.source_request_id, "source_request_id", 128)?;
            validate_id(&params.media_id, "media_id", 80)?;
            Ok(ValidatedAction::Download(params))
        }
        ("meta-ai", "images.generate") => {
            let params: PromptParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Meta AI invalides : {error}"))?;
            if params.prompt.trim().is_empty() || params.prompt.len() > 8_000 {
                return Err("prompt doit contenir de 1 à 8 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        ("google-flow", "videos.generate") => {
            let params: PromptParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Flow invalides : {error}"))?;
            if params.prompt.trim().is_empty() || params.prompt.len() > 8_000 {
                return Err("prompt doit contenir de 1 à 8 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        ("google-vids", "videos.prepare-export") => {
            let params: BriefParams = serde_json::from_value(request.params.clone())
                .map_err(|error| format!("Paramètres Google Vids invalides : {error}"))?;
            if params.brief.trim().is_empty() || params.brief.len() > 12_000 {
                return Err("brief doit contenir de 1 à 12 000 caractères.".to_owned());
            }
            Ok(ValidatedAction::Unsupported)
        }
        _ => Err("La combinaison fournisseur/action n’est pas prise en charge.".to_owned()),
    }
}

#[cfg(windows)]
fn credential_entry(provider_id: &str) -> Result<keyring::Entry, String> {
    let account = match provider_id {
        "pexels" => "pexels-api-key",
        "pixabay" => "pixabay-api-key",
        _ => return Err("Ce fournisseur n’utilise pas de clé API.".to_owned()),
    };
    keyring::Entry::new(KEYRING_SERVICE, account).map_err(|error| {
        format!("Gestionnaire d’informations d’identification Windows indisponible : {error}")
    })
}

#[cfg(windows)]
fn load_api_key(provider_id: &str) -> Result<Option<String>, String> {
    match credential_entry(provider_id)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!(
            "Lecture de la clé API {provider_id} depuis le Gestionnaire d’informations d’identification Windows impossible : {error}"
        )),
    }
}

#[cfg(not(windows))]
fn load_api_key(_provider_id: &str) -> Result<Option<String>, String> {
    Err("Les clés API Sites sont stockées dans le Gestionnaire d’informations d’identification Windows; cette cible n’est pas Windows.".to_owned())
}

pub fn api_key_saved(provider_id: &str) -> Result<bool, String> {
    Ok(load_api_key(provider_id)?.is_some())
}

pub fn save_api_key(provider_id: &str, key: &str) -> Result<(), String> {
    if !matches!(provider_id, "pexels" | "pixabay") {
        return Err("Les clés API ne sont prises en charge que pour Pexels et Pixabay.".to_owned());
    }
    let key = key.trim();
    if key.len() < 8 || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("La clé API semble vide ou invalide.".to_owned());
    }
    #[cfg(windows)]
    {
        credential_entry(provider_id)?.set_password(key)
            .map_err(|error| format!("Enregistrement dans le Gestionnaire d’informations d’identification Windows impossible : {error}"))
    }
    #[cfg(not(windows))]
    {
        let _ = key;
        Err("L’enregistrement des clés Sites requiert le Gestionnaire d’informations d’identification Windows.".to_owned())
    }
}

pub fn delete_api_key(provider_id: &str) -> Result<(), String> {
    if !matches!(provider_id, "pexels" | "pixabay") {
        return Err("Les clés API ne sont prises en charge que pour Pexels et Pixabay.".to_owned());
    }
    #[cfg(windows)]
    {
        match credential_entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!(
                "Suppression de la clé API depuis le Gestionnaire d’informations d’identification Windows impossible : {error}"
            )),
        }
    }
    #[cfg(not(windows))]
    Err("La gestion des clés Sites requiert Windows.".to_owned())
}

fn site_project_exists(database: &Database, project_id: &str) -> Result<bool, String> {
    if database
        .list_projects()?
        .iter()
        .any(|project| project.project_id == project_id)
    {
        return Ok(true);
    }
    Ok(database
        .list_project_registry(false)?
        .iter()
        .any(|project| project.project_id == project_id))
}

fn preflight(request: &SiteRequest, database: &Database) -> Result<Value, String> {
    let action = validate_action(request)?;
    let project_exists = site_project_exists(database, &request.project_id)?;
    let provider_info = provider(&request.provider)?;
    let mut blockers = Vec::<String>::new();
    if !project_exists {
        blockers.push(format!(
            "project_id {} n’existe pas dans la bibliothèque Desktop.",
            request.project_id
        ));
    }
    if let ValidatedAction::Download(params) = &action {
        match read_search_result(
            database,
            &request.project_id,
            &request.provider,
            &params.source_request_id,
            &params.media_id,
        ) {
            Ok(item) => match media_category_for_mime(
                item.get("mime_type").and_then(Value::as_str).unwrap_or(""),
            ) {
                Ok(category) => {
                    if let Err(error) = check_download_destination(&request.project_id, category) {
                        blockers.push(error);
                    }
                }
                Err(error) => blockers.push(error),
            },
            Err(error) => blockers.push(error),
        }
    }
    match (&action, request.provider.as_str()) {
        (ValidatedAction::Search(_) | ValidatedAction::Download(_), "pexels" | "pixabay") => {
            match load_api_key(&request.provider) {
                Ok(Some(_)) => {}
                Ok(None) => blockers.push(format!("Clé API {0} absente; elle doit être enregistrée dans les réglages Sites.", provider_info.title)),
                Err(error) => blockers.push(error),
            }
        }
        (ValidatedAction::Unsupported, _) => blockers.push(format!("Parcours {} désactivé : l’adaptateur de page n’a pas encore été vérifié avec la session intégrée.", request.action)),
        _ => {}
    }
    let ready = blockers.is_empty();
    Ok(
        json!({"schema_version":1,"request_id":request.request_id,"project_id":request.project_id,"provider":request.provider,"action":request.action,"ready":ready,"status":if ready {"ready"} else {"blocked"},"blockers":blockers,"checks":{"project_exists":project_exists,"site_session":"not_assumed_from_chrome","generation_entitlement":"not_tested_without_user_account"}}),
    )
}

pub fn preflight_file(path: &str) -> Result<Value, String> {
    let request = parse_request(path)?;
    preflight(&request, &Database::open()?)
}

pub fn submit_file(path: &str) -> Result<Value, String> {
    submit_request(parse_request(path)?)
}

pub fn submit_request(request: SiteRequest) -> Result<Value, String> {
    let action = validate_action(&request)?;
    if matches!(action, ValidatedAction::Unsupported) {
        return Err(
            "Une action de génération sans adaptateur vérifié ne peut pas être mise en file."
                .to_owned(),
        );
    }
    let mut database = Database::open()?;
    if let Some(existing) = existing_request_response(&database, &request)? {
        return Ok(existing);
    }
    let checked = preflight(&request, &database)?;
    if !checked["ready"].as_bool().unwrap_or(false) {
        return Err(format!(
            "Précontrôle Sites bloqué : {}",
            checked["blockers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    enqueue_validated(&mut database, request)
}

fn existing_request_response(
    database: &Database,
    request: &SiteRequest,
) -> Result<Option<Value>, String> {
    let Some(job) = get_job(database, &request.request_id)? else {
        return Ok(None);
    };
    let stored_request: String = database
        .connection
        .query_row(
            "SELECT request_json FROM site_jobs WHERE request_id=?1",
            [&request.request_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("Demande stockée Sites illisible : {error}"))?;
    let serialized = serde_json::to_string(request)
        .map_err(|error| format!("Demande Sites non sérialisable : {error}"))?;
    if stored_request != serialized {
        return Err("Ce request_id existe déjà avec un contenu différent.".to_owned());
    }
    Ok(Some(json!({"schema_version":1,"existing":true,"job":job})))
}

fn enqueue_validated(database: &mut Database, request: SiteRequest) -> Result<Value, String> {
    let action = validate_action(&request)?;
    if matches!(action, ValidatedAction::Unsupported) {
        return Err(
            "Une action de génération sans adaptateur vérifié ne peut pas être mise en file."
                .to_owned(),
        );
    }
    let request_json = serde_json::to_string(&request)
        .map_err(|error| format!("Demande Sites non sérialisable : {error}"))?;
    let now = now_ms();
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Impossible de réserver l’idempotence de la demande Sites : {error}")
        })?;
    let existing: Option<(String, String)> = tx
        .query_row(
            "SELECT job_id,request_json FROM site_jobs WHERE request_id=?1",
            [&request.request_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("Impossible de rechercher request_id : {error}"))?;
    if let Some((job_id, existing_json)) = existing {
        if existing_json != request_json {
            return Err("Ce request_id existe déjà avec un contenu différent.".to_owned());
        }
        let row = tx.query_row("SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [&job_id], row_to_site_job)
            .map_err(|error| format!("Tâche Sites existante illisible : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Lecture idempotente Sites non validée : {error}"))?;
        return Ok(json!({"schema_version":1,"existing":true,"job":row}));
    }
    if let Some(cached_job) = cached_search_job(&tx, &request, now)? {
        let cached_from_request_id = cached_job.request_id.clone();
        tx.commit()
            .map_err(|error| format!("Cache de recherche Sites non validé : {error}"))?;
        return Ok(json!({
            "schema_version": 1,
            "existing": true,
            "cache_hit": true,
            "requested_request_id": request.request_id,
            "cached_from_request_id": cached_from_request_id,
            "job": cached_job
        }));
    }
    let job_id = uuid::Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO site_jobs(job_id,request_id,project_id,provider,action,request_json,status,status_message,created_at_ms,updated_at_ms)
         VALUES(?1,?2,?3,?4,?5,?6,'queued','En attente du logiciel de bureau.',?7,?7)",
        params![job_id,request.request_id,request.project_id,request.provider,request.action,request_json,now],
    ).map_err(|error| format!("Impossible de mettre la tâche Sites en file : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Mise en file de la tâche Sites non validée : {error}"))?;
    let job = get_job(database, &request.request_id)?
        .ok_or_else(|| "La tâche Sites nouvellement créée n’a pas pu être relue.".to_owned())?;
    Ok(json!({"schema_version":1,"existing":false,"job":job}))
}

const MEDIA_SEARCH_CACHE_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const MEDIA_SEARCH_NORMALIZER_VERSION: u64 = 2;

#[derive(Debug, PartialEq, Eq)]
struct SearchCacheKey {
    media_type: String,
    query: String,
    per_page: u8,
    page: u16,
}

fn search_cache_key(request: &SiteRequest) -> Option<SearchCacheKey> {
    if request.action != "media.search"
        || !matches!(request.provider.as_str(), "pexels" | "pixabay")
    {
        return None;
    }
    let params: SearchParams = serde_json::from_value(request.params.clone()).ok()?;
    Some(SearchCacheKey {
        media_type: params.media_type,
        query: params.query,
        per_page: params.per_page.unwrap_or(20).min(20),
        page: params.page.unwrap_or(1),
    })
}

fn cached_search_job(
    transaction: &rusqlite::Transaction<'_>,
    request: &SiteRequest,
    now: i64,
) -> Result<Option<SiteJob>, String> {
    let Some(wanted_key) = search_cache_key(request) else {
        return Ok(None);
    };
    let completed_after = now.saturating_sub(MEDIA_SEARCH_CACHE_TTL_MS);
    let mut statement = transaction
        .prepare(
            "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms,request_json
             FROM site_jobs
             WHERE project_id=?1 AND provider=?2 AND action='media.search' AND status='completed'
               AND outputs_json IS NOT NULL AND completed_at_ms>=?3 AND completed_at_ms<=?4
             ORDER BY completed_at_ms DESC LIMIT 250",
        )
        .map_err(|error| format!("Impossible de préparer le cache de recherches Sites : {error}"))?;
    let candidates = statement
        .query_map(
            params![request.project_id, request.provider, completed_after, now],
            |row| Ok((row_to_site_job(row)?, row.get::<_, String>(13)?)),
        )
        .map_err(|error| format!("Impossible de lire le cache de recherches Sites : {error}"))?;
    for candidate in candidates {
        let (job, stored_request) = candidate
            .map_err(|error| format!("Entrée du cache de recherches Sites illisible : {error}"))?;
        let Ok(stored_request) = serde_json::from_str::<SiteRequest>(&stored_request) else {
            continue;
        };
        if search_cache_key(&stored_request).as_ref() == Some(&wanted_key) {
            let has_items = job
                .outputs
                .as_ref()
                .and_then(|outputs| outputs.get("items"))
                .and_then(Value::as_array)
                .is_some_and(|items| !items.is_empty());
            let version = job
                .outputs
                .as_ref()
                .and_then(|outputs| outputs.get("normalizer_version"))
                .and_then(Value::as_u64)
                .unwrap_or(0);
            if has_items && version < MEDIA_SEARCH_NORMALIZER_VERSION {
                continue;
            }
            return Ok(Some(job));
        }
    }
    Ok(None)
}

fn row_to_site_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<SiteJob> {
    let outputs_json: Option<String> = row.get(8)?;
    let outputs = outputs_json
        .map(|raw| {
            serde_json::from_str::<Value>(&raw).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(
                    8,
                    rusqlite::types::Type::Text,
                    Box::new(error),
                )
            })
        })
        .transpose()?;
    Ok(SiteJob {
        job_id: row.get(0)?,
        request_id: row.get(1)?,
        project_id: row.get(2)?,
        provider: row.get(3)?,
        action: row.get(4)?,
        status: row.get(5)?,
        status_message: row.get(6)?,
        failure_code: row.get(7)?,
        outputs,
        submission_uncertain: row.get::<_, i64>(9)? != 0,
        created_at_ms: row.get(10)?,
        started_at_ms: row.get(11)?,
        completed_at_ms: row.get(12)?,
    })
}

pub fn get_job(database: &Database, request_id: &str) -> Result<Option<SiteJob>, String> {
    let job = database.connection.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE request_id=?1",
        [request_id], row_to_site_job,
    ).optional().map_err(|error| format!("Impossible de lire la tâche Sites {request_id} : {error}"))?;
    Ok(job)
}

pub fn list_project_jobs(
    database: &Database,
    project_id: &str,
    limit: u32,
) -> Result<Vec<SiteJob>, String> {
    let limit = limit.clamp(1, 100);
    let mut statement = database.connection.prepare(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE project_id=?1 ORDER BY created_at_ms DESC,job_id DESC LIMIT ?2",
    ).map_err(|error| format!("Impossible de préparer l’historique Sites : {error}"))?;
    let rows = statement
        .query_map(rusqlite::params![project_id, i64::from(limit)], row_to_site_job)
        .map_err(|error| format!("Impossible de lire l’historique Sites : {error}"))?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Une tâche Sites est illisible : {error}"))
}

fn fail_supervisor_job(job_id: &str, error: &str) -> Result<SupervisorFailurePersist, String> {
    let database = Database::open()?;
    let updated = database.connection.execute(
        "UPDATE site_jobs SET status='failed',status_message=?2,failure_code='scheduler_unavailable',completed_at_ms=?3,updated_at_ms=?3 WHERE job_id=?1 AND status IN ('running','pause_requested','cancel_requested')",
        params![job_id,error,now_ms()],
    ).map_err(|error| format!("Impossible d’inscrire l’échec du superviseur Sites : {error}"))?;
    if updated > 0 {
        return Ok(SupervisorFailurePersist::Recorded);
    }
    let current = database
        .connection
        .query_row(
            "SELECT status,status_message,failure_code FROM site_jobs WHERE job_id=?1",
            [job_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier l’échec du superviseur Sites : {error}")
        })?;
    classify_supervisor_failure_row(current, error)
}

fn classify_supervisor_failure_row(
    current: Option<(String, Option<String>, Option<String>)>,
    error: &str,
) -> Result<SupervisorFailurePersist, String> {
    match current {
        Some((status, Some(message), Some(code)))
            if supervisor_failure_is_recorded(&status, &message, &code, error) =>
        {
            Ok(SupervisorFailurePersist::AlreadyRecorded)
        }
        Some((status, _, _))
            if matches!(
                status.as_str(),
                "running" | "pause_requested" | "cancel_requested"
            ) =>
        {
            Err(format!(
                "Aucune ligne Sites n’a été mise à jour alors que la tâche reste « {status} »; statut durable incertain."
            ))
        }
        Some((status, _, _)) => Ok(SupervisorFailurePersist::AlreadyTransitioned(status)),
        None => Ok(SupervisorFailurePersist::Missing),
    }
}

fn supervisor_failure_is_recorded(status: &str, message: &str, code: &str, error: &str) -> bool {
    status == "failed" && code == "scheduler_unavailable" && message == error
}

pub fn show_job(request_id: &str) -> Result<Value, String> {
    validate_id(request_id, "request_id", 128)?;
    let database = Database::open()?;
    let job = get_job(&database, request_id)?
        .ok_or_else(|| format!("request_id Sites inconnu : {request_id}."))?;
    Ok(json!({"schema_version":1,"job":job}))
}

pub fn transition_job(request_id: &str, action: &str) -> Result<Value, String> {
    validate_id(request_id, "request_id", 128)?;
    if !matches!(action, "pause" | "resume" | "cancel") {
        return Err("Transition Sites invalide.".to_owned());
    }
    let mut database = Database::open()?;
    transition_job_in_database(&mut database, request_id, action)
}

fn transition_job_in_database(
    database: &mut Database,
    request_id: &str,
    action: &str,
) -> Result<Value, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de réserver la transition Sites : {error}"))?;
    let (status, uncertain): (String, i64) = tx
        .query_row(
            "SELECT status,submission_uncertain FROM site_jobs WHERE request_id=?1",
            [request_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("Impossible de lire la tâche Sites : {error}"))?
        .ok_or_else(|| format!("request_id Sites inconnu : {request_id}."))?;
    let now = now_ms();
    let (next, message, pause_flag, cancel_flag) = match action {
        "pause" if status == "queued" => ("paused", "Mise en pause avant démarrage.", 0, 0),
        "pause" if status == "running" => (
            "pause_requested",
            "Pause demandée; l’opération réseau courante se termine.",
            1,
            0,
        ),
        "pause" if status == "pause_requested" || status == "paused" => (
            status.as_str(),
            "La tâche est déjà en pause ou en cours de pause.",
            1,
            0,
        ),
        "resume" if status == "paused" || status == "interrupted" => {
            if uncertain != 0 {
                return Err("Reprise bloquée : le système ne peut pas confirmer si l’envoi distant a été accepté; aucun nouvel envoi automatique ne sera fait.".to_owned());
            }
            ("queued", "Reprise mise en file.", 0, 0)
        }
        "cancel" if matches!(status.as_str(), "queued" | "paused" | "interrupted") => {
            ("cancelled", "Tâche annulée.", 0, 1)
        }
        "cancel" if matches!(status.as_str(), "running" | "pause_requested") => (
            "cancel_requested",
            "Annulation demandée; le bloc réseau courant termine.",
            0,
            1,
        ),
        _ => {
            return Err(format!(
                "Transition {action} impossible depuis le statut {status}."
            ));
        }
    };
    tx.execute("UPDATE site_jobs SET status=?2,status_message=?3,pause_requested=?4,cancel_requested=?5,updated_at_ms=?6,completed_at_ms=CASE WHEN ?2 IN ('cancelled') THEN ?6 ELSE completed_at_ms END WHERE request_id=?1", params![request_id,next,message,pause_flag,cancel_flag,now])
        .map_err(|error| format!("Impossible d’enregistrer la transition Sites : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Transition Sites non validée : {error}"))?;
    let job = get_job(database, request_id)?
        .ok_or_else(|| format!("Tâche Sites disparue après transition : {request_id}."))?;
    Ok(json!({"schema_version":1,"job":job}))
}

pub fn open_provider(provider_id: &str) -> Result<Value, String> {
    let provider = provider(provider_id)?;
    if let Some(receipt) = agent_control::open_provider_live(provider)? {
        return Ok(receipt);
    }
    let database = Database::open()?;
    let request_id = format!("open-{}", uuid::Uuid::new_v4().simple());
    database
        .connection
        .execute(
            "INSERT INTO site_ui_requests(request_id,provider,created_at_ms) VALUES(?1,?2,?3)",
            params![request_id, provider.id, now_ms()],
        )
        .map_err(|error| format!("Impossible de déposer la demande d’ouverture Sites : {error}"))?;
    Ok(
        json!({"schema_version":1,"provider":provider.id,"status":"waiting_for_desktop","request_id":request_id}),
    )
}

pub fn take_open_request(database: &mut Database) -> Result<Option<String>, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de lire la file de navigation Sites : {error}"))?;
    let pending: Option<(String, String)> = tx.query_row(
        "SELECT request_id,provider FROM site_ui_requests WHERE consumed_at_ms IS NULL ORDER BY created_at_ms,request_id LIMIT 1",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional().map_err(|error| format!("File de navigation Sites illisible : {error}"))?;
    if let Some((request_id, provider)) = pending {
        tx.execute("UPDATE site_ui_requests SET consumed_at_ms=?2 WHERE request_id=?1 AND consumed_at_ms IS NULL", params![request_id,now_ms()])
            .map_err(|error| format!("Impossible de réclamer la navigation Sites : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Réclamation de la navigation Sites non validée : {error}"))?;
        return Ok(Some(provider));
    }
    tx.commit()
        .map_err(|error| format!("Lecture de la navigation Sites non validée : {error}"))?;
    Ok(None)
}

pub fn claim_next_job(database: &mut Database) -> Result<Option<SiteJob>, String> {
    let tx = database
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de réserver une tâche Sites : {error}"))?;
    let job_id: Option<String> = tx.query_row(
        "SELECT job_id FROM site_jobs WHERE status='queued' ORDER BY created_at_ms,job_id LIMIT 1", [], |row| row.get(0),
    ).optional().map_err(|error| format!("File de tâches Sites illisible : {error}"))?;
    let Some(job_id) = job_id else {
        tx.commit()
            .map_err(|error| format!("Lecture de la file Sites non validée : {error}"))?;
        return Ok(None);
    };
    let now = now_ms();
    let changed = tx.execute("UPDATE site_jobs SET status='running',status_message='Démarrage du parcours Sites.',started_at_ms=?2,updated_at_ms=?2 WHERE job_id=?1 AND status='queued'", params![job_id,now])
        .map_err(|error| format!("Impossible de réclamer atomiquement la tâche Sites : {error}"))?;
    if changed != 1 {
        return Err("La tâche Sites a déjà été réclamée par un autre worker.".to_owned());
    }
    let job = tx.query_row(
        "SELECT job_id,request_id,project_id,provider,action,status,status_message,failure_code,outputs_json,submission_uncertain,created_at_ms,started_at_ms,completed_at_ms FROM site_jobs WHERE job_id=?1", [&job_id], row_to_site_job,
    ).map_err(|error| format!("Tâche Sites réclamée illisible : {error}"))?;
    tx.commit()
        .map_err(|error| format!("Réservation de la tâche Sites non validée : {error}"))?;
    Ok(Some(job))
}

fn load_job_request(database: &Database, job_id: &str) -> Result<SiteRequest, String> {
    let raw: String = database
        .connection
        .query_row(
            "SELECT request_json FROM site_jobs WHERE job_id=?1",
            [job_id],
            |row| row.get(0),
        )
        .map_err(|error| format!("Demande de la tâche Sites illisible : {error}"))?;
    serde_json::from_str(&raw)
        .map_err(|error| format!("Demande enregistrée pour la tâche Sites invalide : {error}"))
}

fn request_flags(database: &Database, job_id: &str) -> Result<(bool, bool), String> {
    database
        .connection
        .query_row(
            "SELECT pause_requested,cancel_requested FROM site_jobs WHERE job_id=?1",
            [job_id],
            |row| Ok((row.get::<_, i64>(0)? != 0, row.get::<_, i64>(1)? != 0)),
        )
        .map_err(|error| format!("État de contrôle de la tâche Sites illisible : {error}"))
}

fn stop_job(
    database: &mut Database,
    job_id: &str,
    status: &str,
    message: &str,
) -> Result<(), String> {
    database.connection.execute("UPDATE site_jobs SET status=?2,status_message=?3,updated_at_ms=?4,completed_at_ms=CASE WHEN ?2 IN ('cancelled','failed') THEN ?4 ELSE NULL END,pause_requested=0,cancel_requested=0 WHERE job_id=?1 AND status IN ('running','pause_requested','cancel_requested')", params![job_id,status,message,now_ms()])
        .map_err(|error| format!("Impossible de terminer la tâche Sites : {error}"))?;
    Ok(())
}

pub fn recover_interrupted(database: &mut Database) -> Result<usize, String> {
    let now = now_ms();
    database.connection.execute(
        "UPDATE site_jobs SET status=CASE WHEN status='cancel_requested' THEN 'cancelled' WHEN provider IN ('pexels','pixabay') AND action IN ('media.search','media.download') THEN 'queued' ELSE 'interrupted' END,
         status_message=CASE WHEN status='cancel_requested' THEN 'Annulation confirmée lors de la récupération après fermeture.' WHEN provider IN ('pexels','pixabay') AND action IN ('media.search','media.download') THEN 'Reprise sûre après fermeture; cette requête API est idempotente.' ELSE 'Interruption après soumission distante; vérification requise avant toute reprise.' END,
         submission_uncertain=CASE WHEN status='cancel_requested' OR (provider IN ('pexels','pixabay') AND action IN ('media.search','media.download')) THEN 0 ELSE 1 END,
         completed_at_ms=CASE WHEN status='cancel_requested' THEN ?1 ELSE NULL END,
         pause_requested=0,cancel_requested=0,updated_at_ms=?1
         WHERE status IN ('running','pause_requested','cancel_requested')",
        [now],
    ).map_err(|error| format!("Impossible de récupérer les tâches Sites interrompues : {error}"))
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(90))
        .connect_timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("TrackContentDesktop/0.1 SitesMedia/1")
        .build()
        .map_err(|error| format!("Client réseau Sites impossible à initialiser : {error}"))
}

fn api_key(provider_id: &str) -> Result<String, String> {
    load_api_key(provider_id)?.ok_or_else(|| {
        format!(
            "Clé API {provider_id} absente du Gestionnaire d’informations d’identification Windows."
        )
    })
}

fn check_response(
    response: reqwest::blocking::Response,
) -> Result<reqwest::blocking::Response, String> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 | 403 => Err("credential_invalid: le fournisseur a refusé la clé API; vérifie-la dans les réglages Sites.".to_owned()),
        402 => Err("quota_exhausted: le compte ou l’API n’a plus de quota gratuit disponible; aucun achat ne sera lancé.".to_owned()),
        429 => Err("quota_exhausted: limite de requêtes atteinte; réessaie après le délai du fournisseur, sans achat.".to_owned()),
        status => Err(format!("provider_error: l’API a répondu HTTP {status}.")),
    }
}

fn check_media_response(
    response: reqwest::blocking::Response,
) -> Result<reqwest::blocking::Response, String> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 | 403 => Err("download_failed: le serveur média a refusé le fichier retourné par l’API.".to_owned()),
        408 | 425 | 429 | 500..=599 => Err("download_interrupted: le serveur média n’a pas terminé le téléchargement; aucun fichier partiel ne sera conservé.".to_owned()),
        status => Err(format!("download_failed: le serveur média a répondu HTTP {status}.")),
    }
}

fn api_request(
    request: reqwest::blocking::RequestBuilder,
) -> Result<reqwest::blocking::Response, String> {
    let response = request.send().map_err(|error| {
        format!(
            "Échec réseau pendant l’appel à l’API du fournisseur : {}",
            error.without_url()
        )
    })?;
    check_response(response)
}

fn search_media(provider_id: &str, params: &SearchParams) -> Result<Value, String> {
    let key = api_key(provider_id)?;
    let client = client()?;
    let per_page = params.per_page.unwrap_or(20).min(20);
    let page = params.page.unwrap_or(1);
    let response = match (provider_id, params.media_type.as_str()) {
        ("pexels", "photos") => api_request(
            client
                .get("https://api.pexels.com/v1/search")
                .header("Authorization", key)
                .query(&[
                    ("query", &params.query),
                    ("per_page", &per_page.to_string()),
                    ("page", &page.to_string()),
                ]),
        )?,
        ("pexels", "videos") => api_request(
            client
                .get("https://api.pexels.com/v1/videos/search")
                .header("Authorization", key)
                .query(&[
                    ("query", &params.query),
                    ("per_page", &per_page.to_string()),
                    ("page", &page.to_string()),
                ]),
        )?,
        ("pixabay", "photos") => api_request(client.get("https://pixabay.com/api/").query(&[
            ("key", key),
            ("q", params.query.clone()),
            ("per_page", per_page.to_string()),
            ("page", page.to_string()),
            ("safesearch", "true".to_owned()),
        ]))?,
        ("pixabay", "videos") => {
            api_request(client.get("https://pixabay.com/api/videos/").query(&[
                ("key", key),
                ("q", params.query.clone()),
                ("per_page", per_page.to_string()),
                ("page", page.to_string()),
                ("safesearch", "true".to_owned()),
            ]))?
        }
        _ => return Err("Recherche média impossible pour cette combinaison.".to_owned()),
    };
    let payload: Value = response
        .json()
        .map_err(|error| format!("Réponse JSON de recherche illisible : {error}"))?;
    let normalized = if provider_id == "pexels" {
        normalize_pexels(&payload, &params.media_type)
    } else {
        normalize_pixabay(&payload, &params.media_type)
    };
    Ok(
        json!({"schema_version":1,"normalizer_version":MEDIA_SEARCH_NORMALIZER_VERSION,"provider":provider_id,"media_type":params.media_type,"query":params.query,"page":page,"items":normalized,"count":normalized.len()}),
    )
}


include!("sites/media_helpers.rs");
